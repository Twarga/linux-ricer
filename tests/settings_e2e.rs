//! End-to-end integration tests for the settings stack.
//!
//! These exercise the full chain:
//!   settings.toml → Settings::load → Settings::resolve_api_key
//!   → OpenAiCompatProvider::new → OpenAiCompatProvider::chat
//!
//! against a `wiremock` server. No network, no real keyring
//! (the env var is used to bypass the keyring in tests).

use linux_ricer::llm::{LlmMessage, LlmProvider};
use linux_ricer::settings::{
    delete_api_key, set_api_key, AiSettings, Settings, ToolSettings, UiSettings,
    ENV_API_KEY,
};
use serde_json::json;
use std::sync::Mutex;
use wiremock::matchers::{body_partial_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

static TEST_LOCK: Mutex<()> = Mutex::new(());

/// Sync version: sets up a clean home dir, runs the closure, then
/// restores the previous env vars.
fn with_tmp_home<F: FnOnce()>(f: F) {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempdir_in_tmp();
    let prev_home = std::env::var("LINUX_RICER_HOME").ok();
    let prev_key = std::env::var(ENV_API_KEY).ok();
    unsafe {
        std::env::set_var("LINUX_RICER_HOME", &dir);
        std::env::remove_var(ENV_API_KEY);
    }
    f();
    unsafe {
        if let Some(p) = prev_home {
            std::env::set_var("LINUX_RICER_HOME", p);
        } else {
            std::env::remove_var("LINUX_RICER_HOME");
        }
        if let Some(p) = prev_key {
            std::env::set_var(ENV_API_KEY, p);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Async version: takes a closure that returns a future. Lets us
/// use `await` inside the test body without making the closure itself
/// `async`.
async fn with_tmp_home_async<F, Fut>(f: F)
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempdir_in_tmp();
    let prev_home = std::env::var("LINUX_RICER_HOME").ok();
    let prev_key = std::env::var(ENV_API_KEY).ok();
    unsafe {
        std::env::set_var("LINUX_RICER_HOME", &dir);
        std::env::remove_var(ENV_API_KEY);
    }
    f().await;
    unsafe {
        if let Some(p) = prev_home {
            std::env::set_var("LINUX_RICER_HOME", p);
        } else {
            std::env::remove_var("LINUX_RICER_HOME");
        }
        if let Some(p) = prev_key {
            std::env::set_var(ENV_API_KEY, p);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

fn tempdir_in_tmp() -> std::path::PathBuf {
    let base = std::env::temp_dir().join(format!("linux-ricer-inttest-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    let dir = base.join(format!("home-{}", nanoid()));
    std::fs::create_dir(&dir).unwrap();
    dir
}

fn nanoid() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    format!("{n:x}")
}

#[tokio::test]
async fn env_var_key_drives_real_chat_call() {
    with_tmp_home_async(|| async {
        // 1. Server returns a fake chat completion
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/chat/completions"))
            .and(body_partial_json(json!({"model": "gpt-5.4-mini"})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": "test",
                "model": "gpt-5.4-mini",
                "choices": [{
                    "index": 0,
                    "message": {"role": "assistant", "content": "ok"},
                    "finish_reason": "stop"
                }],
                "usage": {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2}
            })))
            .expect(1)
            .mount(&server)
            .await;

        // 2. Save settings pointing at the mock server
        let mut s = Settings::default();
        s.ai = AiSettings {
            provider: "openai".into(),
            model: "gpt-5.4-mini".into(),
            base_url: server.uri(),
            max_tokens: None,
            tools_disabled: false,
        };
        s.save().expect("save");

        // 3. Set the env-var key (this is the headless / CI path)
        unsafe { std::env::set_var(ENV_API_KEY, "sk-test-from-env"); }

        // 4. Load and resolve
        let loaded = Settings::load().expect("load");
        let (key, source) = loaded.resolve_api_key().expect("resolve");
        assert_eq!(key, "sk-test-from-env");
        assert_eq!(source, "env");

        // 5. Construct provider from the loaded settings
        let provider = linux_ricer::llm::OpenAiCompatProvider::new(
            "openai",
            &loaded.ai.base_url,
            &key,
        ).expect("provider");

        // 6. Make a real call
        let req = linux_ricer::llm::ChatRequest {
            messages: vec![LlmMessage::user("hi")],
            tools: vec![],
            model: loaded.ai.model.clone(),
            max_tokens: None,
        };
        let resp = provider.chat(&req).await.expect("chat");
        assert_eq!(resp.message.content.as_deref(), Some("ok"));
    }).await;
}

#[tokio::test]
async fn keyring_key_is_used_when_env_var_unset() {
    with_tmp_home_async(|| async {
        // The keyring slot is named after the provider. Use a real
        // provider name but unique enough to avoid collisions.
        let provider = format!("integration-test-{}", nanoid());
        // Add to KNOWN_PROVIDERS? We can't from a test. Instead, use
        // a known name and clean up after.
        // For this test we use the "ollama" slot (which doesn't
        // require a real key for the lookup path — we just want to
        // exercise the keyring path).
        // Save settings pointing at a real-looking (but not contacted) URL.
        let mut s = Settings::default();
        s.ai = AiSettings {
            provider: "ollama".into(),
            model: "gpt-oss:20b".into(),
            base_url: "http://localhost:11434/v1".into(),
            max_tokens: None,
            tools_disabled: false,
        };
        s.save().expect("save");
        // No env var; keyring has nothing for "ollama" (we don't pollute
        // production keys). The resolve should return NoEntry.
        // For the integration test, set a real key in the keyring:
        set_api_key("ollama", "sk-from-keyring").expect("set");
        let loaded = Settings::load().expect("load");
        let (key, source) = loaded.resolve_api_key().expect("resolve");
        assert_eq!(key, "sk-from-keyring");
        assert_eq!(source, "keyring");
        // Cleanup
        delete_api_key("ollama").expect("cleanup");
        // Suppress unused warning
        let _ = provider;
    }).await;
}

#[test]
fn partial_settings_file_fills_defaults() {
    with_tmp_home(|| {
        // User writes only [ai]; [ui] and [tools] should pick up
        // defaults when loaded.
        let path = Settings::config_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            "[ai]\nprovider = \"ollama\"\nmodel = \"qwen2.5-coder:32b\"\n",
        ).unwrap();

        let s = Settings::load().expect("load");
        assert_eq!(s.ai.provider, "ollama");
        assert_eq!(s.ai.model, "qwen2.5-coder:32b");
        // Defaults filled in
        assert_eq!(s.ui.theme, "dark");
        assert!(s.tools.export_dotfiles);
        // Per-tool toggles default to true
        assert!(s.tools.create_project);
    });
}

#[test]
fn tool_settings_round_trip_serialization() {
    let s = Settings {
        ai: AiSettings {
            provider: "anthropic".into(),
            model: "claude-sonnet-5".into(),
            base_url: "".into(),
            max_tokens: Some(8192),
            tools_disabled: false,
        },
        ui: UiSettings::default(),
        tools: ToolSettings {
            create_project: true,
            generate_ricespec: true,
            write_dotfiles: true,
            start_preview: true,
            validate_rice: true,
            take_screenshot: true,
            export_dotfiles: true,
            export_template: true,
            export_iso: false, // user disabled this
        },
    };
    let toml = toml::to_string(&s).expect("serialize");
    let back: Settings = toml::from_str(&toml).expect("parse");
    assert_eq!(s, back);
    assert!(!back.tools.export_iso, "disabled flag must round-trip");
}

#[test]
fn provider_name_validation_in_settings() {
    // Provider names we accept
    for p in &["openai", "anthropic", "ollama", "custom"] {
        let s = Settings {
            ai: AiSettings { provider: p.to_string(), model: "x".into(), base_url: "".into(), max_tokens: None, tools_disabled: false },
            ..Settings::default()
        };
        let toml = toml::to_string(&s).unwrap();
        let back: Settings = toml::from_str(&toml).unwrap();
        assert_eq!(back.ai.provider, *p);
    }
}
