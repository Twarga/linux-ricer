//! Tauri backend for the Linux Ricer desktop app.
//!
//! Thin bridge: the heavy lifting (LLM, agent loop, nine tools, Yeast)
//! all lives in the `linux-ricer` core crate. This layer exposes a few
//! IPC commands to the React frontend and forwards agent-loop events as
//! Tauri events the UI can subscribe to.

use std::path::PathBuf;

use linux_ricer::llm::{
    run_agent_loop, AgentEvent, AgentLoopConfig, OpenAiCompatProvider, ToolExecConfig,
};
use linux_ricer::settings::{set_api_key as keyring_set, Settings, PROVIDER_PRESETS};
use serde::Serialize;
use tauri::{Emitter, Manager, State};

mod bridge;
use bridge::BridgeRegistry;

/// Test-only re-export so the integration test can drive the bridge
/// through its public `start()` + `BridgeRegistry` surface.
#[doc(hidden)]
pub mod testonly_bridge {
    pub use crate::bridge::{start, BridgeRegistry};
}

/// A provider preset, serialized for the settings dropdown in the UI.
#[derive(Serialize)]
struct ProviderInfo {
    id: String,
    label: String,
    base_url: String,
    default_model: String,
    needs_key: bool,
}

/// The current AI configuration, shown in the status bar.
#[derive(Serialize)]
struct AiStatus {
    provider: String,
    model: String,
    base_url: String,
    has_key: bool,
}

/// List the built-in provider presets for the settings dropdown.
#[tauri::command]
fn list_providers() -> Vec<ProviderInfo> {
    PROVIDER_PRESETS
        .iter()
        .map(|p| ProviderInfo {
            id: p.id.to_string(),
            label: p.label.to_string(),
            base_url: p.base_url.to_string(),
            default_model: p.default_model.to_string(),
            needs_key: p.needs_key,
        })
        .collect()
}

/// Report the resolved AI status (provider, model, whether a key is set).
#[tauri::command]
fn ai_status() -> AiStatus {
    let settings = Settings::load().unwrap_or_default();
    let has_key = settings.resolve_api_key().is_ok() || !settings.ai.needs_api_key();
    AiStatus {
        provider: settings.ai.provider.clone(),
        model: settings.ai.model.clone(),
        base_url: settings.ai.effective_base_url(),
        has_key,
    }
}

fn resolve_yeast_bin() -> PathBuf {
    std::env::var("YEAST_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("yeast"))
}

fn resolve_workspace() -> PathBuf {
    if let Ok(p) = std::env::var("LINUX_RICER_WORKSPACE") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(".local/share/linux-ricer/workspace")
}

/// Run the agent loop for a prompt. Streams `agent://event` Tauri events
/// to the frontend as tool calls and text arrive, then resolves when the
/// loop finishes. Returns the final reply text (or an error string).
#[tauri::command]
async fn run_agent(app: tauri::AppHandle, prompt: String) -> Result<String, String> {
    if prompt.trim().is_empty() {
        return Err("prompt is empty".into());
    }
    let settings = Settings::load().map_err(|e| format!("load settings: {e}"))?;

    let base_url = settings.ai.effective_base_url();
    let api_key = if settings.ai.needs_api_key() {
        settings
            .resolve_api_key()
            .map(|(k, _)| k)
            .map_err(|e| format!("no API key: {e}"))?
    } else {
        "local".to_string()
    };
    let provider = OpenAiCompatProvider::new(&settings.ai.provider, &base_url, &api_key)
        .map_err(|e| format!("provider: {e}"))?;

    let workspace = resolve_workspace();
    std::fs::create_dir_all(&workspace).ok();
    let tool_config = ToolExecConfig::new(resolve_yeast_bin(), workspace);

    let agent_config = AgentLoopConfig {
        max_iterations: 12,
        model: Some(settings.ai.model.clone()),
        max_tokens: settings.ai.max_tokens.or(Some(4096)),
        ..Default::default()
    };

    // Bridge the agent-loop channel to Tauri events.
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<AgentEvent>();
    let app_for_events = app.clone();
    let pump = tokio::spawn(async move {
        while let Some(ev) = rx.recv().await {
            // Forward every event verbatim; the frontend discriminates.
            let _ = app_for_events.emit("agent://event", &ev);
        }
    });

    let result = run_agent_loop(&provider, &prompt, &tool_config, &agent_config, &tx).await;
    drop(tx);
    let _ = pump.await;

    match result {
        Ok(r) => Ok(r.reply),
        Err(e) => Err(format!("{e}")),
    }
}

/// Start (or reuse) a WebSocket→TCP bridge for a VM's VNC display and
/// return the `ws://` URL for noVNC. `host`/`port` come from the VNC
/// display info (default 127.0.0.1:5901).
#[tauri::command]
async fn start_vnc_bridge(
    registry: State<'_, BridgeRegistry>,
    host: String,
    port: u16,
) -> Result<String, String> {
    bridge::start(&registry, host, port).await
}

/// Return the full settings struct so the dialog can pre-populate fields.
#[tauri::command]
fn get_settings() -> Result<Settings, String> {
    Settings::load().map_err(|e| format!("{e}"))
}

/// Persist updated settings (provider, model, UI, tool toggles).
/// Does NOT touch the API key — that goes through `set_api_key_cmd`.
#[tauri::command]
fn save_settings(settings: Settings) -> Result<(), String> {
    settings.save().map_err(|e| format!("{e}"))
}

/// Store an API key in the OS keyring for the given provider.
#[tauri::command]
fn set_api_key_cmd(provider: String, key: String) -> Result<(), String> {
    keyring_set(&provider, &key).map_err(|e| format!("{e}"))
}

/// Run `yeast export --type <format>` for a project and return the output.
#[tauri::command]
async fn export_project(
    project_name: String,
    format: String,
) -> Result<String, String> {
    let workspace = resolve_workspace();
    let project_dir = workspace.join(&project_name);
    if !project_dir.exists() {
        return Err(format!("project {project_name:?} not found in workspace"));
    }
    let yeast = resolve_yeast_bin();
    let output = std::process::Command::new(&yeast)
        .args(["export", "--type", &format])
        .current_dir(&project_dir)
        .output()
        .map_err(|e| format!("failed to run yeast: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if output.status.success() {
        Ok(stdout)
    } else {
        Err(format!("{stderr}\n{stdout}"))
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(BridgeRegistry::default())
        .invoke_handler(tauri::generate_handler![
            list_providers,
            ai_status,
            run_agent,
            start_vnc_bridge,
            get_settings,
            save_settings,
            set_api_key_cmd,
            export_project
        ])
        .setup(|app| {
            // Surface the main window on launch.
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
