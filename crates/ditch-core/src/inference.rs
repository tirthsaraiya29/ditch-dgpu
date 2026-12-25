use crate::{Message, MessageRole};
use anyhow::{bail, Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct InferenceConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub request_timeout: Duration,
}
impl Default for InferenceConfig {
    fn default() -> Self {
        Self {
            base_url: std::env::var("DITCH_API_BASE").unwrap_or_else(|_| "http://127.0.0.1:8080/v1".into()),
            model: std::env::var("DITCH_MODEL").unwrap_or_else(|_| "local-model".into()),
            api_key: std::env::var("DITCH_API_KEY").ok(),
            request_timeout: Duration::from_secs(180),
        }
    }
}
#[derive(Clone)]
pub struct InferenceClient { http: Client, config: InferenceConfig }
impl InferenceClient {
    pub fn new(config: InferenceConfig) -> Result<Self> {
        Ok(Self { http: Client::builder().timeout(config.request_timeout).build()?, config })
    }
    pub async fn complete(&self, history: &[Message]) -> Result<String> {
        let endpoint = format!("{}/chat/completions", self.config.base_url.trim_end_matches('/'));
        let messages: Vec<ApiMessage> = history.iter().map(|m| ApiMessage {
            role: match m.role { MessageRole::System => "system", MessageRole::User => "user", MessageRole::Assistant => "assistant" }.into(),
            content: m.content.clone(),
        }).collect();
        let mut request = self.http.post(endpoint).json(&ChatRequest { model: self.config.model.clone(), messages, stream: false });
        if let Some(key) = &self.config.api_key { request = request.bearer_auth(key); }
        let response = request.send().await.context("connecting to configured inference endpoint")?;
        let status = response.status();
        let body = response.text().await.context("reading inference response")?;
        if !status.is_success() { bail!("inference endpoint returned {status}: {}", body.chars().take(2048).collect::<String>()); }
        let decoded: ChatResponse = serde_json::from_str(&body).context("decoding chat completion response")?;
        let content = decoded.choices.into_iter().next().and_then(|c| c.message.content)
            .context("inference response contained no assistant message")?;
        if content.trim().is_empty() { bail!("inference endpoint returned an empty assistant message"); }
        Ok(content)
    }
    pub fn configured_endpoint(&self) -> &str { &self.config.base_url }
}
#[derive(Serialize)]
struct ChatRequest { model: String, messages: Vec<ApiMessage>, stream: bool }
#[derive(Serialize)]
struct ApiMessage { role: String, content: String }
#[derive(Deserialize)]
struct ChatResponse { choices: Vec<Choice> }
#[derive(Deserialize)]
struct Choice { message: ApiResponseMessage }
#[derive(Deserialize)]
struct ApiResponseMessage { content: Option<String> }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_inference_endpoint_is_loopback() {
        let endpoint = InferenceConfig::default().base_url;
        assert!(endpoint.starts_with("http://127.0.0.1:") || endpoint.starts_with("http://localhost:") || endpoint.starts_with("https://"));
    }
}
