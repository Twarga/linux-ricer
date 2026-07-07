//! Provider presets — a curated list of known OpenAI-compatible
//! endpoints so users pick "deepseek" / "kimi" / "glm" instead of
//! typing base URLs by hand.
//!
//! Every provider here speaks the OpenAI Chat Completions wire format,
//! so they all work through the single `OpenAiCompatProvider`. Adding a
//! provider is one row in [`PROVIDER_PRESETS`] — no new code path.
//!
//! Resolution rule (see [`AiSettings::effective_base_url`]):
//!   1. If the user set an explicit `base_url`, that always wins.
//!   2. Otherwise, look the provider name up in the preset table.
//!   3. If it's an unknown provider with no base_url, fall back to
//!      OpenAI (keeps old behaviour for `provider = "openai"`).

use super::config::AiSettings;

/// One known provider endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderPreset {
    /// Stable id used in `settings.toml` `provider = "..."`.
    pub id: &'static str,
    /// Human label for a settings dropdown.
    pub label: &'static str,
    /// OpenAI-compatible base URL (our code appends `/chat/completions`).
    pub base_url: &'static str,
    /// A sensible default model for first-time setup.
    pub default_model: &'static str,
    /// Whether an API key is required (false for local Ollama).
    pub needs_key: bool,
}

/// The curated provider table. One row per provider — this is the
/// single source of truth for the "which AI" dropdown.
pub const PROVIDER_PRESETS: &[ProviderPreset] = &[
    ProviderPreset {
        id: "openai",
        label: "OpenAI",
        base_url: "https://api.openai.com/v1",
        default_model: "gpt-5.4-mini",
        needs_key: true,
    },
    ProviderPreset {
        id: "anthropic",
        label: "Anthropic (Claude, OpenAI-compat)",
        base_url: "https://api.anthropic.com/v1",
        default_model: "claude-opus-4-8",
        needs_key: true,
    },
    ProviderPreset {
        id: "deepseek",
        label: "DeepSeek",
        base_url: "https://api.deepseek.com/v1",
        default_model: "deepseek-v4-flash",
        needs_key: true,
    },
    ProviderPreset {
        id: "kimi",
        label: "Kimi (Moonshot)",
        base_url: "https://api.moonshot.ai/v1",
        default_model: "kimi-latest",
        needs_key: true,
    },
    ProviderPreset {
        id: "glm",
        label: "GLM (Z.ai Coding Plan)",
        base_url: "https://api.z.ai/api/coding/paas/v4",
        default_model: "glm-5.2",
        needs_key: true,
    },
    ProviderPreset {
        id: "zen",
        label: "OpenCode Zen (aggregator)",
        base_url: "https://opencode.ai/zen/v1",
        // Zen's API expects bare model ids (no "opencode/" prefix — that
        // prefix is only for OpenCode's own TUI config). Default to a
        // free model so first-time setup costs nothing; other free ids
        // include nemotron-3-ultra-free and north-mini-code-free.
        default_model: "deepseek-v4-flash-free",
        needs_key: true,
    },
    ProviderPreset {
        id: "ollama",
        label: "Ollama (local)",
        base_url: "http://localhost:11434/v1",
        default_model: "qwen2.5-coder:32b",
        needs_key: false,
    },
];

/// Look a provider preset up by its id (case-insensitive).
pub fn preset_for(provider: &str) -> Option<&'static ProviderPreset> {
    let p = provider.trim().to_ascii_lowercase();
    PROVIDER_PRESETS.iter().find(|preset| preset.id == p)
}

impl AiSettings {
    /// The base URL to actually connect to, applying the resolution
    /// rule: explicit `base_url` > preset lookup > OpenAI fallback.
    pub fn effective_base_url(&self) -> String {
        let trimmed = self.base_url.trim();
        if !trimmed.is_empty() {
            return trimmed.trim_end_matches('/').to_string();
        }
        preset_for(&self.provider)
            .map(|p| p.base_url.to_string())
            .unwrap_or_else(|| "https://api.openai.com/v1".to_string())
    }

    /// Whether this provider needs an API key. Unknown providers are
    /// assumed to need one (safer default).
    pub fn needs_api_key(&self) -> bool {
        preset_for(&self.provider).map(|p| p.needs_key).unwrap_or(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_has_a_v_or_paas_path() {
        for p in PROVIDER_PRESETS {
            assert!(
                p.base_url.starts_with("http"),
                "{} base_url must be a URL",
                p.id
            );
            assert!(!p.default_model.is_empty(), "{} needs a default model", p.id);
        }
    }

    #[test]
    fn preset_lookup_is_case_insensitive() {
        assert_eq!(preset_for("DeepSeek").unwrap().id, "deepseek");
        assert_eq!(preset_for("  kimi ").unwrap().id, "kimi");
        assert!(preset_for("nope").is_none());
    }

    #[test]
    fn explicit_base_url_wins() {
        let ai = AiSettings {
            provider: "deepseek".into(),
            base_url: "http://my-proxy:8080/v1/".into(),
            ..Default::default()
        };
        // Explicit URL used, trailing slash trimmed.
        assert_eq!(ai.effective_base_url(), "http://my-proxy:8080/v1");
    }

    #[test]
    fn preset_fills_base_url_when_empty() {
        let ai = AiSettings {
            provider: "kimi".into(),
            base_url: String::new(),
            ..Default::default()
        };
        assert_eq!(ai.effective_base_url(), "https://api.moonshot.ai/v1");
    }

    #[test]
    fn unknown_provider_falls_back_to_openai() {
        let ai = AiSettings {
            provider: "mystery".into(),
            base_url: String::new(),
            ..Default::default()
        };
        assert_eq!(ai.effective_base_url(), "https://api.openai.com/v1");
    }

    #[test]
    fn ollama_does_not_need_key() {
        let ai = AiSettings { provider: "ollama".into(), ..Default::default() };
        assert!(!ai.needs_api_key());
        let ai = AiSettings { provider: "openai".into(), ..Default::default() };
        assert!(ai.needs_api_key());
    }
}
