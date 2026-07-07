//! LLM client abstractions and concrete providers.
//!
//! Architecture (see `LINUX_RICER_AI_ARCHITECTURE.md`):
//!
//! ```text
//!   Tool loop (in `tool_loop.rs`)
//!        ↓ calls
//!   LlmProvider trait (in `provider.rs`)
//!        ↓ implemented by
//!   OpenAiCompatProvider (in `openai_compat.rs`)
//! ```
//!
//! All providers expose the same async `chat()` API. The tool loop is
//! provider-agnostic — it doesn't know or care whether the LLM is
//! OpenAI, Anthropic (via their OpenAI-compat endpoint), Ollama, or
//! vLLM.

pub mod openai_compat;
pub mod pricing;
pub mod prompt;
pub mod provider;
pub mod schema;
pub mod tool_exec;
pub mod tool_loop;

pub use openai_compat::OpenAiCompatProvider;
pub use pricing::{estimate_cost, ModelPricing};
pub use prompt::build_system_prompt;
pub use provider::{
    ChatRequest, ChatResponse, ChatUsage, FinishReason, LlmMessage, LlmProvider, LlmRole,
    LlmStreamEvent, ToolCall, ToolDefinition,
};
pub use tool_exec::{execute_tool, ToolExecConfig, ToolExecError};
pub use tool_loop::{run_agent_loop, AgentEvent, AgentLoopConfig, AgentLoopError, AgentLoopResult};

/// Re-export the canonical LLM error type from the provider module.
pub use provider::LlmError;
