//! linux-ricer — AI-powered desktop ricing workbench.
//!
//! See `LINUX_RICER_AI_ARCHITECTURE.md` for the overall design.
//! Phase 2 work in progress: scaffold, LLM client, MCP server,
//! harness, Tauri UI. The `llm` module is the first to land.

pub mod llm;
pub mod mcp;
pub mod project;
pub mod settings;
