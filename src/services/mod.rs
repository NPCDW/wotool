mod ai;
mod ocr;
mod translation;

use std::time::Duration;

use anyhow::{Context, Result, bail};
use reqwest::blocking::{Client, RequestBuilder, Response};
use serde_json::Value;

pub use ai::Progress;
pub use ocr::recognize;
pub use translation::translate;

pub fn client() -> Result<Client> {
    client_with_timeout(Duration::from_secs(5))
}

fn client_with_timeout(timeout: Duration) -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!("wotool/", env!("CARGO_PKG_VERSION")))
        .timeout(timeout)
        .build()?)
}

fn send(request: RequestBuilder) -> Result<Response> {
    // OCR access tokens and translated text can be in the query string.
    Ok(request.send().map_err(reqwest::Error::without_url)?)
}

fn checked(response: Response) -> Result<Response> {
    Ok(response
        .error_for_status()
        .map_err(reqwest::Error::without_url)?)
}

fn json(request: RequestBuilder) -> Result<Value> {
    let value: Value = checked(send(request)?)?
        .json()
        .map_err(reqwest::Error::without_url)?;
    if let Some(code) = value.get("error_code").or_else(|| value.get("error")) {
        let message = value["error_msg"]
            .as_str()
            .or(value["error_description"].as_str())
            .unwrap_or_default();
        bail!("{code} {message}");
    }
    Ok(value)
}

fn lines(value: &Value, field: &str) -> Result<String> {
    let entries = value.as_array().context("Missing result list")?;
    let lines = entries
        .iter()
        .map(|item| item[field].as_str().context("Missing result text"))
        .collect::<Result<Vec<_>>>()?;
    Ok(lines.join("\n"))
}
