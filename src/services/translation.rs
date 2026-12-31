use anyhow::{Context, Result, bail};
use reqwest::blocking::Client;
use serde_json::{Value, json};

use super::{Progress, ai, checked, json, lines, send};
use crate::config::{Translate, TranslationOptions, Translator, new_id};

pub fn translate(
    client: &Client,
    config: &Translate,
    options: &TranslationOptions,
    text: &str,
    on_progress: impl FnMut(Progress),
) -> Result<String> {
    let source = options.source.as_str();
    let target = options.target.as_str();
    match options.engine {
        Translator::Ai => ai::translate(client, config, options, text, on_progress),
        Translator::BaiduAi => {
            let id = &config.baidu.app_id;
            let salt = new_id();
            let input = format!("{id}{text}{salt}{}", config.baidu.app_secret);
            let sign = format!("{:x}", md5::compute(input));
            let response = json(
                client
                    .post("https://fanyi-api.baidu.com/api/trans/vip/translate")
                    .form(&[
                        ("q", text),
                        ("from", source),
                        ("to", target),
                        ("appid", id),
                        ("salt", &salt),
                        ("sign", &sign),
                    ]),
            )?;
            lines(&response["trans_result"], "dst")
        }
        Translator::GoogleCloud => {
            // Older settings use "ma" for Punjabi. Google's endpoint expects "pa".
            let code = |lang| if lang == "ma" { "pa" } else { lang };
            let response = json(
                client
                    .get("https://translate.googleapis.com/translate_a/single")
                    .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/108.0.0.0 Safari/537.36 Edg/108.0.1462.54")
                    .query(&[
                        ("client", "gtx"),
                        ("dt", "t"),
                        ("sl", code(source)),
                        ("tl", code(target)),
                        ("q", text),
                    ]),
            )?;
            response[0]
                .as_array()
                .context("Missing Google results")?
                .iter()
                .map(|part| part[0].as_str().context("Missing translation"))
                .collect()
        }
        Translator::Deeplx => {
            let mut request = client.post(&config.deeplx.url).json(&json!({
                "text": text, "source_lang": source, "target_lang": target,
            }));
            if !config.deeplx.authorization.is_empty() {
                request = request.header("Authorization", &config.deeplx.authorization);
            }
            let body = checked(send(request)?)?
                .text()
                .map_err(reqwest::Error::without_url)?;
            let Ok(value @ Value::Object(_)) = serde_json::from_str::<Value>(&body) else {
                return Ok(body);
            };
            if value["code"] != 200 && value["code"] != "200" {
                bail!("{value}");
            }
            Ok(value["data"]
                .as_str()
                .context("Missing DeepLX result")?
                .to_owned())
        }
    }
}
