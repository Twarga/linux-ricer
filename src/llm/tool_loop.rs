//! Agent loop — the core of linux-ricer's LLM-driven automation.
//!
//! Sends messages + tools to the LLM, executes any tool_calls,
//! appends results, and loops until the LLM returns a final answer
//! or hits `max_iterations`.
//!
//! ```text
//!   user prompt
//!       ↓
//!   ┌─► LLM (messages + tools)
//!   │       ↓
//!   │   tool_calls? ──yes──► execute tools ──► append results ──┐
//!   │       │                                                    │
//!   │      no                                                    │
//!   │       ↓                                                    │
//!   │   final answer ◄───────────────────────────────────────────┘
//!   └────────────────────────────────────────────────────────────
//! ```

use super::provider::{ChatRequest, ChatUsage, LlmError, LlmMessage, LlmProvider, LlmRole, ToolCall};
use super::schema::nine_tool_definitions;
use super::prompt::build_system_prompt;
use super::tool_exec::{execute_tool, ToolExecConfig, ToolExecError};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Events emitted by the agent loop for UI streaming.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AgentEvent {
    /// LLM started generating.
    Start { iteration: u32 },
    /// Text delta from the LLM.
    TextDelta(String),
    /// LLM wants to call a tool.
    ToolCallStart { call: ToolCall, iteration: u32 },
    /// Tool execution finished.
    ToolCallDone { call_id: String, name: String, result: serde_json::Value, iteration: u32 },
    /// Agent loop finished.
    Done {
        reply: String,
        total_iterations: u32,
        usage: ChatUsage,
        model: String,
    },
    /// An error occurred.
    Error { message: String },
}

/// Configuration for the agent loop.
pub struct AgentLoopConfig {
    /// Max iterations before the loop gives up (prevents infinite loops).
    pub max_iterations: u32,
    /// System prompt override. If None, uses the default from `build_system_prompt`.
    pub system_prompt: Option<String>,
    /// Model to use (overrides settings).
    pub model: Option<String>,
    /// Max tokens per LLM call.
    pub max_tokens: Option<u32>,
}

impl Default for AgentLoopConfig {
    fn default() -> Self {
        Self {
            max_iterations: 8,
            system_prompt: None,
            model: None,
            max_tokens: Some(4096),
        }
    }
}

/// Result of the agent loop.
pub struct AgentLoopResult {
    /// The final assistant reply.
    pub reply: String,
    /// Number of LLM round-trips performed.
    pub iterations: u32,
    /// Accumulated token usage across all iterations.
    pub total_usage: ChatUsage,
    /// Model used.
    pub model: String,
    /// Full message history (for context window management).
    pub messages: Vec<LlmMessage>,
}

/// Errors from the agent loop.
#[derive(Debug, thiserror::Error)]
pub enum AgentLoopError {
    #[error("LLM error: {0}")]
    Llm(#[from] LlmError),

    #[error("tool execution error: {0}")]
    Tool(#[from] ToolExecError),

    #[error("max iterations ({0}) exceeded without a final answer")]
    MaxIterations(u32),

    #[error("loop cancelled")]
    Cancelled,
}

/// Run the agent loop: send prompt → execute tools → loop → final answer.
///
/// The `tx` channel receives `AgentEvent`s for UI streaming. If `tx` is
/// dropped (UI closed), the loop stops early.
///
/// If `prior_messages` is non-empty, they are prepended after the system
/// prompt (conversation memory). The new `user_prompt` is appended last.
pub async fn run_agent_loop<P: LlmProvider>(
    provider: &P,
    user_prompt: &str,
    tool_config: &ToolExecConfig,
    agent_config: &AgentLoopConfig,
    tx: &tokio::sync::mpsc::UnboundedSender<AgentEvent>,
    prior_messages: Option<Vec<LlmMessage>>,
) -> Result<AgentLoopResult, AgentLoopError> {
    let tools = nine_tool_definitions();
    let system_text = agent_config.system_prompt.clone()
        .unwrap_or_else(build_system_prompt);

    let mut messages = vec![LlmMessage::system(&system_text)];
    if let Some(prior) = prior_messages {
        for msg in prior {
            if msg.role != LlmRole::System {
                messages.push(msg);
            }
        }
    }
    messages.push(LlmMessage::user(user_prompt));

    let model = agent_config.model.clone().unwrap_or_default();
    let mut total_usage = ChatUsage::default();
    let mut final_reply = String::new();

    for iteration in 0..agent_config.max_iterations {
        // Check if UI was dropped
        if tx.is_closed() {
            return Err(AgentLoopError::Cancelled);
        }

        let _ = tx.send(AgentEvent::Start { iteration });

        let req = ChatRequest {
            messages: messages.clone(),
            tools: tools.clone(),
            model: model.clone(),
            max_tokens: agent_config.max_tokens,
        };

        let response = provider.chat(&req).await?;

        // Accumulate usage
        total_usage.prompt_tokens += response.usage.prompt_tokens;
        total_usage.completion_tokens += response.usage.completion_tokens;
        total_usage.total_tokens += response.usage.total_tokens;

        match response.finish_reason {
            super::provider::FinishReason::ToolCalls => {
                // LLM wants to call tools
                if let Some(ref content) = response.message.content {
                    if !content.is_empty() {
                        let _ = tx.send(AgentEvent::TextDelta(content.clone()));
                    }
                }

                let calls = response.message.tool_calls.clone().unwrap_or_default();

                // Append the assistant message with tool_calls
                messages.push(response.message.clone());

                // Execute each tool call
                for call in &calls {
                    let _ = tx.send(AgentEvent::ToolCallStart {
                        call: call.clone(),
                        iteration,
                    });

                    let result = execute_tool(call, tool_config).await;

                    let result_value = match result {
                        Ok(v) => v,
                        Err(e) => json!({"error": e.to_string(), "tool": call.name}),
                    };

                    let _ = tx.send(AgentEvent::ToolCallDone {
                        call_id: call.id.clone(),
                        name: call.name.clone(),
                        result: result_value.clone(),
                        iteration,
                    });

                    // Append tool result message
                    messages.push(LlmMessage::tool_result(
                        &call.id,
                        &call.name,
                        serde_json::to_string(&result_value).unwrap_or_default(),
                    ));
                }
            }
            _ => {
                // Final answer (Stop, Length, ContentFilter, Other)
                if let Some(ref content) = response.message.content {
                    final_reply = content.clone();
                    let _ = tx.send(AgentEvent::TextDelta(content.clone()));
                }
                messages.push(response.message);

                let _ = tx.send(AgentEvent::Done {
                    reply: final_reply.clone(),
                    total_iterations: iteration + 1,
                    usage: total_usage.clone(),
                    model: response.model.clone(),
                });

                return Ok(AgentLoopResult {
                    reply: final_reply,
                    iterations: iteration + 1,
                    total_usage,
                    model: response.model,
                    messages,
                });
            }
        }
    }

    // Exhausted max iterations
    let err_msg = format!("max iterations ({}) exceeded", agent_config.max_iterations);
    let _ = tx.send(AgentEvent::Error { message: err_msg.clone() });
    Err(AgentLoopError::MaxIterations(agent_config.max_iterations))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::provider::{ChatResponse, FinishReason};
    use async_trait::async_trait;
    use std::sync::{Arc, Mutex};

    /// Mock provider that returns scripted responses.
    struct MockProvider {
        responses: Arc<Mutex<Vec<ChatResponse>>>,
    }

    impl MockProvider {
        fn new(responses: Vec<ChatResponse>) -> Self {
            Self {
                responses: Arc::new(Mutex::new(responses.into_iter().collect())),
            }
        }
    }

    #[async_trait]
    impl LlmProvider for MockProvider {
        fn name(&self) -> &str { "mock" }

        async fn chat(&self, _req: &ChatRequest) -> Result<ChatResponse, LlmError> {
            let mut responses = self.responses.lock().unwrap();
            responses.pop().ok_or_else(|| LlmError::InvalidResponse("no more mock responses".into()))
        }
    }

    fn mock_config() -> ToolExecConfig {
        ToolExecConfig::new(
            std::path::PathBuf::from("/usr/bin/false"), // will fail CLI calls
            std::path::PathBuf::from("/tmp/test-workspace"),
        )
    }

    fn tool_call_response(call_id: &str, tool_name: &str, args: serde_json::Value) -> ChatResponse {
        ChatResponse {
            message: LlmMessage::assistant_with_tool_calls(
                None,
                vec![ToolCall {
                    id: call_id.into(),
                    name: tool_name.into(),
                    arguments: args,
                }],
            ),
            finish_reason: FinishReason::ToolCalls,
            usage: ChatUsage { prompt_tokens: 10, completion_tokens: 5, total_tokens: 15 },
            model: "mock-model".into(),
        }
    }

    fn final_response(text: &str) -> ChatResponse {
        ChatResponse {
            message: LlmMessage::assistant(text),
            finish_reason: FinishReason::Stop,
            usage: ChatUsage { prompt_tokens: 20, completion_tokens: 10, total_tokens: 30 },
            model: "mock-model".into(),
        }
    }

    #[tokio::test]
    async fn single_turn_no_tools() {
        let provider = MockProvider::new(vec![final_response("Hello!")]);
        let config = mock_config();
        let agent_config = AgentLoopConfig::default();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let result = run_agent_loop(&provider, "hi", &config, &agent_config, &tx, None).await.unwrap();
        drop(tx); // close channel so recv returns None
        assert_eq!(result.reply, "Hello!");
        assert_eq!(result.iterations, 1);

        // Drain events
        let events: Vec<_> = {
            let mut v = Vec::new();
            while let Ok(ev) = rx.try_recv() { v.push(ev); }
            v
        };
        assert!(events.iter().any(|e| matches!(e, AgentEvent::Done { .. })));
    }

    #[tokio::test]
    async fn tool_call_then_final() {
        // First response: tool call. Second: final answer.
        let provider = MockProvider::new(vec![
            final_response("Done!"),
            tool_call_response("call_1", "generate_ricespec", json!({"name": "test"})),
        ]);
        let config = mock_config();
        let agent_config = AgentLoopConfig::default();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

        let result = run_agent_loop(&provider, "make a rice", &config, &agent_config, &tx, None).await.unwrap();
        drop(tx);
        assert_eq!(result.reply, "Done!");
        assert_eq!(result.iterations, 2);

        let events: Vec<_> = {
            let mut v = Vec::new();
            while let Ok(ev) = rx.try_recv() { v.push(ev); }
            v
        };
        assert!(events.iter().any(|e| matches!(e, AgentEvent::ToolCallStart { .. })));
        assert!(events.iter().any(|e| matches!(e, AgentEvent::ToolCallDone { .. })));
    }

    #[tokio::test]
    async fn max_iterations_exceeded() {
        // Always return tool calls — never a final answer
        let provider = MockProvider::new(vec![
            tool_call_response("c5", "generate_ricespec", json!({"x": 5})),
            tool_call_response("c4", "generate_ricespec", json!({"x": 4})),
            tool_call_response("c3", "generate_ricespec", json!({"x": 3})),
            tool_call_response("c2", "generate_ricespec", json!({"x": 2})),
            tool_call_response("c1", "generate_ricespec", json!({"x": 1})),
        ]);
        let config = mock_config();
        let agent_config = AgentLoopConfig { max_iterations: 3, ..Default::default() };
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();

        let result = run_agent_loop(&provider, "loop forever", &config, &agent_config, &tx, None).await;
        assert!(matches!(result, Err(AgentLoopError::MaxIterations(3))));
    }

    #[tokio::test]
    async fn cancelled_when_tx_dropped() {
        let provider = MockProvider::new(vec![final_response("ok")]);
        let config = mock_config();
        let agent_config = AgentLoopConfig::default();
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        drop(rx); // drop receiver

        let result = run_agent_loop(&provider, "hi", &config, &agent_config, &tx, None).await;
        assert!(matches!(result, Err(AgentLoopError::Cancelled)));
    }
}
