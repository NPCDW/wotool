use anyhow::{Context, Result, bail};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chrono::{Duration, Local, NaiveDateTime, Utc};
use hmac::{Hmac, Mac};
use reqwest::blocking::Client;
use serde_json::json;
use sha2::{Digest, Sha256};

use super::{json, lines};
use crate::config::{BaiduCloud, Engine, Ocr, OcrOptions, TencentCloud};

pub fn recognize(
    client: &Client,
    config: &Ocr,
    options: &OcrOptions,
    jpeg: &[u8],
    token_updated: impl FnOnce(BaiduCloud),
) -> Result<String> {
    let image = STANDARD.encode(jpeg);
    match options.engine {
        Engine::BaiduCloud => {
            let mode = match options.mode.as_str() {
                "AccurateBasic" => "accurate_basic",
                "Handwriting" => "handwriting",
                _ => "general_basic",
            };
            let mut auth = config.baidu_cloud.clone();
            if !token_valid(&auth) {
                refresh(client, &mut auth)?;
                token_updated(auth.clone());
            }
            let url = format!("https://aip.baidubce.com/rest/2.0/ocr/v1/{mode}");
            let result = json(
                client
                    .post(url)
                    .query(&[("access_token", auth.access_token)])
                    .form(&[("image", image)]),
            )?;
            lines(&result["words_result"], "words")
        }
        Engine::SpaceOcr => {
            let engine = options.mode.trim_start_matches("Engine");
            let result = json(client.post("https://api.ocr.space/parse/image").form(&[
                (
                    "base64image",
                    format!("data:image/jpeg;base64,{image}").as_str(),
                ),
                ("apikey", &config.space.api_key),
                ("language", &options.language),
                ("OCREngine", engine),
            ]))?;
            if result["IsErroredOnProcessing"] == true || !result["ParsedResults"].is_array() {
                bail!("OCR.space: {}", result["ErrorMessage"]);
            }
            lines(&result["ParsedResults"], "ParsedText")
        }
        Engine::TencentCloud => tencent(client, &config.tencent_cloud, &options.mode, &image),
    }
}

fn token_valid(auth: &BaiduCloud) -> bool {
    let expires = &auth.access_token_expires_time;
    !auth.access_token.is_empty()
        && [
            "%Y/%m/%d %T",
            "%Y-%m-%d %T",
            "%m/%d/%Y %I:%M:%S %p",
            "%m/%d/%Y %T",
        ]
        .iter()
        .filter_map(|fmt| NaiveDateTime::parse_from_str(expires, fmt).ok())
        .any(|time| time > Local::now().naive_local() + Duration::days(1))
}

fn refresh(client: &Client, auth: &mut BaiduCloud) -> Result<()> {
    let response = json(
        client
            .post("https://aip.baidubce.com/oauth/2.0/token")
            .form(&[
                ("grant_type", "client_credentials"),
                ("client_id", &auth.client_id),
                ("client_secret", &auth.client_secret),
            ]),
    )?;
    let ttl = response["expires_in"]
        .as_i64()
        .and_then(Duration::try_seconds)
        .context("Invalid Baidu token lifetime")?;
    let expires = Local::now()
        .checked_add_signed(ttl)
        .context("Invalid Baidu expiry time")?;
    auth.access_token = response["access_token"]
        .as_str()
        .context("Missing Baidu token")?
        .into();
    auth.access_token_expires_time = expires.format("%Y-%m-%d %T").to_string();
    Ok(())
}

fn hmac(key: &[u8], data: &str) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts arbitrary key lengths");
    mac.update(data.as_bytes());
    mac.finalize().into_bytes().into()
}

const HOST: &str = "ocr.tencentcloudapi.com";
const CONTENT_TYPE: &str = "application/json; charset=utf-8";

// Tencent TC3 signs the exact bytes sent as the POST body, using the UTC request date.
fn authorization(auth: &TencentCloud, body: &str, now: chrono::DateTime<Utc>) -> String {
    let date = now.format("%Y-%m-%d").to_string();
    let timestamp = now.timestamp();
    let hash = format!("{:x}", Sha256::digest(body));
    let canonical =
        format!("POST\n/\n\ncontent-type:{CONTENT_TYPE}\nhost:{HOST}\n\ncontent-type;host\n{hash}");
    let scope = format!("{date}/ocr/tc3_request");
    let to_sign = format!(
        "TC3-HMAC-SHA256\n{timestamp}\n{scope}\n{:x}",
        Sha256::digest(canonical)
    );
    let date_key = hmac(format!("TC3{}", auth.secret_key).as_bytes(), &date);
    let service_key = hmac(&date_key, "ocr");
    let signing_key = hmac(&service_key, "tc3_request");
    let signature = hmac(&signing_key, &to_sign);
    let signature: String = signature.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "TC3-HMAC-SHA256 Credential={}/{scope}, SignedHeaders=content-type;host, Signature={signature}",
        auth.secret_id
    )
}

fn tencent(client: &Client, auth: &TencentCloud, mode: &str, image: &str) -> Result<String> {
    let action = match mode {
        "GeneralAccurateOcr" => "GeneralAccurateOCR",
        "GeneralHandwritingOcr" => "GeneralHandwritingOCR",
        _ => "GeneralBasicOCR",
    };
    let now = Utc::now();
    let body = json!({ "ImageBase64": image }).to_string();
    let result = json(
        client
            .post(format!("https://{HOST}/"))
            .header("Content-Type", CONTENT_TYPE)
            .header("Authorization", authorization(auth, &body, now))
            .header("X-TC-Action", action)
            .header("X-TC-Timestamp", now.timestamp())
            .header("X-TC-Version", "2018-11-19")
            .header("X-TC-Region", "ap-beijing")
            .body(body),
    )?;
    let response = &result["Response"];
    if let Some(error) = response.get("Error") {
        bail!("{error}");
    }
    lines(&response["TextDetections"], "DetectedText")
}
