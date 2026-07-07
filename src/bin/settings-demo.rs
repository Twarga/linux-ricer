//! Tiny binary that loads settings + key and constructs a provider.
//! Used as a manual smoke test (`cargo run --bin settings-demo`).

use linux_ricer::llm::{LlmMessage, LlmProvider};
use linux_ricer::settings::{Settings, ENV_API_KEY};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Load settings
    let settings = Settings::load()?;
    println!("== settings.toml loaded from {:?} ==", Settings::config_path());
    println!("  ai.provider      = {}", settings.ai.provider);
    println!("  ai.model         = {}", settings.ai.model);
    println!("  ai.base_url      = {}", settings.ai.base_url);
    println!("  ai.max_tokens    = {:?}", settings.ai.max_tokens);
    println!("  ui.theme         = {}", settings.ui.theme);
    println!("  ui.accent        = {}", settings.ui.accent);
    println!("  tools.export_iso = {}", settings.tools.export_iso);
    println!("  tools.create_project = {}", settings.tools.create_project);

    // 2. Resolve the API key
    let (key, source) = settings
        .resolve_api_key()
        .map_err(|e| format!("(no key set — set {} or use Settings UI: {e})", ENV_API_KEY))?;
    println!("\n== API key resolved ==");
    println!("  source: {}", source);
    println!("  key:   {}...", &key.chars().take(8).collect::<String>());

    // 3. Construct provider and make a one-line chat call
    let provider = linux_ricer::llm::OpenAiCompatProvider::new(
        &settings.ai.provider,
        &settings.ai.base_url,
        &key,
    )?;

    let req = linux_ricer::llm::ChatRequest {
        messages: vec![LlmMessage::system("you are a ricer"), LlmMessage::user("say hi")],
        tools: vec![],
        model: settings.ai.model.clone(),
        max_tokens: Some(64),
    };

    println!("\n== sending chat request to {}/chat/completions ==", settings.ai.base_url);
    let resp = provider.chat(&req).await?;
    println!("  finish: {:?}", resp.finish_reason);
    println!("  model:  {}", resp.model);
    println!("  usage:  {} in / {} out", resp.usage.prompt_tokens, resp.usage.completion_tokens);
    if let Some(c) = resp.message.content {
        println!("  reply: {}", c);
    }
    Ok(())
}
