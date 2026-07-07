//! JSON Schemas for the nine tools the LLM can call.
//!
//! These are the *same* nine tools the MCP server (Phase 2.9) exposes.
//! One source of truth, used by both surfaces.

use super::provider::ToolDefinition;
use serde_json::{json, Value};

/// Names of the nine tools. Single source of truth.
pub const NINE_TOOL_NAMES: &[&str] = &[
    "create_project",
    "generate_ricespec",
    "write_dotfiles",
    "start_preview",
    "validate_rice",
    "take_screenshot",
    "export_dotfiles",
    "export_template",
    "export_iso",
];

/// Build the JSON Schemas for the nine tools.
///
/// The field names and shapes here are kept in lock-step with the
/// executor in `tool_exec.rs` — the AI must send exactly what the
/// executor reads, or every call fails. The linking key across the
/// whole flow is `project_name` (returned by `create_project` as
/// `name`, then passed to every later tool).
///
/// `strict` is `false`: OpenAI's strict mode forces every property to
/// be `required` and is not supported by several OpenAI-compatible
/// providers (DeepSeek, Kimi, some GLM tiers). Leaving it off keeps
/// the tools portable across every provider preset.
pub fn nine_tool_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "create_project".into(),
            description: "Initialize a fresh Yeast project on disk. Returns the \
                          project name (use it as `project_name` in every later tool) \
                          and the workspace path."
                .into(),
            parameters: json!({
                "type": "object",
                "required": ["name", "base_distro", "base_version"],
                "properties": {
                    "name": {"type": "string", "description": "Project name, kebab-case, 1-32 chars. This is the project_name for all later tools."},
                    "base_distro": {"type": "string", "enum": ["ubuntu", "debian"]},
                    "base_version": {"type": "string", "description": "Distro version, e.g. '24.04' or '12'"},
                    "desktop": {"type": "string", "enum": ["i3", "sway"], "description": "Window manager to install"}
                },
                "additionalProperties": false,
            }),
            strict: false,
        },
        ToolDefinition {
            name: "generate_ricespec".into(),
            description: "Turn the user's prompt into a structured RiceSpec. Pass the \
                          RiceSpec fields (name, base, desktop, theme, components, \
                          packages) as arguments. Returns the spec serialized as YAML. \
                          Writes no files."
                .into(),
            parameters: json!({
                "type": "object",
                "required": ["name"],
                "properties": {
                    "name": {"type": "string", "description": "Project name (same as create_project name)"},
                    "base": {"type": "object", "description": "{ distro, version }"},
                    "desktop": {"type": "object", "description": "{ session: i3|sway }"},
                    "theme": {"type": "object", "description": "{ style, accent, background, font }"},
                    "components": {"type": "object", "description": "{ terminal, launcher, compositor }"},
                    "packages": {"type": "object", "description": "{ apt: [..] }"}
                },
                "additionalProperties": true,
            }),
            strict: false,
        },
        ToolDefinition {
            name: "write_dotfiles".into(),
            description: "Write the generated config files (i3/Sway config, kitty/foot, \
                          rofi/wofi, picom) into the project's files/ directory. `files` \
                          is an object mapping each relative path to its file contents. \
                          Returns the list of files written."
                .into(),
            parameters: json!({
                "type": "object",
                "required": ["project_name", "files"],
                "properties": {
                    "project_name": {"type": "string"},
                    "files": {
                        "type": "object",
                        "description": "Map of relative path -> file contents, e.g. {\"i3/config\": \"...\", \"kitty/kitty.conf\": \"...\"}"
                    }
                },
                "additionalProperties": false,
            }),
            strict: false,
        },
        ToolDefinition {
            name: "start_preview".into(),
            description: "Boot the VM with the current rice via `yeast up`, wait for SSH, \
                          and return the VNC display info."
                .into(),
            parameters: json!({
                "type": "object",
                "required": ["project_name"],
                "properties": {
                    "project_name": {"type": "string"}
                },
                "additionalProperties": false,
            }),
            strict: false,
        },
        ToolDefinition {
            name: "validate_rice".into(),
            description: "Run inside-VM checks via `yeast exec`. Provide a list of shell \
                          commands that should succeed (e.g. 'which i3', 'test -f \
                          ~/.config/i3/config'). Returns pass/fail with stdout+stderr \
                          for each."
                .into(),
            parameters: json!({
                "type": "object",
                "required": ["project_name", "commands"],
                "properties": {
                    "project_name": {"type": "string"},
                    "instance": {"type": "string", "description": "VM instance name (defaults to project_name)"},
                    "commands": {
                        "type": "array",
                        "items": {"type": "string"},
                        "description": "Shell commands to run inside the VM; each should exit 0 if the rice is correct."
                    }
                },
                "additionalProperties": false,
            }),
            strict: false,
        },
        ToolDefinition {
            name: "take_screenshot".into(),
            description: "Capture the current desktop as a PNG via `yeast screenshot`. \
                          Returns the output path."
                .into(),
            parameters: json!({
                "type": "object",
                "required": ["project_name"],
                "properties": {
                    "project_name": {"type": "string"},
                    "instance": {"type": "string", "description": "VM instance name (defaults to project_name)"},
                    "output_path": {"type": "string", "description": "Where to save the PNG (optional)"}
                },
                "additionalProperties": false,
            }),
            strict: false,
        },
        ToolDefinition {
            name: "export_dotfiles".into(),
            description: "Package the project's provision files into a portable \
                          dotfiles bundle via `yeast export --type dotfiles`."
                .into(),
            parameters: json!({
                "type": "object",
                "required": ["project_name"],
                "properties": {
                    "project_name": {"type": "string"},
                    "name": {"type": "string", "description": "Bundle name, e.g. 'TwargaOS' (optional)"}
                },
                "additionalProperties": false,
            }),
            strict: false,
        },
        ToolDefinition {
            name: "export_template".into(),
            description: "Package the whole project as a reusable Yeast template via \
                          `yeast export --type template`."
                .into(),
            parameters: json!({
                "type": "object",
                "required": ["project_name"],
                "properties": {
                    "project_name": {"type": "string"},
                    "name": {"type": "string"}
                },
                "additionalProperties": false,
            }),
            strict: false,
        },
        ToolDefinition {
            name: "export_iso".into(),
            description: "Build a bootable live ISO with the rice applied via \
                          `yeast export --type iso`. Long-running (15-30 min)."
                .into(),
            parameters: json!({
                "type": "object",
                "required": ["project_name"],
                "properties": {
                    "project_name": {"type": "string"},
                    "name": {"type": "string"},
                    "build_in_vm": {"type": "boolean", "default": false, "description": "If true, build the ISO inside a Yeast VM (no host deps needed). Slower."}
                },
                "additionalProperties": false,
            }),
            strict: false,
        },
    ]
}

/// Return a JSON object listing all tool names and short descriptions.
/// Useful for debugging and for the `tools/list` MCP response shape.
pub fn nine_tool_summary() -> Value {
    let tools: Vec<Value> = nine_tool_definitions()
        .iter()
        .map(|t| json!({"name": t.name, "description": t.description}))
        .collect();
    json!({"tools": tools, "count": tools.len()})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nine_tool_names_match_definitions() {
        let defs = nine_tool_definitions();
        assert_eq!(defs.len(), NINE_TOOL_NAMES.len());
        for (i, name) in NINE_TOOL_NAMES.iter().enumerate() {
            assert_eq!(defs[i].name, *name, "tool {i} name mismatch");
        }
    }

    #[test]
    fn all_schemas_have_type_object() {
        for def in nine_tool_definitions() {
            let obj = def.parameters.as_object().expect("parameters is an object");
            assert_eq!(obj.get("type").and_then(|v| v.as_str()), Some("object"));
        }
    }

    #[test]
    fn all_schemas_require_minimum_fields() {
        // Every tool must have at least one required field.
        for def in nine_tool_definitions() {
            let obj = def.parameters.as_object().unwrap();
            let required = obj.get("required").and_then(|v| v.as_array()).expect("required array");
            assert!(!required.is_empty(), "{} has no required fields", def.name);
        }
    }

    #[test]
    fn summary_includes_all_tools() {
        let summary = nine_tool_summary();
        let tools = summary["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 9);
        assert_eq!(summary["count"], 9);
    }
}
