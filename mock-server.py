#!/usr/bin/env python3
"""Minimal mock OpenAI API for linux-ricer E2E testing."""
import http.server, json

class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a, **k): pass

    def do_POST(self):
        if self.path in ("/chat/completions", "/v1/chat/completions"):
            length = int(self.headers.get("content-length", 0))
            body = json.loads(self.rfile.read(length))
            stream = body.get("stream", False)
            model = body.get("model", "gpt-5.4-mini")

            if body.get("messages") and body["messages"][-1].get("role") == "user" and body["messages"][-1].get("content", "").startswith("say hi"):
                text = "Hello! Welcome to linux-ricer."
                usage = {"prompt_tokens": 12, "completion_tokens": 9, "total_tokens": 21}
                finish = "stop"
            else:
                text = None
                tool_calls = [{"id": "call_test_1", "type": "function",
                    "function": {"name": "create_rice_project",
                                 "arguments": json.dumps({"name": "TwargaOS", "distro": "debian", "desktop": "i3", "theme": "dark-green"})}
                }]
                usage = {"prompt_tokens": 50, "completion_tokens": 20, "total_tokens": 70}
                finish = "stop"

            if stream:
                # SSE format: each chunk is `data: {...}\n\n`
                self.send_response(200)
                self.send_header("content-type", "text/event-stream")
                self.send_header("cache-control", "no-cache")
                self.end_headers()

                if text is not None:
                    # Text content
                    chunk = json.dumps({"id": "chatcmpl-1", "model": model,
                        "choices": [{"index": 0, "delta": {"role": "assistant", "content": text}, "finish_reason": None}]})
                    self.wfile.write(f"data: {chunk}\n\n".encode()); self.wfile.flush()
                else:
                    # Tool call deltas
                    for i, tc in enumerate(tool_calls):
                        chunk = json.dumps({"id": "chatcmpl-2", "model": model,
                            "choices": [{"index": 0, "delta": {"tool_calls": [{
                                "index": i, "id": tc["id"], "type": "function",
                                "function": {"name": tc["function"]["name"], "arguments": tc["function"]["arguments"]}
                            }]}, "finish_reason": None}]})
                        self.wfile.write(f"data: {chunk}\n\n".encode()); self.wfile.flush()

                # Final chunk with usage
                final = json.dumps({"id": "chatcmpl-1", "model": model,
                    "choices": [{"index": 0, "delta": {}, "finish_reason": finish}],
                    "usage": usage})
                self.wfile.write(f"data: {final}\n\n".encode()); self.wfile.flush()
                self.wfile.write(b"data: [DONE]\n\n"); self.wfile.flush()
            else:
                # Non-streaming JSON
                resp = {"id": "chatcmpl-1", "model": model,
                    "choices": [{"index": 0, "message": {"role": "assistant", "content": text or "Done."},
                                 "finish_reason": finish}],
                    "usage": usage}
                data = json.dumps(resp).encode()
                self.send_response(200)
                self.send_header("content-type", "application/json")
                self.send_header("content-length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)
        else:
            self.send_response(404); self.end_headers()

    def do_GET(self):
        if self.path in ("/v1/models", "/models"):
            data = json.dumps({"object": "list", "data": [{"id": "gpt-5.4-mini"}]}).encode()
            self.send_response(200)
            self.send_header("content-type", "application/json")
            self.send_header("content-length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        else:
            self.send_response(404); self.end_headers()

http.server.HTTPServer(("127.0.0.1", 9999), Handler).serve_forever()
