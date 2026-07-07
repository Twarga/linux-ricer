//! Persistent settings — the API key (in the OS keyring) and
//! everything else (in a TOML file at `~/.config/linux-ricer/`).
//!
//! ```text
//! ~/.config/linux-ricer/
//!   settings.toml          ← provider, model, per-tool toggles (this file)
//! ```
//!
//! The API key is NOT in `settings.toml`. It lives in the OS keyring
//! (or `LINUX_RICER_API_KEY` env var). The settings loader resolves
//! the key by looking up the provider name from `settings.toml`.

pub mod config;
pub mod keyring;
pub mod presets;

pub use config::{ConfigError, Settings, AiSettings, UiSettings, ToolSettings};
pub use presets::{preset_for, ProviderPreset, PROVIDER_PRESETS};
pub use keyring::{
    delete_api_key, get_api_key, list_providers_with_keys, set_api_key, KeyringError,
    ENV_API_KEY, KNOWN_PROVIDERS, KEYRING_SERVICE,
};
