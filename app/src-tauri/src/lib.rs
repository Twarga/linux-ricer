//! Tauri backend for the Linux Ricer desktop app.
//!
//! Thin bridge: the heavy lifting (LLM, agent loop, nine tools, Yeast)
//! all lives in the `linux-ricer` core crate. This layer exposes a few
//! IPC commands to the React frontend and forwards agent-loop events as
//! Tauri events the UI can subscribe to.

use std::path::PathBuf;
use std::process::Command;

use linux_ricer::llm::{
    run_agent_loop, AgentEvent, AgentLoopConfig, OpenAiCompatProvider, ToolExecConfig,
};
use linux_ricer::llm::{LlmMessage, LlmRole};
use linux_ricer::project::{self, NewProject, ProjectSummary};
use linux_ricer::settings::{set_api_key as keyring_set, Settings, PROVIDER_PRESETS};
use serde::Serialize;
use serde_json::Value;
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

/// Result of an agent run — reply text + conversation history for memory.
#[derive(Serialize)]
struct AgentRunResult {
    reply: String,
    history: Vec<LlmMessage>,
}

/// Run the agent loop for a prompt. Streams `agent://event` Tauri events
/// to the frontend as tool calls and text arrive, then resolves when the
/// loop finishes. Returns the reply text and the full message history
/// (for conversation memory).
///
/// `history`: prior conversation turns (empty for a fresh session).
/// `system_prompt`: optional custom system prompt (persona).
#[tauri::command]
async fn run_agent(
    app: tauri::AppHandle,
    prompt: String,
    history: Option<Vec<LlmMessage>>,
    system_prompt: Option<String>,
) -> Result<AgentRunResult, String> {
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
        system_prompt,
        model: Some(settings.ai.model.clone()),
        max_tokens: settings.ai.max_tokens.or(Some(4096)),
    };

    // Bridge the agent-loop channel to Tauri events.
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<AgentEvent>();
    let app_for_events = app.clone();
    let pump = tokio::spawn(async move {
        while let Some(ev) = rx.recv().await {
            let _ = app_for_events.emit("agent://event", &ev);
        }
    });

    let result = run_agent_loop(&provider, &prompt, &tool_config, &agent_config, &tx, history).await;
    drop(tx);
    let _ = pump.await;

    match result {
        Ok(r) => Ok(AgentRunResult {
            reply: r.reply,
            history: r.messages,
        }),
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

// ── Project workflow ───────────────────────────────────────────

/// A base image offered in the New Project dialog. Curated from yeast's
/// image manifest: auto-downloadable, cloud-init capable, desktop-suitable.
#[derive(Serialize)]
struct ImageInfo {
    id: String,
    label: String,
    description: String,
}

/// The base images we surface in the UI. Kept in sync with
/// `yeast/internal/images/manifest.go` (the downloadable subset).
#[tauri::command]
fn list_images() -> Vec<ImageInfo> {
    let rows = [
        ("debian-12", "Debian 12 (Bookworm)", "Rock-solid stability, minimal — the default"),
        ("debian-13", "Debian 13 (Trixie)", "Testing release, newer packages"),
        ("ubuntu-24.04", "Ubuntu 24.04 LTS", "Broad hardware + package support"),
        ("ubuntu-22.04", "Ubuntu 22.04 LTS", "Legacy LTS, stability-critical"),
        ("fedora-42", "Fedora 42", "Cutting-edge tooling, newest kernels"),
        ("fedora-41", "Fedora 41", "Balanced stable / bleeding-edge"),
    ];
    rows.iter()
        .map(|(id, label, desc)| ImageInfo {
            id: id.to_string(),
            label: label.to_string(),
            description: desc.to_string(),
        })
        .collect()
}

/// Options coming from the New Project dialog.
#[derive(serde::Deserialize)]
struct CreateProjectOpts {
    name: String,
    image: String,
    desktop: String,
    #[serde(default)]
    memory_mb: Option<u32>,
    #[serde(default)]
    cpus: Option<u32>,
    #[serde(default)]
    disk_size: Option<String>,
    #[serde(default)]
    vnc_port: Option<u16>,
}

/// Scaffold a new project folder with a valid yeast.yaml (GUI path, no AI).
#[tauri::command]
fn create_project(opts: CreateProjectOpts) -> Result<ProjectSummary, String> {
    let name = opts.name.trim();
    if name.is_empty() {
        return Err("project name is required".into());
    }
    // Keep names filesystem-safe (they become directory names).
    if name.contains(['/', '\\', '\0']) {
        return Err("project name contains invalid characters".into());
    }
    let workspace = resolve_workspace();
    std::fs::create_dir_all(&workspace).ok();
    if workspace.join(name).exists() {
        return Err(format!("project {name:?} already exists"));
    }

    let mut spec = NewProject::with_defaults(name, &opts.image, &opts.desktop);
    if let Some(m) = opts.memory_mb {
        spec.memory_mb = m;
    }
    if let Some(c) = opts.cpus {
        spec.cpus = c;
    }
    if let Some(d) = opts.disk_size {
        if !d.trim().is_empty() {
            spec.disk_size = d;
        }
    }
    if let Some(p) = opts.vnc_port {
        spec.vnc_port = p;
    }

    let dir = project::scaffold(&spec, &workspace, &resolve_yeast_bin())
        .map_err(|e| format!("create project: {e}"))?;
    Ok(ProjectSummary {
        name: spec.name,
        image: spec.image,
        desktop: spec.desktop,
        path: dir.to_string_lossy().into_owned(),
    })
}

/// List existing projects in the workspace.
#[tauri::command]
fn list_projects() -> Vec<ProjectSummary> {
    project::list(&resolve_workspace())
}

/// VM status for a project: whether it's running and its VNC display.
#[derive(Serialize, Default)]
struct StatusInfo {
    running: bool,
    status: String,
    vnc_host: Option<String>,
    vnc_port: Option<u16>,
    vnc_url: Option<String>,
}

/// Run `yeast status --json` and extract running state + VNC display.
#[tauri::command]
fn project_status(name: String) -> Result<StatusInfo, String> {
    let project_dir = resolve_workspace().join(&name);
    if !project_dir.exists() {
        return Err(format!("project {name:?} not found"));
    }
    let output = Command::new(resolve_yeast_bin())
        .args(["status", "--json"])
        .current_dir(&project_dir)
        .output()
        .map_err(|e| format!("failed to run yeast: {e}"))?;

    // A stopped/never-started project may exit non-zero or print nothing;
    // treat that as simply "not running" rather than an error.
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: Value = match serde_json::from_str(&stdout) {
        Ok(v) => v,
        Err(_) => return Ok(StatusInfo::default()),
    };

    let inst = parsed
        .get("instances")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first());

    let mut info = StatusInfo::default();
    if let Some(inst) = inst {
        info.status = inst.get("status").and_then(|v| v.as_str()).unwrap_or("").to_string();
        info.running = info.status.eq_ignore_ascii_case("running");
        if let Some(display) = inst.get("display") {
            info.vnc_host = display.get("host").and_then(|v| v.as_str()).map(str::to_string);
            info.vnc_port = display.get("port").and_then(|v| v.as_u64()).map(|p| p as u16);
            info.vnc_url = display.get("url").and_then(|v| v.as_str()).map(str::to_string);
        }
    }
    Ok(info)
}

/// Boot the VM (`yeast up`), then return its status (incl. VNC display).
#[tauri::command]
async fn build_project(name: String) -> Result<StatusInfo, String> {
    let project_dir = resolve_workspace().join(&name);
    if !project_dir.exists() {
        return Err(format!("project {name:?} not found"));
    }
    let output = Command::new(resolve_yeast_bin())
        .args(["up", "--json"])
        .current_dir(&project_dir)
        .output()
        .map_err(|e| format!("failed to run yeast up: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!("yeast up failed: {stderr}{stdout}"));
    }
    project_status(name)
}

/// Stop the VM (`yeast down`).
#[tauri::command]
async fn stop_project(name: String) -> Result<(), String> {
    let project_dir = resolve_workspace().join(&name);
    if !project_dir.exists() {
        return Err(format!("project {name:?} not found"));
    }
    let output = Command::new(resolve_yeast_bin())
        .args(["down"])
        .current_dir(&project_dir)
        .output()
        .map_err(|e| format!("failed to run yeast down: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

/// Restart the VM (down + up). Returns the new status.
#[tauri::command]
async fn restart_project(name: String) -> Result<StatusInfo, String> {
    let project_dir = resolve_workspace().join(&name);
    if !project_dir.exists() {
        return Err(format!("project {name:?} not found"));
    }
    let _ = Command::new(resolve_yeast_bin())
        .args(["down"])
        .current_dir(&project_dir)
        .output();
    build_project(name).await
}

/// Fetch the last chunk of VM logs.
#[tauri::command]
fn vm_logs(name: String) -> Result<String, String> {
    let project_dir = resolve_workspace().join(&name);
    if !project_dir.exists() {
        return Err(format!("project {name:?} not found"));
    }
    let output = Command::new(resolve_yeast_bin())
        .args(["logs", "desktop"])
        .current_dir(&project_dir)
        .output()
        .map_err(|e| format!("failed to run yeast logs: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if output.status.success() {
        Ok(stdout)
    } else {
        Ok(format!("{stderr}\n{stdout}"))
    }
}

/// List available models from the configured provider.
#[tauri::command]
async fn list_models() -> Result<Vec<String>, String> {
    let settings = Settings::load().map_err(|e| format!("{e}"))?;
    let base_url = settings.ai.effective_base_url();
    let api_key = if settings.ai.needs_api_key() {
        settings
            .resolve_api_key()
            .map(|(k, _)| k)
            .unwrap_or_default()
    } else {
        "local".to_string()
    };
    if api_key.is_empty() {
        return Ok(vec![settings.ai.model.clone()]);
    }
    let provider = OpenAiCompatProvider::new(&settings.ai.provider, &base_url, &api_key)
        .map_err(|e| format!("{e}"))?;
    match provider.test_connection().await {
        Ok(models) if !models.is_empty() => Ok(models),
        _ => Ok(vec![settings.ai.model.clone()]),
    }
}

/// Persist only the model name (for the chat dropdown).
#[tauri::command]
fn set_model(model: String) -> Result<(), String> {
    let mut settings = Settings::load().map_err(|e| format!("{e}"))?;
    settings.ai.model = model;
    settings.save().map_err(|e| format!("{e}"))
}

/// Take a screenshot of the running VM.
#[tauri::command]
async fn take_screenshot(name: String) -> Result<String, String> {
    let project_dir = resolve_workspace().join(&name);
    if !project_dir.exists() {
        return Err(format!("project {name:?} not found"));
    }
    let out_path = project_dir.join("screenshot.png");
    let output = Command::new(resolve_yeast_bin())
        .args(["screenshot", "desktop", "--output", &out_path.to_string_lossy()])
        .current_dir(&project_dir)
        .output()
        .map_err(|e| format!("screenshot: {e}"))?;
    if output.status.success() {
        Ok(out_path.to_string_lossy().into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

/// List snapshots for a project's VM.
#[tauri::command]
fn list_snapshots(name: String) -> Result<String, String> {
    let project_dir = resolve_workspace().join(&name);
    if !project_dir.exists() {
        return Err(format!("project {name:?} not found"));
    }
    let output = Command::new(resolve_yeast_bin())
        .args(["snapshots", "desktop", "--json"])
        .current_dir(&project_dir)
        .output()
        .map_err(|e| format!("snapshots: {e}"))?;
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Create a snapshot of the VM.
#[tauri::command]
async fn create_snapshot(name: String, snap_name: String) -> Result<(), String> {
    let project_dir = resolve_workspace().join(&name);
    if !project_dir.exists() {
        return Err(format!("project {name:?} not found"));
    }
    let output = Command::new(resolve_yeast_bin())
        .args(["snapshot", "desktop", &snap_name])
        .current_dir(&project_dir)
        .output()
        .map_err(|e| format!("snapshot: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

/// Restore a snapshot.
#[tauri::command]
async fn restore_snapshot(name: String, snap_name: String) -> Result<(), String> {
    let project_dir = resolve_workspace().join(&name);
    if !project_dir.exists() {
        return Err(format!("project {name:?} not found"));
    }
    let output = Command::new(resolve_yeast_bin())
        .args(["restore", "desktop", &snap_name])
        .current_dir(&project_dir)
        .output()
        .map_err(|e| format!("restore: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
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
            export_project,
            list_images,
            create_project,
            list_projects,
            project_status,
            build_project,
            stop_project,
            restart_project,
            vm_logs,
            list_models,
            set_model,
            take_screenshot,
            list_snapshots,
            create_snapshot,
            restore_snapshot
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
