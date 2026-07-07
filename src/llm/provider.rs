//! Core LLM provider abstraction.
//!
//! The [`LlmProvider`] trait is the only thing the rest of the
//! application (tool loop, settings, MCP server) talks to. Adding a
//! new provider means writing a new `impl LlmProvider` and nothing
//! else.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::mpsc;

/// A role in a chat conversation.
///
/// The agent loop only sends three roles: `System`, `User`, and `Tool`.
/// Assistant messages are produced by the LLM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LlmRole {
    System,
    User,
    Assistant,
    Tool,
}

impl LlmRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            LlmRole::System => "system",
            LlmRole::User => "user",
            LlmRole::Assistant => "assistant",
            LlmRole::Tool => "tool",
        }
    }
}

/// A single message in the chat history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmMessage {
    pub role: LlmRole,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Tool calls the assistant wants to make. Only present on
    /// `Assistant` messages where `finish_reason` is `ToolCalls`.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub tool_calls: Option<Vec<ToolCall>>,
    /// For `Tool` messages: the ID of the tool call this is the
    /// result of.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub tool_call_id: Option<String>,
    /// For `Tool` messages: the name of the tool that was called.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub name: Option<String>,
}

impl LlmMessage {
    /// Convenience constructor for a system message.
    pub fn system(content: impl Into<String>) -> Self {
        Self { role: LlmRole::System, content: Some(content.into()), tool_calls: None, tool_call_id: None, name: None }
    }
    /// Convenience constructor for a user message.
    pub fn user(content: impl Into<String>) -> Self {
        Self { role: LlmRole::User, content: Some(content.into()), tool_calls: None, tool_call_id: None, name: None }
    }
    /// Convenience constructor for an assistant message (final reply, no tool calls).
    pub fn assistant(content: impl Into<String>) -> Self {
        Self { role: LlmRole::Assistant, content: Some(content.into()), tool_calls: None, tool_call_id: None, name: None }
    }
    /// Convenience constructor for an assistant message that is
    /// calling tools. The LLM will populate the `content` with optional
    /// reasoning text (or `None` for pure tool calls).
    pub fn assistant_with_tool_calls(reasoning: Option<String>, calls: Vec<ToolCall>) -> Self {
        Self { role: LlmRole::Assistant, content: reasoning, tool_calls: Some(calls), tool_call_id: None, name: None }
    }
    /// Convenience constructor for a tool result message.
    pub fn tool_result(tool_call_id: impl Into<String>, name: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: LlmRole::Tool,
            content: Some(content.into()),
            tool_calls: None,
            tool_call_id: Some(tool_call_id.into()),
            name: Some(name.into()),
        }
    }
}

/// Definition of a tool the LLM can call. Mirrors the OpenAI function
/// spec: name, description, JSON Schema for parameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    /// JSON Schema for the tool's input parameters. Must be a
    /// well-formed JSON Schema object.
    pub parameters: serde_json::Value,
    /// Whether the tool supports a "strict" mode (OpenAI's strict
    /// function calling). Some providers ignore this.
    #[serde(default, skip_serializing_if = "is_false")]
    pub strict: bool,
}

fn is_false(b: &bool) -> bool { !*b }

/// A tool call the LLM wants to make. Always carries a unique ID
/// (the provider assigns it) so the tool result can be linked back.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// Arguments as a JSON object (parsed but not further validated —
    /// the tool handler does that).
    pub arguments: serde_json::Value,
}

/// Why the LLM stopped generating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishReason {
    /// LLM emitted a final text response.
    Stop,
    /// LLM wants to call one or more tools. The agent loop must execute
    /// them and call back with the results.
    ToolCalls,
    /// Token limit reached before the LLM could finish.
    Length,
    /// Provider-side refusal (content filter, etc.).
    ContentFilter,
    /// Anything else (the wire format returned an unknown value).
    Other,
}

/// Token usage for one request.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChatUsage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

/// The full response from one `chat()` call (non-streaming).
#[derive(Debug, Clone)]
pub struct ChatResponse {
    pub message: LlmMessage,
    pub finish_reason: FinishReason,
    pub usage: ChatUsage,
    /// Model name as reported by the provider (useful for logging
    /// and for cost estimation when the user supplied an alias).
    pub model: String,
}

/// Streaming event from `chat_stream()`. Allows the UI to render
/// partial text as the LLM generates it.
#[derive(Debug, Clone)]
pub enum LlmStreamEvent {
    /// First byte of a new assistant message.
    Start,
    /// Incremental text delta.
    TextDelta(String),
    /// A complete tool call (the LLM has decided to call a tool).
    /// When this fires, the stream is over for this turn.
    ToolCall(ToolCall),
    /// Stream is done.
    Done { finish_reason: FinishReason, usage: ChatUsage, model: String },
    /// The provider sent an error mid-stream.
    Error(String),
}

/// A request to the LLM. The provider may add provider-specific
/// parameters (e.g. `temperature`, `seed`) but those are out of scope
/// for the trait — set them on the concrete provider at construction.
#[derive(Debug, Clone)]
pub struct ChatRequest {
    pub messages: Vec<LlmMessage>,
    pub tools: Vec<ToolDefinition>,
    /// Identifier for the model the user picked in settings
    /// (e.g. `"gpt-5.4-mini"`, `"gpt-oss:20b"`).
    pub model: String,
    /// Hard cap on the model's output (in tokens). Optional; the
    /// provider may have its own default.
    pub max_tokens: Option<u32>,
}

/// Errors that can come back from any LLM provider.
#[derive(Debug, Error)]
pub enum LlmError {
    #[error("authentication failed: {0}")]
    Auth(String),
    #[error("rate limited; retry after {retry_after_secs}s")]
    RateLimit { retry_after_secs: u32 },
    #[error("context length exceeded: prompt has {prompt_tokens} tokens, max is {max_tokens}")]
    ContextLength { prompt_tokens: u32, max_tokens: u32 },
    #[error("model not found: {0}")]
    ModelNotFound(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("upstream error ({status}): {body}")]
    Upstream { status: u16, body: String },
    #[error("invalid response from provider: {0}")]
    InvalidResponse(String),
    #[error("cancelled by user")]
    Cancelled,
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// Abstract LLM provider. Every concrete provider (OpenAI-compat, and
/// future native Anthropic / Ollama-rest / etc.) implements this.
#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Provider identifier for logging / settings ("openai",
    /// "anthropic-compat", "ollama", etc.).
    fn name(&self) -> &str;

    /// One-shot chat completion. Returns the full response.
    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, LlmError>;

    /// Streaming chat completion. The provider sends events through
    /// the channel. The receiver should drain the channel until
    /// `Done` or `Error`. The provider closes the channel after
    /// `Done`/`Error`.
    ///
    /// Default implementation just calls `chat()` and replays the
    /// result through the channel. Concrete providers can override
    /// this with native SSE for true token-by-token streaming.
    async fn chat_stream(
        &self,
        req: &ChatRequest,
        tx: mpsc::UnboundedSender<LlmStreamEvent>,
    ) -> Result<(), LlmError> {
        let resp = self.chat(req).await?;
        let _ = tx.send(LlmStreamEvent::Start);
        if let Some(text) = &resp.message.content {
            if !text.is_empty() {
                let _ = tx.send(LlmStreamEvent::TextDelta(text.clone()));
            }
        }
        if let Some(calls) = resp.message.tool_calls.clone() {
            for call in calls {
                let _ = tx.send(LlmStreamEvent::ToolCall(call));
            }
        }
        let _ = tx.send(LlmStreamEvent::Done {
            finish_reason: resp.finish_reason,
            usage: resp.usage,
            model: resp.model,
        });
        Ok(())
    }
}
