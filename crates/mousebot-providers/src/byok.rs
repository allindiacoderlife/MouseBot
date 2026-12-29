//! Direct HTTP BYOK provider clients (OpenAI-compatible, Anthropic, Gemini).

use crate::types::{ByokConfig, TurnRequest, TurnResponse};
use anyhow::{Context, Result, anyhow};
use mousebot_core::ProviderKind;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

fn build_client(timeout_secs: u64) -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .context("failed to build reqwest HTTP client")
}

/// Runs a single planner turn against a BYOK HTTP endpoint.
pub async fn run_byok_turn(
    kind: ProviderKind,
    byok: &ByokConfig,
    req: &TurnRequest,
) -> Result<TurnResponse> {
    let started = Instant::now();
    let client = build_client(60)?;

    let text = match kind {
        ProviderKind::OpenAiCompatible => call_openai(&client, byok, req).await?,
        ProviderKind::Anthropic => call_anthropic(&client, byok, req).await?,
        ProviderKind::Gemini => call_gemini(&client, byok, req).await?,
        other => return Err(anyhow!("provider {other} is not a BYOK HTTP provider")),
    };

    Ok(TurnResponse {
        text,
        model: req.model.clone(),
        latency_ms: started.elapsed().as_millis() as u64,
    })
}

/// Verifies BYOK API key and endpoint reachability with a lightweight models/auth probe.
pub async fn test_byok_connection(kind: ProviderKind, byok: &ByokConfig) -> Result<u64> {
    let started = Instant::now();
    let client = build_client(15)?;
    match kind {
        ProviderKind::OpenAiCompatible => {
            if byok.openai_api_key.trim().is_empty() {
                return Err(anyhow!("OPENAI_API_KEY is not configured"));
            }
            let url = format!("{}/models", byok.openai_base_url.trim_end_matches('/'));
            let resp = client
                .get(url)
                .bearer_auth(byok.openai_api_key.trim())
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(anyhow!("OpenAI probe returned HTTP {}", resp.status()));
            }
        }
        ProviderKind::Anthropic => {
            if byok.anthropic_api_key.trim().is_empty() {
                return Err(anyhow!("ANTHROPIC_API_KEY is not configured"));
            }
            let url = format!(
                "{}/v1/models",
                byok.anthropic_base_url.trim_end_matches('/')
            );
            let resp = client
                .get(url)
                .header("x-api-key", byok.anthropic_api_key.trim())
                .header("anthropic-version", "2023-06-01")
                .send()
                .await?;
            if !resp.status().is_success() {
                return Err(anyhow!("Anthropic probe returned HTTP {}", resp.status()));
            }
        }
        ProviderKind::Gemini => {
            if byok.gemini_api_key.trim().is_empty() {
                return Err(anyhow!("GEMINI_API_KEY is not configured"));
            }
            let url = format!(
                "{}/models?key={}",
                byok.gemini_base_url.trim_end_matches('/'),
                byok.gemini_api_key.trim()
            );
            let resp = client.get(url).send().await?;
            if !resp.status().is_success() {
                return Err(anyhow!("Gemini probe returned HTTP {}", resp.status()));
            }
        }
        other => return Err(anyhow!("provider {other} is not a BYOK HTTP provider")),
    }
    Ok(started.elapsed().as_millis() as u64)
}

async fn call_openai(
    client: &reqwest::Client,
    byok: &ByokConfig,
    req: &TurnRequest,
) -> Result<String> {
    if byok.openai_api_key.trim().is_empty() {
        return Err(anyhow!("OPENAI_API_KEY is not configured"));
    }
    let url = format!(
        "{}/chat/completions",
        byok.openai_base_url.trim_end_matches('/')
    );
    let mut user_parts = vec![json!({ "type": "text", "text": req.user_prompt })];
    for img in &req.images {
        user_parts.push(json!({
            "type": "image_url",
            "image_url": { "url": format!("data:{};base64,{}", img.mime_type, img.base64_data) }
        }));
    }

    let body = json!({
        "model": req.model,
        "messages": [
            { "role": "system", "content": req.system_prompt },
            { "role": "user", "content": user_parts }
        ]
    });

    let resp = client
        .post(url)
        .bearer_auth(byok.openai_api_key.trim())
        .json(&body)
        .send()
        .await?;
    let status = resp.status();
    let json: Value = resp.json().await?;
    if !status.is_success() {
        return Err(anyhow!("OpenAI error {status}: {json}"));
    }
    json.pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .ok_or_else(|| anyhow!("missing content in OpenAI response"))
}

async fn call_anthropic(
    client: &reqwest::Client,
    byok: &ByokConfig,
    req: &TurnRequest,
) -> Result<String> {
    if byok.anthropic_api_key.trim().is_empty() {
        return Err(anyhow!("ANTHROPIC_API_KEY is not configured"));
    }
    let url = format!(
        "{}/v1/messages",
        byok.anthropic_base_url.trim_end_matches('/')
    );
    let mut content = Vec::new();
    for img in &req.images {
        content.push(json!({
            "type": "image",
            "source": {
                "type": "base64",
                "media_type": img.mime_type,
                "data": img.base64_data
            }
        }));
    }
    content.push(json!({ "type": "text", "text": req.user_prompt }));

    let body = json!({
        "model": req.model,
        "max_tokens": 2048,
        "system": req.system_prompt,
        "messages": [{ "role": "user", "content": content }]
    });

    let resp = client
        .post(url)
        .header("x-api-key", byok.anthropic_api_key.trim())
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await?;
    let status = resp.status();
    let json: Value = resp.json().await?;
    if !status.is_success() {
        return Err(anyhow!("Anthropic error {status}: {json}"));
    }
    json.pointer("/content/0/text")
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .ok_or_else(|| anyhow!("missing text in Anthropic response"))
}

async fn call_gemini(
    client: &reqwest::Client,
    byok: &ByokConfig,
    req: &TurnRequest,
) -> Result<String> {
    if byok.gemini_api_key.trim().is_empty() {
        return Err(anyhow!("GEMINI_API_KEY is not configured"));
    }
    let url = format!(
        "{}/models/{}:generateContent?key={}",
        byok.gemini_base_url.trim_end_matches('/'),
        req.model,
        byok.gemini_api_key.trim()
    );
    let mut parts =
        vec![json!({ "text": format!("{}\n\n{}", req.system_prompt, req.user_prompt) })];
    for img in &req.images {
        parts.push(json!({
            "inline_data": {
                "mime_type": img.mime_type,
                "data": img.base64_data
            }
        }));
    }
    let body = json!({ "contents": [{ "parts": parts }] });

    let resp = client.post(url).json(&body).send().await?;
    let status = resp.status();
    let json: Value = resp.json().await?;
    if !status.is_success() {
        return Err(anyhow!("Gemini error {status}: {json}"));
    }
    json.pointer("/candidates/0/content/parts/0/text")
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .ok_or_else(|| anyhow!("missing text in Gemini response"))
}
