//! Integration test: verify SSE streaming against the mock server.
//! Starts mock-server.py on :9999, calls chat_stream, checks output.

use linux_ricer::llm::{ChatRequest, LlmMessage, LlmProvider, LlmStreamEvent, OpenAiCompatProvider};
use tokio::sync::mpsc;

#[tokio::test]
#[ignore] // run with: cargo test -- --ignored test_sse_stream
async fn test_sse_stream() {
    // Start mock server
    let mut mock = std::process::Command::new("python3")
        .arg("mock-server.py")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("failed to start mock-server.py");
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    let provider = OpenAiCompatProvider::new("openai", "http://127.0.0.1:9999/v1", "sk-test").unwrap();
    let req = ChatRequest {
        messages: vec![
            LlmMessage::system("you are a ricer"),
            LlmMessage::user("say hi"),
        ],
        tools: vec![],
        model: "gpt-5.4-mini".into(),
        max_tokens: Some(64),
    };

    let (tx, mut rx) = mpsc::unbounded_channel();
    let result = provider.chat_stream(&req, tx).await;
    assert!(result.is_ok(), "chat_stream failed: {result:?}");

    // Collect all events
    let mut events = Vec::new();
    while let Some(ev) = rx.recv().await {
        events.push(ev);
    }

    println!("Got {} events:", events.len());
    for ev in &events {
        match ev {
            LlmStreamEvent::TextDelta(s) => print!("{s}"),
            LlmStreamEvent::Done { finish_reason, usage, model } => {
                println!("\n[done] model={model} finish={finish_reason:?} tokens={}+{}={}",
                    usage.prompt_tokens, usage.completion_tokens, usage.total_tokens);
            }
            other => println!("{other:?}"),
        }
    }

    assert!(events.iter().any(|e| matches!(e, LlmStreamEvent::TextDelta(_))),
        "expected at least one TextDelta event");
    assert!(events.iter().any(|e| matches!(e, LlmStreamEvent::Done { .. })),
        "expected Done event");

    mock.kill().ok();
}
