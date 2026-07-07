#!/usr/bin/env python3
"""Scripted mock OpenAI API for the linux-ricer end-to-end agent test.

It drives a realistic ricing sequence by counting how many tool-result
messages the agent has sent back, then returning the next tool call:

  turn 0 -> create_project   (pure filesystem — writes yeast.yaml)
  turn 1 -> write_dotfiles   (pure filesystem — writes files/)
  turn 2 -> start_preview    (calls `yeast up` — expected to fail w/o KVM;
                              proves the loop feeds the error back)
  turn 3 -> final answer     ("stop")

This exercises the full chain: chat command -> agent loop -> tool_exec
-> yeast CLI, with no real API key or VM required.
"""
import http.server, json

def count_tool_msgs(messages):
    return sum(1 for m in messages if m.get("role") == "tool")

def next_response(messages, model):
    turn = count_tool_msgs(messages)
    if turn == 0:
        tc = {"name": "create_project", "arguments": {
            "name": "twargaos", "base_distro": "debian",
            "base_version": "12", "desktop": "i3"}}
        return ("tool_calls", None, tc)
    if turn == 1:
        tc = {"name": "write_dotfiles", "arguments": {
            "project_name": "twargaos",
            "files": {
                "i3/config": "# TwargaOS i3\nexec i3\nbar { colors { background #0a1a0a } }\n",
                "kitty/kitty.conf": "font_size 12\nbackground #0a1a0a\n"}}}
        return ("tool_calls", None, tc)
    if turn == 2:
        tc = {"name": "start_preview", "arguments": {"project_name": "twargaos"}}
        return ("tool_calls", None, tc)
    return ("stop",
            "Done. TwargaOS project created with a dark-green i3 config. "
            "(Preview needs KVM on this host.)", None)

class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a, **k): pass

    def do_POST(self):
        if self.path not in ("/chat/completions", "/v1/chat/completions"):
            self.send_response(404); self.end_headers(); return
        length = int(self.headers.get("content-length", 0))
        body = json.loads(self.rfile.read(length))
        model = body.get("model", "mock")
        finish, text, tc = next_response(body.get("messages", []), model)

        message = {"role": "assistant", "content": text}
        if tc is not None:
            message["tool_calls"] = [{
                "id": f"call_{tc['name']}",
                "type": "function",
                "function": {"name": tc["name"],
                             "arguments": json.dumps(tc["arguments"])}}]
            message["content"] = None

        resp = {"id": "chatcmpl-e2e", "model": model,
                "choices": [{"index": 0, "message": message,
                             "finish_reason": finish}],
                "usage": {"prompt_tokens": 40, "completion_tokens": 15,
                          "total_tokens": 55}}
        data = json.dumps(resp).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path in ("/v1/models", "/models"):
            data = json.dumps({"object": "list",
                               "data": [{"id": "mock"}]}).encode()
            self.send_response(200)
            self.send_header("content-type", "application/json")
            self.send_header("content-length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        else:
            self.send_response(404); self.end_headers()

if __name__ == "__main__":
    http.server.HTTPServer(("127.0.0.1", 9998), Handler).serve_forever()
