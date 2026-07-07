//! Integration tests for the OpenAI-compat provider.
//!
//! These spin up a `wiremock` HTTP server, point the provider at it,
//! and verify the full request/response cycle. No network access.

use linux_ricer::llm::{
    ChatRequest, LlmMessage, LlmProvider, LlmStreamEvent, OpenAiCompatProvider,
    ToolDefinition,
};
use serde_json::json;
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn make_provider(server: &MockServer) -> OpenAiCompatProvider {
    OpenAiCompatProvider::new(
        "test",
        server.uri(),
        "sk-test-key-1234",
    )
    .expect("provider")
}

#[tokio::test]
async fn chat_round_trip_text_response() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(header("authorization", "Bearer sk-test-key-1234"))
        .and(body_partial_json(json!({"model": "test-model"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "chatcmpl-1",
            "model": "test-model",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": "Hello, world!",
                },
                "finish_reason": "stop"
            }],
            "usage": {
                "prompt_tokens": 10,
                "completion_tokens": 5,
                "total_tokens": 15
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let provider = make_provider(&server);
    let req = ChatRequest {
        messages: vec![LlmMessage::user("hi")],
        tools: vec![],
        model: "test-model".into(),
        max_tokens: None,
    };
    let resp = provider.chat(&req).await.expect("chat");

    assert_eq!(resp.message.role, linux_ricer::llm::LlmRole::Assistant);
    assert_eq!(resp.message.content.as_deref(), Some("Hello, world!"));
    assert!(resp.message.tool_calls.is_none());
    assert_eq!(resp.finish_reason, linux_ricer::llm::FinishReason::Stop);
    assert_eq!(resp.usage.prompt_tokens, 10);
    assert_eq!(resp.usage.completion_tokens, 5);
    assert_eq!(resp.model, "test-model");
}

#[tokio::test]
async fn chat_round_trip_tool_call_response() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "chatcmpl-2",
            "model": "test-model",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [{
                        "id": "call_abc",
                        "type": "function",
                        "function": {
                            "name": "create_project",
                            "arguments": "{\"name\":\"twargaos\"}"
                        }
                    }]
                },
                "finish_reason": "tool_calls"
            }],
            "usage": {
                "prompt_tokens": 100,
                "completion_tokens": 20,
                "total_tokens": 120
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let provider = make_provider(&server);
    let req = ChatRequest {
        messages: vec![
            LlmMessage::system("you are a ricer"),
            LlmMessage::user("make me a dark green i3"),
        ],
        tools: vec![ToolDefinition {
            name: "create_project".into(),
            description: "create a project".into(),
            parameters: json!({"type": "object"}),
            strict: false,
        }],
        model: "test-model".into(),
        max_tokens: Some(1024),
    };
    let resp = provider.chat(&req).await.expect("chat");

    assert_eq!(resp.finish_reason, linux_ricer::llm::FinishReason::ToolCalls);
    let calls = resp.message.tool_calls.expect("tool calls present");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].id, "call_abc");
    assert_eq!(calls[0].name, "create_project");
    assert_eq!(calls[0].arguments, json!({"name": "twargaos"}));
}

#[tokio::test]
async fn auth_failure_returns_lm_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "error": {"message": "Invalid API key", "type": "auth"}
        })))
        .mount(&server)
        .await;

    let provider = make_provider(&server);
    let req = ChatRequest {
        messages: vec![LlmMessage::user("hi")],
        tools: vec![],
        model: "test-model".into(),
        max_tokens: None,
    };
    let err = provider.chat(&req).await.expect_err("should fail");
    assert!(matches!(err, linux_ricer::llm::LlmError::Auth(_)), "got {err:?}");
}

#[tokio::test]
async fn rate_limit_returns_lm_error_with_retry_after() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "30")
                .set_body_json(json!({"error": {"message": "slow down"}})),
        )
        .mount(&server)
        .await;

    let provider = make_provider(&server);
    let req = ChatRequest {
        messages: vec![LlmMessage::user("hi")],
        tools: vec![],
        model: "test-model".into(),
        max_tokens: None,
    };
    let err = provider.chat(&req).await.expect_err("should fail");
    match err {
        linux_ricer::llm::LlmError::RateLimit { retry_after_secs } => {
            assert_eq!(retry_after_secs, 30);
        }
        other => panic!("expected RateLimit, got {other:?}"),
    }
}

#[tokio::test]
async fn model_not_found_returns_lm_error() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "error": {"message": "model not found", "type": "not_found"}
        })))
        .mount(&server)
        .await;

    let provider = make_provider(&server);
    let req = ChatRequest {
        messages: vec![LlmMessage::user("hi")],
        tools: vec![],
        model: "nope".into(),
        max_tokens: None,
    };
    let err = provider.chat(&req).await.expect_err("should fail");
    assert!(matches!(err, linux_ricer::llm::LlmError::ModelNotFound(_)));
}

#[tokio::test]
async fn test_connection_lists_models() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "object": "list",
            "data": [
                {"id": "gpt-5.4-mini"},
                {"id": "gpt-5.4-nano"},
                {"id": "gpt-oss-20b"}
            ]
        })))
        .mount(&server)
        .await;

    let provider = make_provider(&server);
    let models = provider.test_connection().await.expect("ok");
    assert_eq!(models, vec!["gpt-5.4-mini", "gpt-5.4-nano", "gpt-oss-20b"]);
}

#[tokio::test]
async fn streaming_response_yields_text_and_done() {
    // SSE stream is text/event-stream. Two `data: {...}` events, then `data: [DONE]`.
    let server = MockServer::start().await;
    let sse_body = "data: {\"id\":\"1\",\"model\":\"test-model\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Hello \"}}]}\n\n\
data: {\"id\":\"1\",\"model\":\"test-model\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"world!\"}}]}\n\n\
data: {\"id\":\"1\",\"model\":\"test-model\",\"choices\":[{\"index\":0,\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":5,\"completion_tokens\":2,\"total_tokens\":7}}\n\n\
data: [DONE]\n\n";

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_string(sse_body),
        )
        .mount(&server)
        .await;

    let provider = make_provider(&server);
    let req = ChatRequest {
        messages: vec![LlmMessage::user("hi")],
        tools: vec![],
        model: "test-model".into(),
        max_tokens: None,
    };
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    provider.chat_stream(&req, tx).await.expect("stream");

    let mut text = String::new();
    let mut final_usage = None;
    let mut final_finish = None;
    while let Some(ev) = rx.recv().await {
        match ev {
            LlmStreamEvent::Start => {}
            LlmStreamEvent::TextDelta(s) => text.push_str(&s),
            LlmStreamEvent::ToolCall(_) => panic!("no tool call expected"),
            LlmStreamEvent::Done { finish_reason, usage, model } => {
                final_finish = Some(finish_reason);
                final_usage = Some(usage);
                assert_eq!(model, "test-model");
            }
            LlmStreamEvent::Error(e) => panic!("stream error: {e}"),
        }
    }
    assert_eq!(text, "Hello world!");
    assert_eq!(final_finish, Some(linux_ricer::llm::FinishReason::Stop));
    let usage = final_usage.expect("usage");
    assert_eq!(usage.prompt_tokens, 5);
    assert_eq!(usage.completion_tokens, 2);
}
