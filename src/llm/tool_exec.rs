//! Tool execution layer.
//!
//! Maps the nine LLM tool calls to real operations: Yeast CLI commands
//! for VM operations, local file I/O for dotfile/spec generation.
//! Each tool returns a JSON result the LLM can reason about.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::provider::ToolCall;

/// Errors from tool execution.
#[derive(Debug, thiserror::Error)]
pub enum ToolExecError {
    #[error("unknown tool: {0}")]
    UnknownTool(String),

    #[error("missing required field: {0}")]
    MissingField(String),

    #[error("invalid arguments: {0}")]
    InvalidArgs(String),

    #[error("yeast CLI error (exit {exit}): {stderr}")]
    YeastCli { exit: i32, stderr: String },

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

/// Configuration for tool execution.
pub struct ToolExecConfig {
    /// Absolute path to the yeast binary.
    pub yeast_bin: PathBuf,
    /// Absolute path to the workspace root (where projects live).
    pub workspace: PathBuf,
}

impl ToolExecConfig {
    pub fn new(yeast_bin: PathBuf, workspace: PathBuf) -> Self {
        Self { yeast_bin, workspace }
    }
}

/// Execute a single tool call and return the JSON result.
pub async fn execute_tool(
    call: &ToolCall,
    config: &ToolExecConfig,
) -> Result<Value, ToolExecError> {
    match call.name.as_str() {
        "create_project" => exec_create_project(call, config).await,
        "generate_ricespec" => exec_generate_ricespec(call).await,
        "write_dotfiles" => exec_write_dotfiles(call, config).await,
        "start_preview" => exec_start_preview(call, config).await,
        "validate_rice" => exec_validate_rice(call, config).await,
        "take_screenshot" => exec_take_screenshot(call, config).await,
        "export_dotfiles" => exec_export_dotfiles(call, config).await,
        "export_template" => exec_export_template(call, config).await,
        "export_iso" => exec_export_iso(call, config).await,
        other => Err(ToolExecError::UnknownTool(other.into())),
    }
}

// ── Individual tool implementations ────────────────────────────

async fn exec_create_project(
    call: &ToolCall,
    config: &ToolExecConfig,
) -> Result<Value, ToolExecError> {
    let name = require_string(&call.arguments, "name")?;
    let base_distro = require_string(&call.arguments, "base_distro")?;
    let base_version = require_string(&call.arguments, "base_version")?;
    let desktop = call.arguments.get("desktop")
        .and_then(|v| v.as_str())
        .unwrap_or("i3");

    let project_dir = config.workspace.join(name);
    std::fs::create_dir_all(&project_dir)?;

    // Build a minimal yeast.yaml
    let yaml = format!(
        r#"name: "{name}"
base:
  distro: "{base_distro}"
  version: "{base_version}"
desktop:
  session: "{desktop}"
display:
  enabled: true
  type: "vnc"
provision:
  - name: "install-desktop"
    apt:
      packages:
        - "{desktop}"
        - "lightdm"
        - "kitty"
        - "dmenu"
        - "feh"
    commands:
      - "systemctl enable lightdm"
"#
    );
    std::fs::write(project_dir.join("yeast.yaml"), yaml)?;

    Ok(json!({
        "status": "created",
        "project_dir": project_dir.to_string_lossy(),
        "name": name,
        "base": format!("{base_distro}/{base_version}"),
        "desktop": desktop,
    }))
}

async fn exec_generate_ricespec(call: &ToolCall) -> Result<Value, ToolExecError> {
    // The LLM provides the full RiceSpec as structured data.
    // We just validate and return it as YAML.
    let spec = &call.arguments;
    let yaml = serde_yaml::to_string(spec)
        .map_err(|e| ToolExecError::InvalidArgs(format!("YAML serialization: {e}")))?;
    Ok(json!({
        "status": "generated",
        "ricespec_yaml": yaml,
    }))
}

async fn exec_write_dotfiles(
    call: &ToolCall,
    config: &ToolExecConfig,
) -> Result<Value, ToolExecError> {
    let project_name = require_string(&call.arguments, "project_name")?;
    let files = call.arguments.get("files")
        .ok_or_else(|| ToolExecError::MissingField("files".into()))?;

    let files_obj = files.as_object()
        .ok_or_else(|| ToolExecError::InvalidArgs("files must be an object".into()))?;

    let project_dir = config.workspace.join(project_name);
    let dotfiles_dir = project_dir.join("files");
    std::fs::create_dir_all(&dotfiles_dir)?;

    let mut written = Vec::new();
    for (rel_path, content) in files_obj {
        let content_str = content.as_str()
            .ok_or_else(|| ToolExecError::InvalidArgs(format!("{rel_path}: content must be a string")))?;
        let full_path = dotfiles_dir.join(rel_path);
        if let Some(parent) = full_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&full_path, content_str)?;
        written.push(rel_path.clone());
    }

    Ok(json!({
        "status": "written",
        "project_dir": project_dir.to_string_lossy(),
        "files_written": written,
        "count": written.len(),
    }))
}

async fn exec_start_preview(
    call: &ToolCall,
    config: &ToolExecConfig,
) -> Result<Value, ToolExecError> {
    let project_name = require_string(&call.arguments, "project_name")?;
    let project_dir = config.workspace.join(project_name);

    let output = run_yeast(&config.yeast_bin, &project_dir, &["up", "--json"])?;

    if !output.success {
        return Ok(json!({
            "status": "error",
            "error": output.stderr,
            "exit_code": output.exit_code,
        }));
    }

    // Try to parse JSON output for structured info
    let stdout: Value = serde_json::from_str(&output.stdout)
        .unwrap_or_else(|_| json!({"raw": output.stdout}));

    Ok(json!({
        "status": "started",
        "project": project_name,
        "output": stdout,
    }))
}

async fn exec_validate_rice(
    call: &ToolCall,
    config: &ToolExecConfig,
) -> Result<Value, ToolExecError> {
    let project_name = require_string(&call.arguments, "project_name")?;
    let instance = call.arguments.get("instance")
        .and_then(|v| v.as_str())
        .unwrap_or(project_name);
    let commands = call.arguments.get("commands")
        .ok_or_else(|| ToolExecError::MissingField("commands".into()))?;

    let cmds = commands.as_array()
        .ok_or_else(|| ToolExecError::InvalidArgs("commands must be an array".into()))?;

    let project_dir = config.workspace.join(project_name);
    let mut results = Vec::new();

    for cmd_val in cmds {
        let cmd_str = cmd_val.as_str()
            .ok_or_else(|| ToolExecError::InvalidArgs("command must be a string".into()))?;

        let output = run_yeast(
            &config.yeast_bin,
            &project_dir,
            &["exec", instance, "--", "sh", "-c", cmd_str],
        )?;

        results.push(json!({
            "command": cmd_str,
            "exit_code": output.exit_code,
            "passed": output.success,
            "stdout": output.stdout,
            "stderr": output.stderr,
        }));
    }

    let all_passed = results.iter().all(|r| r["passed"] == json!(true));

    Ok(json!({
        "status": if all_passed { "passed" } else { "failed" },
        "results": results,
        "total": results.len(),
        "passed_count": results.iter().filter(|r| r["passed"] == json!(true)).count(),
    }))
}

async fn exec_take_screenshot(
    call: &ToolCall,
    config: &ToolExecConfig,
) -> Result<Value, ToolExecError> {
    let project_name = require_string(&call.arguments, "project_name")?;
    let instance = call.arguments.get("instance")
        .and_then(|v| v.as_str())
        .unwrap_or(project_name);
    let output_path = call.arguments.get("output_path")
        .and_then(|v| v.as_str());

    let project_dir = config.workspace.join(project_name);
    let mut args = vec!["screenshot", instance];
    let path_str;
    if let Some(p) = output_path {
        path_str = p.to_string();
        args.push("--output");
        args.push(&path_str);
    }

    let output = run_yeast(&config.yeast_bin, &project_dir, &args)?;

    Ok(json!({
        "status": if output.success { "captured" } else { "error" },
        "output": output.stdout,
        "error": if output.success { Value::Null } else { json!(output.stderr) },
    }))
}

async fn exec_export_dotfiles(
    call: &ToolCall,
    config: &ToolExecConfig,
) -> Result<Value, ToolExecError> {
    let project_name = require_string(&call.arguments, "project_name")?;
    let project_dir = config.workspace.join(project_name);

    let output = run_yeast(
        &config.yeast_bin,
        &project_dir,
        &["export", "--type", "dotfiles"],
    )?;

    Ok(json!({
        "status": if output.success { "exported" } else { "error" },
        "output": output.stdout,
        "error": if output.success { Value::Null } else { json!(output.stderr) },
    }))
}

async fn exec_export_template(
    call: &ToolCall,
    config: &ToolExecConfig,
) -> Result<Value, ToolExecError> {
    let project_name = require_string(&call.arguments, "project_name")?;
    let project_dir = config.workspace.join(project_name);

    let output = run_yeast(
        &config.yeast_bin,
        &project_dir,
        &["export", "--type", "template"],
    )?;

    Ok(json!({
        "status": if output.success { "exported" } else { "error" },
        "output": output.stdout,
        "error": if output.success { Value::Null } else { json!(output.stderr) },
    }))
}

async fn exec_export_iso(
    call: &ToolCall,
    config: &ToolExecConfig,
) -> Result<Value, ToolExecError> {
    let project_name = require_string(&call.arguments, "project_name")?;
    let project_dir = config.workspace.join(project_name);

    let output = run_yeast(
        &config.yeast_bin,
        &project_dir,
        &["export", "--type", "iso"],
    )?;

    Ok(json!({
        "status": if output.success { "exported" } else { "error" },
        "output": output.stdout,
        "error": if output.success { Value::Null } else { json!(output.stderr) },
    }))
}

// ── Helpers ────────────────────────────────────────────────────

fn require_string<'a>(args: &'a Value, key: &str) -> Result<&'a str, ToolExecError> {
    args.get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| ToolExecError::MissingField(key.into()))
}

struct CliOutput {
    success: bool,
    exit_code: i32,
    stdout: String,
    stderr: String,
}

fn run_yeast(yeast_bin: &Path, cwd: &Path, args: &[&str]) -> Result<CliOutput, ToolExecError> {
    let output = Command::new(yeast_bin)
        .args(args)
        .current_dir(cwd)
        .output()?;

    Ok(CliOutput {
        success: output.status.success(),
        exit_code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn test_config() -> ToolExecConfig {
        ToolExecConfig::new(
            PathBuf::from("/usr/bin/yeast"),
            PathBuf::from("/tmp/test-workspace"),
        )
    }

    #[tokio::test]
    async fn unknown_tool_returns_error() {
        let config = test_config();
        let call = ToolCall {
            id: "c1".into(),
            name: "nonexistent_tool".into(),
            arguments: json!({}),
        };
        let result = execute_tool(&call, &config).await;
        assert!(matches!(result, Err(ToolExecError::UnknownTool(_))));
    }

    #[tokio::test]
    async fn create_project_missing_name() {
        let config = test_config();
        let call = ToolCall {
            id: "c1".into(),
            name: "create_project".into(),
            arguments: json!({"base_distro": "debian", "base_version": "12"}),
        };
        let result = execute_tool(&call, &config).await;
        assert!(matches!(result, Err(ToolExecError::MissingField(f)) if f == "name"));
    }

    #[tokio::test]
    async fn create_project_writes_yaml() {
        let tmp = tempfile::tempdir().unwrap();
        let config = ToolExecConfig::new(
            PathBuf::from("/usr/bin/yeast"),
            tmp.path().to_path_buf(),
        );
        let call = ToolCall {
            id: "c1".into(),
            name: "create_project".into(),
            arguments: json!({
                "name": "test-rice",
                "base_distro": "debian",
                "base_version": "12",
                "desktop": "i3"
            }),
        };
        let result = execute_tool(&call, &config).await.unwrap();
        assert_eq!(result["status"], "created");
        assert_eq!(result["name"], "test-rice");

        // Verify yeast.yaml was written
        let yaml_path = tmp.path().join("test-rice").join("yeast.yaml");
        assert!(yaml_path.exists());
        let yaml = std::fs::read_to_string(&yaml_path).unwrap();
        assert!(yaml.contains("test-rice"));
        assert!(yaml.contains("debian"));
    }

    #[tokio::test]
    async fn write_dotfiles_creates_files() {
        let tmp = tempfile::tempdir().unwrap();
        let config = ToolExecConfig::new(
            PathBuf::from("/usr/bin/yeast"),
            tmp.path().to_path_buf(),
        );
        let call = ToolCall {
            id: "c1".into(),
            name: "write_dotfiles".into(),
            arguments: json!({
                "project_name": "test-rice",
                "files": {
                    "i3/config": "exec i3",
                    "kitty/kitty.conf": "font_size 12"
                }
            }),
        };
        let result = execute_tool(&call, &config).await.unwrap();
        assert_eq!(result["status"], "written");
        assert_eq!(result["count"], 2);

        // Verify files were written
        let i3_config = tmp.path().join("test-rice/files/i3/config");
        assert!(i3_config.exists());
        assert_eq!(std::fs::read_to_string(&i3_config).unwrap(), "exec i3");
    }
}
