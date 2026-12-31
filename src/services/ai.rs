use std::{
    io::{BufRead, BufReader},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use reqwest::blocking::{Client, RequestBuilder};
use serde_json::{Value, json};

use super::{checked, client_with_timeout, send};
use crate::config::{Translate, TranslationOptions};

const AI_TIMEOUT: Duration = Duration::from_secs(60);

pub enum Progress {
    Thinking,
    Delta(String),
}

fn post(client: &Client, url: &str, streaming: bool) -> Result<RequestBuilder> {
    if streaming {
        // The blocking client times out each read. A request timeout also caps the entire stream.
        Ok(client_with_timeout(AI_TIMEOUT)?.post(url))
    } else {
        Ok(client.post(url).timeout(AI_TIMEOUT))
    }
}

pub(super) fn translate(
    client: &Client,
    config: &Translate,
    options: &TranslationOptions,
    text: &str,
    on_progress: impl FnMut(Progress),
) -> Result<String> {
    let provider = config
        .providers
        .iter()
        .find(|p| p.id == options.provider)
        .context("Missing AI provider")?;
    let model = provider
        .models
        .iter()
        .find(|m| m.id == options.model)
        .context("Missing AI model")?;
    let source = if options.source == "auto" {
        "the original language (auto-detect)"
    } else {
        &options.source
    };
    let prompt = format!(
        "You are a professional translation assistant. Translate the following text from {source} to {}. Only output the translation, without any explanation or additional text.",
        options.target
    );
    let mut body = json!({
        "model": model.name,
        "messages": [
            {"role": "system", "content": prompt},
            {"role": "user", "content": text},
        ]
    });
    let request = |body: &Value| {
        send(
            post(client, &provider.url, body.get("stream").is_some())?
                .bearer_auth(&provider.api_key)
                .json(body),
        )
    };
    if options.streaming {
        body["stream"] = true.into();
    }
    let mut response = request(&body)?;
    if options.streaming && matches!(response.status().as_u16(), 400 | 404 | 405 | 422) {
        // Older compatible endpoints reject even the presence of the stream parameter.
        body.as_object_mut().unwrap().remove("stream");
        response = request(&body)?;
    }
    let response = checked(response)?;
    let is_json = response
        .headers()
        .get("Content-Type")
        .and_then(|h| h.to_str().ok())
        .is_some_and(|s| s.to_ascii_lowercase().contains("json"));
    if is_json || body.get("stream").is_none() {
        return message(response.json().map_err(reqwest::Error::without_url)?);
    }
    stream(BufReader::new(response), on_progress)
}

fn message(value: Value) -> Result<String> {
    if let Some(error) = value.get("error") {
        bail!("{error}");
    }
    let message = &value["choices"][0]["message"];
    let text = message["content"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| message["reasoning_content"].as_str())
        .context("Missing AI response")?;
    Ok(text.trim().into())
}

fn stream(mut reader: impl BufRead, mut on_progress: impl FnMut(Progress)) -> Result<String> {
    let mut result = String::new();
    let mut thinking = false;
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.starts_with('{') && result.is_empty() {
            reader.read_to_string(&mut line)?;
            return message(serde_json::from_str(&line)?);
        }
        let Some(data) = trimmed.strip_prefix("data:").map(str::trim) else {
            continue;
        };
        if data == "[DONE]" {
            break;
        }
        if data.is_empty() {
            continue;
        }
        let value: Value = serde_json::from_str(data)?;
        if let Some(error) = value.get("error") {
            bail!("{error}");
        }
        let delta = &value["choices"][0]["delta"];
        if !thinking
            && result.is_empty()
            && ["reasoning_content", "reasoning"]
                .iter()
                .any(|key| delta[*key].as_str().is_some_and(|s| !s.is_empty()))
        {
            on_progress(Progress::Thinking);
            thinking = true;
        }
        if let Some(text) = delta["content"].as_str().filter(|s| !s.is_empty()) {
            result.push_str(text);
            on_progress(Progress::Delta(text.into()));
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_non_streaming_requests_have_a_total_deadline() -> Result<()> {
        let client = crate::services::client()?;
        let url = "https://example.com/chat/completions";
        let streaming = post(&client, url, true)?.build()?;
        let ordinary = post(&client, url, false)?.build()?;
        assert_eq!(streaming.timeout(), None);
        assert_eq!(ordinary.timeout(), Some(&AI_TIMEOUT));
        Ok(())
    }

    #[test]
    fn only_translation_deltas_reach_the_output() {
        let events = r#": keep-alive
data: {"choices":[{"delta":{"reasoning_content":"thinking"}}]}
data: {"choices":[{"delta":{"reasoning":"more"}}]}
data: {"choices":[{"delta":{"content":"你好"}}]}
data: {"choices":[{"delta":{"content":"，世界！"}}]}
data: [DONE]
data: invalid
"#;
        let mut updates = Vec::new();
        let result = stream(events.as_bytes(), |event| updates.push(event)).unwrap();
        assert_eq!(result, "你好，世界！");
        assert!(
            matches!(updates.as_slice(), [Progress::Thinking, Progress::Delta(a), Progress::Delta(b)]
            if a == "你好" && b == "，世界！")
        );
    }

    #[test]
    fn ordinary_json_instead_of_sse_is_accepted() {
        let body = r#"{
            "choices":[{"message":{"content":"  Hello  "}}]
        }"#;
        assert_eq!(stream(body.as_bytes(), |_| {}).unwrap(), "Hello");
        assert!(
            stream(
                br#"data: {"error":{"message":"failed"}}"#.as_slice(),
                |_| {}
            )
            .is_err()
        );
    }
}
