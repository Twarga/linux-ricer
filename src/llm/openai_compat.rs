//! OpenAI-compatible chat-completions provider.
//!
//! Speaks the OpenAI Chat Completions API (`POST /v1/chat/completions`).
//! Works with:
//! - OpenAI (`https://api.openai.com/v1`)
//! - Anthropic via their OpenAI-compat endpoint
//!   (`https://api.anthropic.com/v1`)
//! - Ollama (`http://localhost:11434/v1`)
//! - vLLM, LM Studio, llama.cpp's server, OpenRouter, Groq, Together,
//!   Azure OpenAI, etc.
//!
//! The provider is constructed once per session and is cheap to share
//! across requests. It holds the API key in memory — never log it.

use super::provider::*;
use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use serde::Deserialize;
use std::time::Duration;
use tokio::sync::mpsc;

/// OpenAI-compat provider.
#[derive(Debug, Clone)]
pub struct OpenAiCompatProvider {
    name: String,
    base_url: String,
    api_key: String,
    http: reqwest::Client,
}

impl OpenAiCompatProvider {
    /// Create a new provider. The API key is required (use any
    /// non-empty string for Ollama). The base URL should end in
    /// `/v1` (or `/openai/v1` for Azure).
    pub fn new(
        name: impl Into<String>,
        base_url: impl Into<String>,
        api_key: impl Into<String>,
    ) -> Result<Self, LlmError> {
        let base_url = base_url.into();
        if base_url.is_empty() {
            return Err(LlmError::InvalidResponse("base_url is empty".into()));
        }
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(300))
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| LlmError::Network(e.to_string()))?;
        Ok(Self {
            name: name.into(),
            base_url,
            api_key: api_key.into(),
            http,
        })
    }

    /// Convenience constructor for `api.openai.com`.
    pub fn openai(api_key: impl Into<String>) -> Result<Self, LlmError> {
        Self::new("openai", "https://api.openai.com/v1", api_key)
    }

    /// Convenience constructor for `localhost:11434` (Ollama).
    pub fn ollama(model: impl Into<String>) -> Result<Self, LlmError> {
        let _ = model; // model is set per-request, not in the provider
        Self::new("ollama", "http://localhost:11434/v1", "ollama")
    }

    /// Test the connection. Lists available models.
    /// Useful for the "Test connection" button in settings.
    pub async fn test_connection(&self) -> Result<Vec<String>, LlmError> {
        let url = format!("{}/models", self.base_url.trim_end_matches('/'));
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if !self.api_key.is_empty() {
            let v = HeaderValue::from_str(&format!("Bearer {}", self.api_key))
                .map_err(|e| LlmError::InvalidResponse(format!("bad api key: {e}")))?;
            headers.insert(AUTHORIZATION, v);
        }
        let resp = self.http.get(&url).headers(headers).send().await
            .map_err(|e| LlmError::Network(e.to_string()))?;
        let status = resp.status();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(LlmError::Auth(format!("{} from {}", status, url)));
        }
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(LlmError::Upstream { status: status.as_u16(), body });
        }
        #[derive(Deserialize)]
        struct ModelsResp { data: Vec<ModelEntry> }
        #[derive(Deserialize)]
        struct ModelEntry { id: String }
        let body: ModelsResp = resp.json().await
            .map_err(|e| LlmError::InvalidResponse(format!("bad /v1/models response: {e}")))?;
        Ok(body.data.into_iter().map(|m| m.id).collect())
    }
}

#[async_trait]
impl LlmProvider for OpenAiCompatProvider {
    fn name(&self) -> &str { &self.name }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, LlmError> {
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let body = build_request_body(req)?;
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if !self.api_key.is_empty() {
            let v = HeaderValue::from_str(&format!("Bearer {}", self.api_key))
                .map_err(|e| LlmError::InvalidResponse(format!("bad api key: {e}")))?;
            headers.insert(AUTHORIZATION, v);
        }
        let resp = self.http.post(&url).headers(headers).json(&body).send().await
            .map_err(|e| LlmError::Network(e.to_string()))?;
        let status = resp.status();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(LlmError::Auth("invalid api key".into()));
        }
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            let retry = resp.headers().get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse().ok())
                .unwrap_or(60);
            return Err(LlmError::RateLimit { retry_after_secs: retry });
        }
        if status == reqwest::StatusCode::NOT_FOUND {
            return Err(LlmError::ModelNotFound(req.model.clone()));
        }
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(LlmError::Upstream { status: status.as_u16(), body });
        }
        let parsed: ChatCompletionResponse = resp.json().await
            .map_err(|e| LlmError::InvalidResponse(format!("could not parse chat completion: {e}")))?;
        let (message, finish_reason) = parse_choice(parsed.choices.first(), &self.name)?;
        Ok(ChatResponse {
            message,
            finish_reason,
            usage: ChatUsage {
                prompt_tokens: parsed.usage.prompt_tokens,
                completion_tokens: parsed.usage.completion_tokens,
                total_tokens: parsed.usage.total_tokens,
            },
            model: parsed.model,
        })
    }

    async fn chat_stream(
        &self,
        req: &ChatRequest,
        tx: mpsc::UnboundedSender<LlmStreamEvent>,
    ) -> Result<(), LlmError> {
        // Native SSE streaming. OpenAI's /v1/chat/completions with
        // `stream: true` returns newline-delimited JSON events.
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let mut body = build_request_body(req)?;
        body.stream = Some(true);

        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if !self.api_key.is_empty() {
            let v = HeaderValue::from_str(&format!("Bearer {}", self.api_key))
                .map_err(|e| LlmError::InvalidResponse(format!("bad api key: {e}")))?;
            headers.insert(AUTHORIZATION, v);
        }

        let resp = self.http.post(&url).headers(headers).json(&body).send().await
            .map_err(|e| LlmError::Network(e.to_string()))?;
        let status = resp.status();
        if !status.is_success() {
            let code = status.as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(LlmError::Upstream { status: code, body });
        }

        // Parse SSE — each event is `data: {...}\n\n` ending in `data: [DONE]`.
        use futures::StreamExt;
        let mut byte_stream = resp.bytes_stream();
        let mut buffer = String::new();
        let _ = tx.send(LlmStreamEvent::Start);

        // Maintain a map of tool_call_id -> (name, args_buf) as
        // arguments stream in piece by piece.
        use std::collections::HashMap;
        let mut pending_calls: HashMap<u32, (String, String, String)> = HashMap::new(); // idx -> (id, name, args_buf)
        let mut final_finish = FinishReason::Stop;
        let mut final_usage = ChatUsage::default();
        let mut final_model = String::new();

        while let Some(chunk) = byte_stream.next().await {
            let chunk = chunk.map_err(|e| LlmError::Network(e.to_string()))?;
            buffer.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(pos) = buffer.find("\n\n") {
                let event = buffer[..pos].to_string();
                buffer = buffer[pos + 2..].to_string();
                for line in event.lines() {
                    let line = line.trim();
                    if let Some(payload) = line.strip_prefix("data: ") {
                        if payload == "[DONE]" {
                            continue;
                        }
                        let parsed: StreamChunk = match serde_json::from_str(payload) {
                            Ok(c) => c,
                            Err(_) => continue,
                        };
                        for choice in parsed.choices {
                            if let Some(reason) = choice.finish_reason {
                                final_finish = map_finish_reason(&reason);
                            }
                            if let Some(delta) = choice.delta {
                                if let Some(content) = delta.content {
                                    if !content.is_empty() {
                                        let _ = tx.send(LlmStreamEvent::TextDelta(content));
                                    }
                                }
                                if let Some(tool_calls) = delta.tool_calls {
                                    for tc_delta in tool_calls {
                                        let idx = tc_delta.index.unwrap_or(0);
                                        let entry = pending_calls.entry(idx).or_insert_with(|| {
                                            (String::new(), String::new(), String::new())
                                        });
                                        if let Some(id) = tc_delta.id {
                                            entry.0 = id;
                                        }
                                        if let Some(t) = tc_delta.type_ {
                                            // ignore "function"
                                            let _ = t;
                                        }
                                        if let Some(func) = tc_delta.function {
                                            if let Some(name) = func.name {
                                                entry.1 = name;
                                            }
                                            if let Some(args) = func.arguments {
                                                entry.2.push_str(&args);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(usage) = parsed.usage {
                            final_usage = ChatUsage {
                                prompt_tokens: usage.prompt_tokens,
                                completion_tokens: usage.completion_tokens,
                                total_tokens: usage.total_tokens,
                            };
                        }
                        if !parsed.model.is_empty() {
                            final_model = parsed.model;
                        }
                    }
                }
            }
        }

        // Convert accumulated tool calls into LlmStreamEvent::ToolCall.
        // Map indices to IDs and parse arguments.
        let mut indices: Vec<u32> = pending_calls.keys().copied().collect();
        indices.sort();
        for idx in indices {
            let (id, name, args) = pending_calls.remove(&idx).unwrap();
            if id.is_empty() || name.is_empty() {
                continue;
            }
            let arguments = if args.trim().is_empty() {
                serde_json::Value::Object(serde_json::Map::new())
            } else {
                serde_json::from_str(&args).unwrap_or_else(|e| {
                    tracing::warn!("tool call {} had invalid JSON: {e}; using empty", name);
                    serde_json::Value::Object(serde_json::Map::new())
                })
            };
            let _ = tx.send(LlmStreamEvent::ToolCall(ToolCall { id, name, arguments }));
        }

        let _ = tx.send(LlmStreamEvent::Done {
            finish_reason: final_finish,
            usage: final_usage,
            model: final_model,
        });
        Ok(())
    }
}

// ── request / response shapes (OpenAI Chat Completions) ────

#[derive(serde::Serialize)]
struct RequestBody<'a> {
    model: &'a str,
    messages: Vec<WireMessage>,
    tools: Vec<WireTool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
}

#[derive(serde::Serialize)]
struct WireMessage {
    role: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<WireAssistantToolCall>>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct WireAssistantToolCall {
    id: String,
    #[serde(rename = "type")]
    type_: String, // "function"
    function: WireFunction,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct WireFunction {
    name: String,
    arguments: String,
}

#[derive(serde::Serialize)]
struct WireTool {
    #[serde(rename = "type")]
    type_: &'static str, // "function"
    function: WireToolFunction,
}

#[derive(serde::Serialize)]
struct WireToolFunction {
    name: String,
    description: String,
    parameters: serde_json::Value,
    #[serde(skip_serializing_if = "is_false", default)]
    strict: bool,
}

fn is_false(b: &bool) -> bool { !*b }

fn build_request_body(req: &ChatRequest) -> Result<RequestBody<'_>, LlmError> {
    let messages: Vec<WireMessage> = req.messages.iter().map(|m| {
        WireMessage {
            role: m.role.as_str(),
            content: m.content.clone(),
            tool_call_id: m.tool_call_id.clone(),
            name: m.name.clone(),
            tool_calls: m.tool_calls.as_ref().map(|calls| calls.iter().map(|c| WireAssistantToolCall {
                id: c.id.clone(),
                type_: "function".into(),
                function: WireFunction {
                    name: c.name.clone(),
                    arguments: c.arguments.to_string(),
                },
            }).collect()),
        }
    }).collect();

    let tools: Vec<WireTool> = req.tools.iter().map(|t| WireTool {
        type_: "function",
        function: WireToolFunction {
            name: t.name.clone(),
            description: t.description.clone(),
            parameters: t.parameters.clone(),
            strict: t.strict,
        },
    }).collect();

    Ok(RequestBody {
        model: &req.model,
        messages,
        tools,
        max_tokens: req.max_tokens,
        stream: None,
    })
}

#[derive(Deserialize)]
struct ChatCompletionResponse {
    // Present on the wire; not read (we key off choices/usage).
    #[allow(dead_code)]
    id: String,
    model: String,
    choices: Vec<ChatChoice>,
    #[serde(default)]
    usage: ChatCompletionUsage,
}

#[derive(Deserialize)]
struct ChatChoice {
    #[allow(dead_code)]
    index: u32,
    message: AssistantMessage,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct AssistantMessage {
    #[allow(dead_code)]
    role: String,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<WireAssistantToolCall>>,
}

#[derive(Deserialize, Default)]
struct ChatCompletionUsage {
    prompt_tokens: u32,
    completion_tokens: u32,
    total_tokens: u32,
}

// Streaming chunk
#[derive(Deserialize)]
struct StreamChunk {
    #[serde(default)]
    model: String,
    #[serde(default)]
    choices: Vec<StreamChoice>,
    #[serde(default)]
    usage: Option<ChatCompletionUsage>,
}

#[derive(Deserialize)]
struct StreamChoice {
    #[allow(dead_code)]
    index: u32,
    delta: Option<Delta>,
    finish_reason: Option<String>,
}

#[derive(Deserialize, Default)]
struct Delta {
    #[allow(dead_code)]
    #[serde(default)]
    role: Option<String>,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<ToolCallDelta>>,
}

#[derive(Deserialize, Default)]
struct ToolCallDelta {
    index: Option<u32>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    type_: Option<String>,
    #[serde(default)]
    function: Option<FunctionDelta>,
}

#[derive(Deserialize, Default)]
struct FunctionDelta {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
}

fn parse_choice(choice: Option<&ChatChoice>, _provider: &str) -> Result<(LlmMessage, FinishReason), LlmError> {
    let choice = choice.ok_or_else(|| LlmError::InvalidResponse("no choices in response".into()))?;
    let content = choice.message.content.clone();
    let tool_calls = choice.message.tool_calls.as_ref().map(|calls| {
        calls.iter().map(|c| ToolCall {
            id: c.id.clone(),
            name: c.function.name.clone(),
            arguments: serde_json::from_str(&c.function.arguments)
                .unwrap_or(serde_json::Value::Object(serde_json::Map::new())),
        }).collect()
    });
    let message = LlmMessage {
        role: LlmRole::Assistant,
        content,
        tool_calls,
        tool_call_id: None,
        name: None,
    };
    let finish_reason = choice.finish_reason.as_deref().map(map_finish_reason).unwrap_or(FinishReason::Other);
    Ok((message, finish_reason))
}

fn map_finish_reason(s: &str) -> FinishReason {
    match s {
        "stop" => FinishReason::Stop,
        "tool_calls" | "function_call" => FinishReason::ToolCalls,
        "length" => FinishReason::Length,
        "content_filter" => FinishReason::ContentFilter,
        _ => FinishReason::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn request_body_omits_empty_optionals() {
        let req = ChatRequest {
            messages: vec![LlmMessage::user("hi")],
            tools: vec![],
            model: "gpt-5.4-mini".into(),
            max_tokens: None,
        };
        let body = build_request_body(&req).unwrap();
        let json = serde_json::to_value(&body).unwrap();
        let obj = json.as_object().unwrap();
        assert!(!obj.contains_key("max_tokens"));
        assert!(!obj.contains_key("stream"));
    }

    #[test]
    fn request_body_includes_tool_calls() {
        let req = ChatRequest {
            messages: vec![LlmMessage::assistant_with_tool_calls(
                Some("thinking".into()),
                vec![ToolCall {
                    id: "call_1".into(),
                    name: "create_project".into(),
                    arguments: json!({"name": "test"}),
                }],
            )],
            tools: vec![],
            model: "gpt-5.4-mini".into(),
            max_tokens: Some(1024),
        };
        let body = build_request_body(&req).unwrap();
        let json = serde_json::to_value(&body).unwrap();
        let msgs = json["messages"].as_array().unwrap();
        let last = &msgs[0];
        assert_eq!(last["role"], "assistant");
        assert_eq!(last["content"], "thinking");
        let calls = last["tool_calls"].as_array().unwrap();
        assert_eq!(calls[0]["id"], "call_1");
        assert_eq!(calls[0]["function"]["name"], "create_project");
        assert_eq!(calls[0]["function"]["arguments"], "{\"name\":\"test\"}");
    }

    #[test]
    fn finish_reason_mapping() {
        assert_eq!(map_finish_reason("stop"), FinishReason::Stop);
        assert_eq!(map_finish_reason("tool_calls"), FinishReason::ToolCalls);
        assert_eq!(map_finish_reason("length"), FinishReason::Length);
        assert_eq!(map_finish_reason("garbage"), FinishReason::Other);
    }

    #[test]
    fn provider_construction() {
        let p = OpenAiCompatProvider::openai("sk-test").unwrap();
        assert_eq!(p.name(), "openai");
        assert!(p.base_url.contains("api.openai.com"));
    }

    #[test]
    fn ollama_construction() {
        let p = OpenAiCompatProvider::ollama("qwen2.5").unwrap();
        assert_eq!(p.name(), "ollama");
        assert!(p.base_url.contains("localhost:11434"));
    }

    #[test]
    fn rejects_empty_base_url() {
        assert!(OpenAiCompatProvider::new("custom", "", "key").is_err());
    }
}
