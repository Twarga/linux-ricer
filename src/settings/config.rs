//! Non-secret settings, persisted as TOML at
//! `~/.config/linux-ricer/settings.toml` (Linux/macOS) or
//! `%APPDATA%\linux-ricer\settings.toml` (Windows).
//!
//! The API key is **not** in this file. It lives in the OS keyring
//! (or the `LINUX_RICER_API_KEY` env var). The settings file
//! references the provider name; the loader resolves the key.
//!
//! # File shape
//!
//! ```toml
//! [ai]
//! provider = "openai"          # openai | anthropic | ollama | custom
//! model = "gpt-5.4-mini"
//! base_url = "https://api.openai.com/v1"  # only for "custom"
//!
//! [ui]
//! theme = "dark"               # dark | light
//! accent = "#22c55e"
//!
//! [tools]
//! # Per-tool enable/disable. Defaults to all enabled.
//! export_iso = true
//! take_screenshot = true
//! ```
//!
//! # Override
//!
//! Set `LINUX_RICER_HOME` to override the config dir (for tests,
//! portable installs, etc.).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;

pub const ENV_HOME: &str = "LINUX_RICER_HOME";
pub const CONFIG_DIR: &str = "linux-ricer";
pub const CONFIG_FILE: &str = "settings.toml";

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("io error reading/writing {path}: {source}", path = .path.display())]
    Io { path: PathBuf, source: std::io::Error },
    #[error("could not parse settings.toml: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("could not serialize settings.toml: {0}")]
    Serialize(#[from] toml::ser::Error),
}

/// Top-level configuration. Every section is optional — defaults
/// are applied at load time.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    #[serde(default)]
    pub ai: AiSettings,
    #[serde(default)]
    pub ui: UiSettings,
    #[serde(default)]
    pub tools: ToolSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AiSettings {
    /// `openai` | `anthropic` | `ollama` | `custom`
    #[serde(default = "default_provider")]
    pub provider: String,
    /// Model name as the user typed it (e.g. `gpt-5.4-mini`,
    /// `gpt-oss:20b`, `claude-sonnet-5`). Free-form because new
    /// models appear faster than our enum can be updated.
    #[serde(default = "default_model")]
    pub model: String,
    /// Only used when `provider = "custom"`. Otherwise the
    /// provider's default base URL is used.
    #[serde(default)]
    pub base_url: String,
    /// Hard cap on the model's output. None = provider default.
    #[serde(default)]
    pub max_tokens: Option<u32>,
    /// If true, the LLM may not invoke tools — useful for "just
    /// answer questions" mode without side effects.
    #[serde(default)]
    pub tools_disabled: bool,
}

fn default_provider() -> String { "openai".into() }
fn default_model() -> String { "gpt-5.4-mini".into() }

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            provider: default_provider(),
            model: default_model(),
            base_url: String::new(),
            max_tokens: None,
            tools_disabled: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UiSettings {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_accent")]
    pub accent: String,
}

fn default_theme() -> String { "dark".into() }
fn default_accent() -> String { "#22c55e".into() }

impl Default for UiSettings {
    fn default() -> Self {
        Self { theme: default_theme(), accent: default_accent() }
    }
}

/// Per-tool toggles. Each tool is enabled by default. Disabled
/// tools are NOT advertised to the LLM and cannot be called.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolSettings {
    #[serde(default = "yes")] pub create_project: bool,
    #[serde(default = "yes")] pub generate_ricespec: bool,
    #[serde(default = "yes")] pub write_dotfiles: bool,
    #[serde(default = "yes")] pub start_preview: bool,
    #[serde(default = "yes")] pub validate_rice: bool,
    #[serde(default = "yes")] pub take_screenshot: bool,
    #[serde(default = "yes")] pub export_dotfiles: bool,
    #[serde(default = "yes")] pub export_template: bool,
    #[serde(default = "yes")] pub export_iso: bool,
}

fn yes() -> bool { true }

impl Default for ToolSettings {
    fn default() -> Self {
        Self {
            create_project: true, generate_ricespec: true, write_dotfiles: true,
            start_preview: true, validate_rice: true, take_screenshot: true,
            export_dotfiles: true, export_template: true, export_iso: true,
        }
    }
}

impl Settings {
    /// Path to the settings file. `LINUX_RICER_HOME` overrides
    /// everything.
    pub fn config_path() -> PathBuf {
        if let Ok(p) = std::env::var(ENV_HOME) {
            return PathBuf::from(p).join(CONFIG_FILE);
        }
        // Linux/macOS: ~/.config/linux-ricer/settings.toml
        // Windows: %APPDATA%\linux-ricer\settings.toml
        #[cfg(target_os = "windows")]
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| dirs_base())
            .unwrap_or_else(|| PathBuf::from("."));
        #[cfg(not(target_os = "windows"))]
        let base = dirs_base().unwrap_or_else(|| PathBuf::from("."));
        base.join(CONFIG_DIR).join(CONFIG_FILE)
    }

    /// Load settings from disk, applying defaults for missing
    /// fields. If the file does not exist, returns defaults.
    pub fn load() -> Result<Self, ConfigError> {
        let path = Self::config_path();
        if !path.exists() {
            return Ok(Settings::default());
        }
        let raw = std::fs::read_to_string(&path).map_err(|e| ConfigError::Io {
            path: path.clone(), source: e,
        })?;
        Ok(toml::from_str(&raw)?)
    }

    /// Save settings to disk, creating parent dirs as needed. The
    /// API key is **not** in this struct, so the on-disk file is
    /// safe to commit to git (no, really, don't — there might be
    /// other secrets in there in the future).
    pub fn save(&self) -> Result<(), ConfigError> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| ConfigError::Io {
                path: parent.to_path_buf(), source: e,
            })?;
        }
        let body = toml::to_string_pretty(self)?;
        std::fs::write(&path, body).map_err(|e| ConfigError::Io {
            path: path.clone(), source: e,
        })?;
        Ok(())
    }

    /// Resolve the API key for the configured provider. Returns
    /// `(key, source)` where source is "env" or "keyring".
    pub fn resolve_api_key(&self) -> Result<(String, &'static str), KeyringLookupError> {
        // First try the env var (only valid for known provider)
        if let Ok(k) = std::env::var(super::keyring::ENV_API_KEY) {
            if !k.is_empty() {
                return Ok((k, "env"));
            }
        }
        // Then the keyring
        let k = super::keyring::get_api_key(&self.ai.provider)
            .map_err(KeyringLookupError)?;
        Ok((k, "keyring"))
    }
}

#[derive(Debug, Error)]
#[error("api key lookup failed: {0}")]
pub struct KeyringLookupError(pub super::keyring::KeyringError);

// `dirs` is not in our deps; we only need $HOME/.config. Implement
// it ourselves to avoid pulling a crate.
#[cfg(not(target_os = "windows"))]
fn dirs_base() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

#[cfg(target_os = "windows")]
fn dirs_base() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn with_tmp_home<F: FnOnce()>(f: F) {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempdir_in_tmp();
        let prev = std::env::var(ENV_HOME).ok();
        // SAFETY: tests serialised by TEST_LOCK
        unsafe { std::env::set_var(ENV_HOME, &dir); }
        f();
        unsafe {
            if let Some(p) = prev {
                std::env::set_var(ENV_HOME, p);
            } else {
                std::env::remove_var(ENV_HOME);
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    fn tempdir_in_tmp() -> PathBuf {
        let base = std::env::temp_dir().join(format!("linux-ricer-test-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let dir = base.join(format!("home-{}", rand_suffix()));
        std::fs::create_dir(&dir).unwrap();
        dir
    }

    fn rand_suffix() -> String {
        use std::time::{SystemTime, UNIX_EPOCH};
        let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        format!("{n:x}")
    }

    #[test]
    fn defaults_when_file_missing() {
        with_tmp_home(|| {
            let s = Settings::load().expect("load");
            assert_eq!(s.ai.provider, "openai");
            assert_eq!(s.ai.model, "gpt-5.4-mini");
            assert!(s.tools.export_iso);
        });
    }

    #[test]
    fn save_and_load_round_trip() {
        with_tmp_home(|| {
            let mut s = Settings::default();
            s.ai.provider = "ollama".into();
            s.ai.model = "gpt-oss:20b".into();
            s.ai.base_url = "http://localhost:11434/v1".into();
            s.ui.theme = "light".into();
            s.ui.accent = "#ff00ff".into();
            s.tools.export_iso = false;
            s.save().expect("save");

            let loaded = Settings::load().expect("load");
            assert_eq!(loaded, s);
        });
    }

    #[test]
    fn load_applies_partial_overrides() {
        with_tmp_home(|| {
            // Write a file with only the [ai] section; [ui] and
            // [tools] should pick up defaults.
            std::fs::create_dir_all(Settings::config_path().parent().unwrap()).unwrap();
            std::fs::write(
                Settings::config_path(),
                "[ai]\nprovider = \"ollama\"\nmodel = \"qwen2.5-coder:32b\"\n",
            ).unwrap();

            let s = Settings::load().expect("load");
            assert_eq!(s.ai.provider, "ollama");
            assert_eq!(s.ai.model, "qwen2.5-coder:32b");
            assert_eq!(s.ui.theme, "dark");
            assert!(s.tools.create_project);
        });
    }

    #[test]
    fn save_creates_parent_dir() {
        with_tmp_home(|| {
            // The home dir we set is empty. save() should create
            // linux-ricer/ inside it.
            Settings::default().save().expect("save");
            assert!(Settings::config_path().exists());
        });
    }

    #[test]
    fn invalid_toml_returns_error() {
        with_tmp_home(|| {
            std::fs::create_dir_all(Settings::config_path().parent().unwrap()).unwrap();
            std::fs::write(Settings::config_path(), "not = valid = toml = 123").unwrap();
            let err = Settings::load().expect_err("must fail");
            assert!(matches!(err, ConfigError::Parse(_)));
        });
    }

    #[test]
    fn config_path_respects_env_var() {
        with_tmp_home(|| {
            let p = Settings::config_path();
            assert!(p.starts_with(std::env::var(ENV_HOME).unwrap()));
            assert!(p.ends_with("settings.toml"));
        });
    }

    #[test]
    fn defaults_have_expected_values() {
        let s = Settings::default();
        assert_eq!(s.ai.provider, "openai");
        assert_eq!(s.ai.model, "gpt-5.4-mini");
        assert_eq!(s.ui.theme, "dark");
        assert_eq!(s.ui.accent, "#22c55e");
        assert!(s.tools.create_project);
        assert!(s.tools.export_iso);
        assert!(!s.ai.tools_disabled);
    }
}
