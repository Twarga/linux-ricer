//! linux-ricer — AI-powered desktop ricing workbench.
//!
//! v0.1 binary surface:
//!   linux-ricer chat "make a dark green i3 rice called TwargaOS"
//!     — loads settings.toml + key, runs the AGENT LOOP (LLM + the nine
//!       tools driving Yeast), and streams tool calls + text as they
//!       happen.
//!   linux-ricer ask "..."
//!     — single-shot, no tools. Just streams the model's reply. For
//!       quick questions and connectivity testing.
//!   linux-ricer providers
//!     — list the built-in provider presets (base URLs + default model).
//!   linux-ricer mcp serve
//!     — exposes the 9 tools as an MCP server over stdio.
//!
//! The Tauri UI is the user-facing surface; this CLI is for testing,
//! scripting, and headless CI.

use clap::{Parser, Subcommand};
use linux_ricer::llm::{
    run_agent_loop, AgentEvent, AgentLoopConfig, ChatRequest, LlmMessage, LlmProvider,
    LlmStreamEvent, OpenAiCompatProvider, ToolExecConfig,
};
use linux_ricer::mcp::McpServer;
use linux_ricer::settings::{preset_for, Settings, PROVIDER_PRESETS};
use std::io::{self, Write};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "linux-ricer",
    version,
    about = "AI-powered desktop ricing workbench",
    long_about = None,
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,

    /// Print tool calls and other events as JSON to stderr
    #[arg(long, global = true)]
    events: bool,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run the full agent loop: the LLM plans, calls the nine tools to
    /// drive Yeast, and builds the rice. This is the real product.
    Chat {
        /// The user's ricing prompt.
        prompt: Vec<String>,
        /// Max agent iterations before giving up.
        #[arg(long, default_value_t = 12)]
        max_iterations: u32,
    },
    /// Single prompt, no tools — just stream the reply. For testing a
    /// provider connection or asking a quick question.
    Ask {
        /// The prompt.
        prompt: Vec<String>,
    },
    /// List the built-in provider presets.
    Providers,
    /// Start the MCP server over stdio (Phase 2.9 — not yet wired).
    Mcp {
        #[command(subcommand)]
        action: McpCmd,
    },
}

#[derive(Subcommand)]
enum McpCmd {
    /// Run the server, reading JSON-RPC from stdin and writing to stdout.
    Serve,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Chat { prompt, max_iterations } => {
            cmd_chat(prompt.join(" "), max_iterations, cli.events).await
        }
        Cmd::Ask { prompt } => cmd_ask(prompt.join(" "), cli.events).await,
        Cmd::Providers => {
            cmd_providers();
            Ok(())
        }
        Cmd::Mcp { action: McpCmd::Serve } => cmd_mcp_serve().await,
    }
}

/// Build a provider from settings, resolving base_url via presets and
/// the API key via env/keyring (skipped for keyless providers).
fn build_provider(settings: &Settings) -> Result<OpenAiCompatProvider, Box<dyn std::error::Error>> {
    let base_url = settings.ai.effective_base_url();
    let api_key = if settings.ai.needs_api_key() {
        let (key, _source) = settings
            .resolve_api_key()
            .map_err(|e| format!("could not resolve API key: {e}"))?;
        key
    } else {
        // Keyless providers (Ollama) still need a non-empty placeholder.
        "local".to_string()
    };
    OpenAiCompatProvider::new(&settings.ai.provider, &base_url, &api_key)
        .map_err(|e| e.into())
}

/// Locate the yeast binary: $YEAST_BIN, else the first `yeast` on PATH,
/// else the workspace-relative debug build, else bare "yeast".
fn resolve_yeast_bin() -> PathBuf {
    if let Ok(p) = std::env::var("YEAST_BIN") {
        return PathBuf::from(p);
    }
    PathBuf::from("yeast")
}

/// Workspace root where projects are created. $LINUX_RICER_WORKSPACE or
/// ~/.local/share/linux-ricer/workspace.
fn resolve_workspace() -> PathBuf {
    if let Ok(p) = std::env::var("LINUX_RICER_WORKSPACE") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(".local/share/linux-ricer/workspace")
}

async fn cmd_chat(
    prompt: String,
    max_iterations: u32,
    events: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if prompt.is_empty() {
        eprintln!("error: prompt is required");
        std::process::exit(2);
    }
    let settings = Settings::load()?;
    let provider = build_provider(&settings)?;

    let workspace = resolve_workspace();
    std::fs::create_dir_all(&workspace).ok();
    let tool_config = ToolExecConfig::new(resolve_yeast_bin(), workspace.clone());

    let agent_config = AgentLoopConfig {
        max_iterations,
        model: Some(settings.ai.model.clone()),
        max_tokens: settings.ai.effective_max_tokens(),
        ..Default::default()
    };

    if events {
        eprintln!("[event] provider = {}", settings.ai.provider);
        eprintln!("[event] base_url = {}", settings.ai.effective_base_url());
        eprintln!("[event] model = {}", settings.ai.model);
        eprintln!("[event] workspace = {}", workspace.display());
    }

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let loop_handle = tokio::spawn(async move {
        run_agent_loop(&provider, &prompt, &tool_config, &agent_config, &tx, None).await
    });

    let mut stdout = io::stdout().lock();
    while let Some(ev) = rx.recv().await {
        match ev {
            AgentEvent::Start { iteration } => {
                if events {
                    eprintln!("[event] iteration {iteration} start");
                }
            }
            AgentEvent::TextDelta(s) => {
                stdout.write_all(s.as_bytes())?;
                stdout.flush()?;
            }
            AgentEvent::ToolCallStart { call, iteration } => {
                eprintln!(
                    "\n\x1b[36m▸ [{iteration}] {}\x1b[0m {}",
                    call.name, call.arguments
                );
            }
            AgentEvent::ToolCallDone { name, result, .. } => {
                let status = result.get("status").and_then(|v| v.as_str()).unwrap_or("done");
                eprintln!("\x1b[32m✓ {name}: {status}\x1b[0m");
                if events {
                    eprintln!("  result: {result}");
                }
            }
            AgentEvent::Done { total_iterations, usage, model, .. } => {
                eprintln!(
                    "\n\x1b[90m— done in {total_iterations} iterations · {} tokens · {model}\x1b[0m",
                    usage.total_tokens
                );
            }
            AgentEvent::Error { message } => {
                eprintln!("\n\x1b[31merror: {message}\x1b[0m");
            }
        }
    }

    match loop_handle.await? {
        Ok(_) => Ok(()),
        Err(e) => {
            eprintln!("\nagent loop failed: {e}");
            std::process::exit(1);
        }
    }
}

async fn cmd_ask(prompt: String, events: bool) -> Result<(), Box<dyn std::error::Error>> {
    if prompt.is_empty() {
        eprintln!("error: prompt is required");
        std::process::exit(2);
    }
    let settings = Settings::load()?;
    let provider = build_provider(&settings)?;

    let req = ChatRequest {
        messages: vec![
            LlmMessage::system("You are linux-ricer. Reply concisely."),
            LlmMessage::user(&prompt),
        ],
        tools: vec![],
        model: settings.ai.model.clone(),
        max_tokens: settings.ai.effective_max_tokens(),
    };
    if events {
        eprintln!("[event] model = {}", settings.ai.model);
        eprintln!("[event] base_url = {}", settings.ai.effective_base_url());
    }
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let stream_handle = tokio::spawn(async move {
        let _ = provider.chat_stream(&req, tx).await;
    });
    let mut stdout = io::stdout().lock();
    while let Some(ev) = rx.recv().await {
        match ev {
            LlmStreamEvent::Start => {
                if events { eprintln!("[event] start"); }
            }
            LlmStreamEvent::TextDelta(s) => {
                stdout.write_all(s.as_bytes())?;
                stdout.flush()?;
            }
            LlmStreamEvent::ToolCall(call) => {
                if events {
                    eprintln!("\n[tool_call] {} ({})", call.name, call.id);
                }
            }
            LlmStreamEvent::Done { finish_reason, usage, model } => {
                if events {
                    eprintln!(
                        "\n[done] model={model} finish={finish_reason:?} tokens={}",
                        usage.total_tokens
                    );
                }
            }
            LlmStreamEvent::Error(e) => {
                eprintln!("[stream error] {e}");
            }
        }
    }
    stream_handle.await?;
    Ok(())
}

/// Run the MCP server over stdio: exposes the nine tools to any MCP
/// client (Claude Desktop, Cursor, VS Code). No API key needed — the
/// client's own model drives the tools.
async fn cmd_mcp_serve() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = resolve_workspace();
    std::fs::create_dir_all(&workspace).ok();
    let tool_config = ToolExecConfig::new(resolve_yeast_bin(), workspace);
    let server = McpServer::new(tool_config);
    server.run_stdio().await?;
    Ok(())
}

#[allow(clippy::print_literal)] // aligned header row reads clearer with explicit args
fn cmd_providers() {
    println!("Built-in provider presets (set `provider` in settings.toml):\n");
    println!("  {:<10} {:<34} {}", "ID", "BASE URL", "DEFAULT MODEL");
    println!("  {:<10} {:<34} {}", "──", "────────", "─────────────");
    for p in PROVIDER_PRESETS {
        let key = if p.needs_key { "" } else { "  (no key needed)" };
        println!(
            "  {:<10} {:<34} {}{}",
            p.id, p.base_url, p.default_model, key
        );
    }
    println!("\nExample settings.toml:");
    if let Some(k) = preset_for("kimi") {
        println!("  [ai]\n  provider = \"{}\"\n  model = \"{}\"", k.id, k.default_model);
    }
    println!("\nStore the key with the keyring, or set LINUX_RICER_API_KEY.");
}
