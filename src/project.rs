//! Project scaffolding — the single source of truth for turning a
//! desktop rice request into a **valid** yeast project on disk.
//!
//! Both the AI tool (`llm::tool_exec::exec_create_project`) and the GUI
//! (`create_project` IPC command) go through here, so the two can never
//! drift into producing different — or invalid — `yeast.yaml` files.
//!
//! The generated YAML mirrors yeast's real schema (see
//! `yeast/internal/config/model.go`): a top-level `version` plus an
//! `instances` array. The earlier hand-rolled shape
//! (`name/base/desktop/...`) did not parse and would fail every build.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

/// VM + desktop settings for a new project. Defaults match the working
/// `debian-i3-preview` template.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewProject {
    pub name: String,
    /// A yeast image id, e.g. `debian-12`, `ubuntu-24.04`.
    pub image: String,
    /// Desktop session: `i3` or `sway`.
    pub desktop: String,
    pub memory_mb: u32,
    pub cpus: u32,
    /// Disk size string yeast understands, e.g. `20G`.
    pub disk_size: String,
    pub vnc_port: u16,
}

impl NewProject {
    /// A sensible starting point: Debian 12, i3, 4 GB, 2 CPU, 20 GB.
    pub fn with_defaults(name: impl Into<String>, image: impl Into<String>, desktop: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            image: image.into(),
            desktop: desktop.into(),
            memory_mb: 4096,
            cpus: 2,
            disk_size: "20G".to_string(),
            vnc_port: 5901,
        }
    }
}

/// A discovered project on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectSummary {
    pub name: String,
    pub image: String,
    pub desktop: String,
    pub path: String,
}

/// The base packages that make a session actually boot to a desktop over
/// VNC. `feh`/`kitty` give a wallpaper + terminal so the preview isn't a
/// black screen; `lightdm` autostarts the session.
pub fn desktop_packages(desktop: &str) -> Vec<&'static str> {
    match desktop {
        "sway" => vec!["sway", "swaybg", "foot", "wmenu", "seatd"],
        // default to i3
        _ => vec!["i3", "lightdm", "kitty", "dmenu", "feh"],
    }
}

/// Render a **valid** `yeast.yaml` for this project. Mirrors
/// `yeast/internal/templates/builtin/debian-i3-preview/yeast.yaml`.
pub fn render_yaml(p: &NewProject) -> String {
    let pkgs = desktop_packages(&p.desktop)
        .iter()
        .map(|pkg| format!("          - {pkg}"))
        .collect::<Vec<_>>()
        .join("\n");

    format!(
        "version: 1
instances:
  - name: desktop
    image: {image}
    memory: {memory}
    cpus: {cpus}
    disk_size: {disk}
    user: yeast
    sudo: nopasswd
    display:
      enabled: true
      type: vnc
      host: 127.0.0.1
      port: {port}
    provision:
      packages:
{pkgs}
      files:
        - source: files
          destination: /home/yeast/.config
",
        image = p.image,
        memory = p.memory_mb,
        cpus = p.cpus,
        disk = p.disk_size,
        port = p.vnc_port,
        pkgs = pkgs,
    )
}

/// Create the project directory, write `yeast.yaml`, and make an empty
/// `files/` dir for dotfiles. Returns the project directory.
///
/// NOTE: this writes config only. For a project that `yeast up` can boot,
/// use [`scaffold`], which also creates the `.yeast/project.json`
/// metadata via `yeast init`.
pub fn create(p: &NewProject, workspace: &Path) -> io::Result<PathBuf> {
    let project_dir = workspace.join(&p.name);
    fs::create_dir_all(project_dir.join("files"))?;
    fs::write(project_dir.join("yeast.yaml"), render_yaml(p))?;
    Ok(project_dir)
}

/// Errors from scaffolding a bootable project.
#[derive(Debug, thiserror::Error)]
pub enum ScaffoldError {
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("`yeast init` failed: {0}")]
    Init(String),
}

/// Create a fully bootable project: run `yeast init` to lay down the
/// `.yeast/project.json` metadata that `yeast up` requires, then overwrite
/// the default `yeast.yaml` with our spec and ensure a `files/` dir exists.
///
/// `yeast init` refuses to run if `yeast.yaml` already exists, so we let it
/// create the metadata + a throwaway default config first, then replace the
/// config. Returns the project directory.
pub fn scaffold(p: &NewProject, workspace: &Path, yeast_bin: &Path) -> Result<PathBuf, ScaffoldError> {
    let project_dir = workspace.join(&p.name);
    fs::create_dir_all(&project_dir)?;

    // 1. yeast init — creates .yeast/project.json (+ a default yeast.yaml).
    let output = Command::new(yeast_bin)
        .args(["init", "--json"])
        .current_dir(&project_dir)
        .output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(ScaffoldError::Init(format!("{stderr}{stdout}")));
    }

    // 2. Overwrite the default config with our real spec.
    fs::write(project_dir.join("yeast.yaml"), render_yaml(p))?;

    // 3. Dotfiles land here.
    fs::create_dir_all(project_dir.join("files"))?;

    Ok(project_dir)
}

/// Scan the workspace for directories containing a `yeast.yaml` and
/// summarize each. Best-effort: unreadable/malformed entries are skipped.
pub fn list(workspace: &Path) -> Vec<ProjectSummary> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(workspace) else {
        return out;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let yaml_path = dir.join("yeast.yaml");
        if !yaml_path.is_file() {
            continue;
        }
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (image, desktop) = match fs::read_to_string(&yaml_path) {
            Ok(text) => (parse_image(&text), parse_desktop(&text)),
            Err(_) => (String::new(), String::new()),
        };
        out.push(ProjectSummary {
            name,
            image,
            desktop,
            path: dir.to_string_lossy().into_owned(),
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Pull the first `image:` value out of a yeast.yaml without a full YAML
/// parse (cheap, good enough for the project list).
fn parse_image(yaml: &str) -> String {
    yaml.lines()
        .find_map(|l| l.trim().strip_prefix("image:"))
        .map(|v| v.trim().trim_matches('"').to_string())
        .unwrap_or_default()
}

/// Infer the desktop session from the provisioned packages.
fn parse_desktop(yaml: &str) -> String {
    if yaml.contains("sway") {
        "sway".to_string()
    } else if yaml.contains("i3") {
        "i3".to_string()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The critical guard against schema drift: the rendered YAML must
    /// parse into yeast's real shape (a top-level `instances` array),
    /// not the old broken `name/base/desktop` form.
    #[test]
    fn rendered_yaml_matches_yeast_schema() {
        let p = NewProject::with_defaults("TestOS", "debian-12", "i3");
        let yaml = render_yaml(&p);
        let doc: serde_yaml::Value = serde_yaml::from_str(&yaml).expect("valid YAML");

        assert_eq!(doc["version"], serde_yaml::Value::from(1));
        let instances = doc["instances"].as_sequence().expect("instances array");
        assert_eq!(instances.len(), 1);
        let inst = &instances[0];
        assert_eq!(inst["image"], serde_yaml::Value::from("debian-12"));
        assert_eq!(inst["memory"], serde_yaml::Value::from(4096));
        assert_eq!(inst["cpus"], serde_yaml::Value::from(2));
        assert_eq!(inst["display"]["port"], serde_yaml::Value::from(5901));
        // Provisioned packages include the window manager.
        let pkgs = inst["provision"]["packages"].as_sequence().unwrap();
        assert!(pkgs.iter().any(|v| v.as_str() == Some("i3")));
    }

    #[test]
    fn sway_gets_sway_packages() {
        let pkgs = desktop_packages("sway");
        assert!(pkgs.contains(&"sway"));
        assert!(!pkgs.contains(&"i3"));
    }

    #[test]
    fn create_and_list_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let p = NewProject::with_defaults("MyRice", "ubuntu-24.04", "i3");
        let dir = create(&p, tmp.path()).unwrap();
        assert!(dir.join("yeast.yaml").is_file());
        assert!(dir.join("files").is_dir());

        let found = list(tmp.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "MyRice");
        assert_eq!(found[0].image, "ubuntu-24.04");
        assert_eq!(found[0].desktop, "i3");
    }
}
