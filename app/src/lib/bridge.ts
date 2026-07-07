// Typed wrappers over the Tauri IPC surface exposed by src-tauri/src/lib.rs.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface ProviderInfo {
  id: string;
  label: string;
  base_url: string;
  default_model: string;
  needs_key: boolean;
}

export interface AiStatus {
  provider: string;
  model: string;
  base_url: string;
  has_key: boolean;
}

// Mirrors the Rust `AgentEvent` enum (serde externally-tagged: each
// variant is an object with a single key naming the variant).
export type AgentEvent =
  | { Start: { iteration: number } }
  | { TextDelta: string }
  | { ToolCallStart: { call: ToolCall; iteration: number } }
  | {
      ToolCallDone: {
        call_id: string;
        name: string;
        result: unknown;
        iteration: number;
      };
    }
  | {
      Done: {
        reply: string;
        total_iterations: number;
        usage: { total_tokens: number };
        model: string;
      };
    }
  | { Error: { message: string } };

export interface ToolCall {
  id: string;
  name: string;
  arguments: unknown;
}

export function listProviders(): Promise<ProviderInfo[]> {
  return invoke("list_providers");
}

export function aiStatus(): Promise<AiStatus> {
  return invoke("ai_status");
}

export function runAgent(
  prompt: string,
  history?: LlmMessage[],
  systemPrompt?: string,
): Promise<AgentRunResult> {
  return invoke("run_agent", {
    prompt,
    history: history ?? null,
    systemPrompt: systemPrompt ?? null,
  });
}

export interface AgentRunResult {
  reply: string;
  history: LlmMessage[];
}

export interface LlmMessage {
  role: "system" | "user" | "assistant" | "tool";
  content?: string | null;
  tool_calls?: { id: string; name: string; arguments: unknown }[] | null;
  tool_call_id?: string | null;
  name?: string | null;
}

// Start (or reuse) the WebSocket->TCP VNC bridge for a VM display.
// Returns the ws:// URL for noVNC.
export function startVncBridge(host: string, port: number): Promise<string> {
  return invoke("start_vnc_bridge", { host, port });
}

// Subscribe to streamed agent events. Returns an unlisten function.
export function onAgentEvent(
  handler: (ev: AgentEvent) => void
): Promise<UnlistenFn> {
  return listen<AgentEvent>("agent://event", (e) => handler(e.payload));
}

// ── Settings + Export ──────────────────────────────────────────

export interface AppSettings {
  ai: {
    provider: string;
    model: string;
    base_url: string;
    max_tokens: number | null;
    tools_disabled: boolean;
  };
  ui: { theme: string; accent: string };
  tools: Record<string, boolean>;
}

export function getSettings(): Promise<AppSettings> {
  return invoke("get_settings");
}

export function saveSettings(settings: AppSettings): Promise<void> {
  return invoke("save_settings", { settings });
}

export function setApiKey(provider: string, key: string): Promise<void> {
  return invoke("set_api_key_cmd", { provider, key });
}

export function exportProject(
  projectName: string,
  format: string
): Promise<string> {
  return invoke("export_project", { projectName, format });
}

// ── Projects + Images + VM lifecycle ───────────────────────────

export interface ImageInfo {
  id: string;
  label: string;
  description: string;
}

export interface ProjectSummary {
  name: string;
  image: string;
  desktop: string;
  path: string;
}

export interface CreateProjectOpts {
  name: string;
  image: string;
  desktop: string;
  memory_mb?: number;
  cpus?: number;
  disk_size?: string;
  vnc_port?: number;
}

export interface StatusInfo {
  running: boolean;
  status: string;
  vnc_host: string | null;
  vnc_port: number | null;
  vnc_url: string | null;
}

export function listImages(): Promise<ImageInfo[]> {
  return invoke("list_images");
}

export function createProject(opts: CreateProjectOpts): Promise<ProjectSummary> {
  return invoke("create_project", { opts });
}

export function listProjects(): Promise<ProjectSummary[]> {
  return invoke("list_projects");
}

export function projectStatus(name: string): Promise<StatusInfo> {
  return invoke("project_status", { name });
}

export function buildProject(name: string): Promise<StatusInfo> {
  return invoke("build_project", { name });
}

export function stopProject(name: string): Promise<void> {
  return invoke("stop_project", { name });
}

export function restartProject(name: string): Promise<StatusInfo> {
  return invoke("restart_project", { name });
}

export function vmLogs(name: string): Promise<string> {
  return invoke("vm_logs", { name });
}

export function listModels(): Promise<string[]> {
  return invoke("list_models");
}

export function setModel(model: string): Promise<void> {
  return invoke("set_model", { model });
}

export function takeScreenshot(name: string): Promise<string> {
  return invoke("take_screenshot", { name });
}

export function listSnapshots(name: string): Promise<string> {
  return invoke("list_snapshots", { name });
}

export function createSnapshot(
  name: string,
  snapName: string
): Promise<void> {
  return invoke("create_snapshot", { name, snapName });
}

export function restoreSnapshot(
  name: string,
  snapName: string
): Promise<void> {
  return invoke("restore_snapshot", { name, snapName });
}
