//! MCP (Model Context Protocol) server over stdio.
//!
//! Exposes the same nine tools the agent loop uses so linux-ricer's
//! ricing capabilities work inside any MCP client — Claude Desktop,
//! Cursor, VS Code, etc.
//!
//! Transport: newline-delimited JSON-RPC 2.0 on stdin/stdout (the MCP
//! stdio transport). One JSON message per line, no embedded newlines.
//!
//! Methods implemented:
//!   initialize                  → handshake, advertise tools capability
//!   notifications/initialized   → (notification, ignored)
//!   ping                        → {}
//!   tools/list                  → the nine tool schemas
//!   tools/call                  → execute a tool, return its JSON result
//!
//! Wire it into an MCP client (Claude Desktop `mcpServers` config):
//! ```json
//! { "mcpServers": { "linux-ricer": {
//!     "command": "linux-ricer", "args": ["mcp", "serve"] } } }
//! ```

use crate::llm::schema::nine_tool_definitions;
use crate::llm::tool_exec::{execute_tool, ToolExecConfig};
use crate::llm::provider::ToolCall;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// The MCP protocol version we speak.
const PROTOCOL_VERSION: &str = "2024-11-05";

/// JSON-RPC error codes (subset).
const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const INTERNAL_ERROR: i64 = -32603;

/// An MCP server bound to a tool-execution config (yeast bin + workspace).
pub struct McpServer {
    tool_config: ToolExecConfig,
}

impl McpServer {
    pub fn new(tool_config: ToolExecConfig) -> Self {
        Self { tool_config }
    }

    /// Run the stdio event loop until stdin closes (EOF). Each line is a
    /// JSON-RPC message; requests get a response written to stdout,
    /// notifications get nothing.
    pub async fn run_stdio(&self) -> std::io::Result<()> {
        let stdin = tokio::io::stdin();
        let mut lines = BufReader::new(stdin).lines();
        let mut stdout = tokio::io::stdout();

        while let Some(line) = lines.next_line().await? {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(response) = self.handle_line(trimmed).await {
                let mut bytes = serde_json::to_vec(&response).unwrap_or_default();
                bytes.push(b'\n');
                stdout.write_all(&bytes).await?;
                stdout.flush().await?;
            }
        }
        Ok(())
    }

    /// Parse one line and dispatch it. Returns `Some(response)` for
    /// requests (those with an `id`) and `None` for notifications or
    /// unparseable input that carries no id to reply to.
    pub async fn handle_line(&self, line: &str) -> Option<Value> {
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                return Some(error_response(
                    Value::Null,
                    PARSE_ERROR,
                    &format!("parse error: {e}"),
                ));
            }
        };

        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(|m| m.as_str());

        let method = match method {
            Some(m) => m,
            None => {
                // No method — only reply if there's an id to reply to.
                return id.map(|id| error_response(id, INVALID_REQUEST, "missing method"));
            }
        };

        // Notifications (no id) get dispatched but produce no response.
        let is_notification = id.is_none();

        match method {
            "initialize" => id.map(|id| self.handle_initialize(id)),
            "ping" => id.map(|id| success(id, json!({}))),
            "tools/list" => id.map(|id| self.handle_tools_list(id)),
            "tools/call" => {
                let id = id?; // a call without an id is malformed; ignore
                Some(self.handle_tools_call(id, msg.get("params")).await)
            }
            m if m.starts_with("notifications/") => {
                // initialized, cancelled, etc. — acknowledge silently.
                None
            }
            _ => {
                if is_notification {
                    None
                } else {
                    id.map(|id| {
                        error_response(id, METHOD_NOT_FOUND, &format!("unknown method: {method}"))
                    })
                }
            }
        }
    }

    fn handle_initialize(&self, id: Value) -> Value {
        success(
            id,
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "linux-ricer",
                    "version": env!("CARGO_PKG_VERSION"),
                },
            }),
        )
    }

    fn handle_tools_list(&self, id: Value) -> Value {
        let tools: Vec<Value> = nine_tool_definitions()
            .into_iter()
            .map(|t| {
                json!({
                    "name": t.name,
                    "description": t.description,
                    "inputSchema": t.parameters,
                })
            })
            .collect();
        success(id, json!({ "tools": tools }))
    }

    async fn handle_tools_call(&self, id: Value, params: Option<&Value>) -> Value {
        let params = match params {
            Some(p) => p,
            None => return error_response(id, INVALID_PARAMS, "missing params"),
        };
        let name = match params.get("name").and_then(|n| n.as_str()) {
            Some(n) => n.to_string(),
            None => return error_response(id, INVALID_PARAMS, "missing tool name"),
        };
        let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

        let call = ToolCall {
            id: format!("mcp-{name}"),
            name: name.clone(),
            arguments,
        };

        match execute_tool(&call, &self.tool_config).await {
            Ok(result) => {
                // MCP tool result: content blocks + isError flag. We
                // surface the tool's JSON as pretty text so any client
                // can render it.
                let text = serde_json::to_string_pretty(&result).unwrap_or_else(|_| result.to_string());
                success(
                    id,
                    json!({
                        "content": [{ "type": "text", "text": text }],
                        "isError": false,
                    }),
                )
            }
            Err(e) => {
                // Tool errors are reported as a successful JSON-RPC
                // response with isError=true (per MCP), not a protocol
                // error — the model should see and reason about them.
                success(
                    id,
                    json!({
                        "content": [{ "type": "text", "text": format!("tool error: {e}") }],
                        "isError": true,
                    }),
                )
            }
        }
    }
}

/// Build a JSON-RPC success response.
fn success(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

/// Build a JSON-RPC error response.
fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    })
}

// Keep INTERNAL_ERROR referenced for future use (unexpected panics etc.).
const _: i64 = INTERNAL_ERROR;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn server() -> McpServer {
        McpServer::new(ToolExecConfig::new(
            PathBuf::from("/usr/bin/false"),
            std::env::temp_dir().join("mcp-test-workspace"),
        ))
    }

    #[tokio::test]
    async fn initialize_advertises_tools() {
        let s = server();
        let req = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
        let resp = s.handle_line(req).await.expect("response");
        assert_eq!(resp["id"], 1);
        assert_eq!(resp["result"]["protocolVersion"], PROTOCOL_VERSION);
        assert!(resp["result"]["capabilities"]["tools"].is_object());
        assert_eq!(resp["result"]["serverInfo"]["name"], "linux-ricer");
    }

    #[tokio::test]
    async fn tools_list_returns_nine() {
        let s = server();
        let req = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
        let resp = s.handle_line(req).await.expect("response");
        let tools = resp["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 9);
        // Each tool has the MCP-shaped fields.
        for t in tools {
            assert!(t["name"].is_string());
            assert!(t["description"].is_string());
            assert!(t["inputSchema"].is_object());
        }
        assert_eq!(tools[0]["name"], "create_project");
    }

    #[tokio::test]
    async fn notification_produces_no_response() {
        let s = server();
        let note = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        assert!(s.handle_line(note).await.is_none());
    }

    #[tokio::test]
    async fn unknown_method_errors() {
        let s = server();
        let req = r#"{"jsonrpc":"2.0","id":3,"method":"does/not/exist"}"#;
        let resp = s.handle_line(req).await.expect("response");
        assert_eq!(resp["error"]["code"], METHOD_NOT_FOUND);
    }

    #[tokio::test]
    async fn parse_error_on_garbage() {
        let s = server();
        let resp = s.handle_line("not json {").await.expect("response");
        assert_eq!(resp["error"]["code"], PARSE_ERROR);
    }

    #[tokio::test]
    async fn tools_call_create_project_writes_yaml() {
        // create_project now scaffolds via `yeast init`, so this needs a
        // real yeast binary. Resolve it or skip (don't fail) without one.
        let Some(yeast) = resolve_test_yeast() else {
            eprintln!("skipping: no yeast binary (set YEAST_BIN)");
            return;
        };
        let tmp = std::env::temp_dir().join(format!("mcp-cp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let s = McpServer::new(ToolExecConfig::new(yeast, tmp.clone()));
        let req =
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"create_project","arguments":{"name":"mcp-rice","base_distro":"debian","base_version":"12","desktop":"i3"}}}"#.to_string();
        let resp = s.handle_line(&req).await.expect("response");
        assert_eq!(resp["id"], 4);
        assert_eq!(resp["result"]["isError"], false);
        // Config + bootable metadata should exist on disk.
        assert!(tmp.join("mcp-rice").join("yeast.yaml").exists());
        assert!(tmp.join("mcp-rice").join(".yeast/project.json").exists());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// Locate a usable yeast binary: $YEAST_BIN or the sibling repo build.
    fn resolve_test_yeast() -> Option<PathBuf> {
        if let Ok(p) = std::env::var("YEAST_BIN") {
            let pb = PathBuf::from(p);
            if pb.exists() {
                return Some(pb);
            }
        }
        let candidate = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../yeast/yeast");
        candidate.exists().then_some(candidate)
    }

    #[tokio::test]
    async fn tools_call_unknown_tool_reports_iserror() {
        let s = server();
        let req = r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"nope","arguments":{}}}"#;
        let resp = s.handle_line(req).await.expect("response");
        // Protocol-level success, tool-level error.
        assert_eq!(resp["result"]["isError"], true);
    }

    #[tokio::test]
    async fn tools_call_missing_name_is_invalid_params() {
        let s = server();
        let req = r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{}}"#;
        let resp = s.handle_line(req).await.expect("response");
        assert_eq!(resp["error"]["code"], INVALID_PARAMS);
    }
}
