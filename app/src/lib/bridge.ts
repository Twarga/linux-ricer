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

export function runAgent(prompt: string): Promise<string> {
  return invoke("run_agent", { prompt });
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
