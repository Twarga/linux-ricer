//! OS keyring storage for the LLM API key.
//!
//! The key is **never** written to disk in plaintext. We use the
//! platform-native credential store:
//!
//! - **Linux**: Secret Service via D-Bus (GNOME Keyring, KWallet)
//! - **macOS**: Keychain
//! - **Windows**: Credential Manager
//!
//! # Service / user convention
//!
//! Each entry is identified by `(service, user)`:
//! - `service` = `"ai.commandcode.linux-ricer"`
//! - `user`    = `"api-key-<provider>"` (e.g. `"api-key-openai"`)
//!
//! One entry per provider. The settings file stores the *user*
//! reference, never the key itself.
//!
//! # Env var override (CI / headless)
//!
//! Set `LINUX_RICER_API_KEY` to bypass the keyring entirely. Useful
//! for CI, Docker, and any environment without a running secret
//! service. The settings loader checks this first.

use keyring::Entry;
use thiserror::Error;

pub const KEYRING_SERVICE: &str = "ai.commandcode.linux-ricer";
pub const ENV_API_KEY: &str = "LINUX_RICER_API_KEY";

#[derive(Debug, Error)]
pub enum KeyringError {
    #[error("no API key configured for provider {0:?} — set it via Settings → AI")]
    NoEntry(String),
    #[error("keyring backend error: {0}")]
    Backend(#[from] keyring::Error),
    #[error("no keyring backend is available (e.g. no D-Bus on Linux) — set {env} to use an env-var key instead", env = ENV_API_KEY)]
    NoBackend,
}

/// All known provider aliases we store keys for. The actual storage
/// slot is `api-key-<provider>`, so swapping providers doesn't
/// require re-typing the key.
pub const KNOWN_PROVIDERS: &[&str] = &["openai", "anthropic", "ollama", "custom"];

fn user_for(provider: &str) -> String {
    format!("api-key-{provider}")
}

/// Look up the API key for `provider`. Checks (in order):
/// 1. `LINUX_RICER_API_KEY` env var (always, regardless of provider)
/// 2. OS keyring under `service=KEYRING_SERVICE, user=api-key-<provider>`
pub fn get_api_key(provider: &str) -> Result<String, KeyringError> {
    // 1. env var override — works for any provider. Use this in CI,
    // Docker, or any environment without a running secret service.
    if let Ok(k) = std::env::var(ENV_API_KEY) {
        if !k.is_empty() {
            return Ok(k);
        }
    }

    // 2. keyring
    let entry = Entry::new(KEYRING_SERVICE, &user_for(provider))?;
    match entry.get_password() {
        Ok(pw) if !pw.is_empty() => Ok(pw),
        Ok(_) => Err(KeyringError::NoEntry(provider.into())),
        Err(keyring::Error::NoEntry) => Err(KeyringError::NoEntry(provider.into())),
        Err(e) => Err(KeyringError::Backend(e)),
    }
}

/// Store the API key for `provider` in the OS keyring.
/// Overwrites any existing entry.
pub fn set_api_key(provider: &str, key: &str) -> Result<(), KeyringError> {
    let entry = Entry::new(KEYRING_SERVICE, &user_for(provider))?;
    entry.set_password(key)?;
    Ok(())
}

/// Delete the API key for `provider` from the OS keyring.
/// Returns `Ok(())` even if the entry didn't exist.
pub fn delete_api_key(provider: &str) -> Result<(), KeyringError> {
    let entry = Entry::new(KEYRING_SERVICE, &user_for(provider))?;
    match entry.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()), // already absent
        Err(e) => Err(KeyringError::Backend(e)),
    }
}

/// List the providers that currently have a key in the keyring.
/// Used by the Settings UI to show "✓ Key set" indicators.
pub fn list_providers_with_keys() -> Vec<String> {
    KNOWN_PROVIDERS
        .iter()
        .filter(|p| {
            Entry::new(KEYRING_SERVICE, &user_for(p))
                .and_then(|e| e.get_password())
                .map(|s| !s.is_empty())
                .unwrap_or(false)
        })
        .map(|s| s.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // The OS keyring backend on a CI machine is a real D-Bus service
    // (or whatever the platform provides). To make tests reliable we
    // serialise them and clean up after each test.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn unique_provider_name(test: &str) -> String {
        // The keyring service+user is process-global, so use unique
        // names per test to avoid collisions when tests run in
        // parallel against a shared secret service.
        format!("test-{test}-{}", std::process::id())
    }

    fn cleanup(provider: &str) {
        let _ = delete_api_key(provider);
    }

    #[test]
    fn env_var_takes_precedence() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let provider = unique_provider_name("env-override");
        let key = "sk-from-env-1234567890";
        // SAFETY: tests are serialised by TEST_LOCK
        unsafe { std::env::set_var(ENV_API_KEY, key) };

        let got = get_api_key(provider.as_str()).expect("got");
        assert_eq!(got, key);

        unsafe { std::env::remove_var(ENV_API_KEY) };
    }

    #[test]
    fn keyring_round_trip() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let provider = unique_provider_name("round-trip");
        cleanup(&provider);

        set_api_key(&provider, "sk-test-abcdef").expect("set");
        let got = get_api_key(&provider).expect("get");
        assert_eq!(got, "sk-test-abcdef");

        cleanup(&provider);
    }

    #[test]
    fn missing_entry_is_clear_error() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let provider = unique_provider_name("missing");
        cleanup(&provider);

        let err = get_api_key(&provider).expect_err("must fail");
        match err {
            KeyringError::NoEntry(p) => assert_eq!(p, provider),
            other => panic!("expected NoEntry, got {other:?}"),
        }
    }

    #[test]
    fn delete_is_idempotent() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let provider = unique_provider_name("delete-idempotent");
        cleanup(&provider);

        // Deleting a never-stored entry must succeed (no error).
        delete_api_key(&provider).expect("delete never-stored");

        // After set + delete + get, we should get NoEntry.
        set_api_key(&provider, "sk-xyz").expect("set");
        delete_api_key(&provider).expect("delete");
        assert!(matches!(get_api_key(&provider), Err(KeyringError::NoEntry(_))));
    }

    #[test]
    fn list_providers_finds_what_we_set() {
        // list_providers_with_keys only inspects KNOWN_PROVIDERS, so
        // we set keys for the standard slots and look for them there.
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Use known provider names, with process-id suffix in a
        // side-channel key (we just want to test the listing
        // behaviour — not key isolation here).
        for p in KNOWN_PROVIDERS {
            cleanup(p);
        }
        set_api_key("ollama", "sk-ollama-test").expect("set ollama");
        set_api_key("custom", "sk-custom-test").expect("set custom");

        let with_keys = list_providers_with_keys();
        assert!(with_keys.contains(&"ollama".to_string()), "{with_keys:?}");
        assert!(with_keys.contains(&"custom".to_string()), "{with_keys:?}");

        delete_api_key("ollama").expect("cleanup ollama");
        delete_api_key("custom").expect("cleanup custom");
    }

    #[test]
    fn empty_string_is_treated_as_missing() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let provider = unique_provider_name("empty");
        cleanup(&provider);
        set_api_key(&provider, "").expect("set");
        let err = get_api_key(&provider).expect_err("must fail");
        assert!(matches!(err, KeyringError::NoEntry(_)));
        cleanup(&provider);
    }
}
