import { useEffect, useRef, useState } from "react";
import { onAgentEvent, runAgent, type AgentEvent } from "../lib/bridge";

type Entry =
  | { kind: "user"; text: string }
  | { kind: "assistant"; text: string }
  | { kind: "error"; text: string }
  | {
      kind: "tool";
      name: string;
      args: string;
      status: "running" | "done" | "error";
      detail?: string;
    };

interface Props {
  onDisplayUrl: (url: string | null) => void;
}

export function ChatPanel({ onDisplayUrl }: Props) {
  const [entries, setEntries] = useState<Entry[]>([]);
  const [input, setInput] = useState("");
  const [running, setRunning] = useState(false);
  const scrollRef = useRef<HTMLDivElement>(null);

  // Auto-scroll to bottom on new entries.
  useEffect(() => {
    scrollRef.current?.scrollTo(0, scrollRef.current.scrollHeight);
  }, [entries]);

  function handleEvent(ev: AgentEvent) {
    if ("TextDelta" in ev) {
      const delta = ev.TextDelta;
      setEntries((prev) => {
        const last = prev[prev.length - 1];
        if (last && last.kind === "assistant") {
          return [
            ...prev.slice(0, -1),
            { ...last, text: last.text + delta },
          ];
        }
        return [...prev, { kind: "assistant", text: delta }];
      });
    } else if ("ToolCallStart" in ev) {
      const { call } = ev.ToolCallStart;
      const args = JSON.stringify(call.arguments);
      setEntries((prev) => [
        ...prev,
        { kind: "tool", name: call.name, args, status: "running" },
      ]);
    } else if ("ToolCallDone" in ev) {
      const { name, result } = ev.ToolCallDone;
      const res = result as
        | { status?: string; display?: { host?: string; port?: number } }
        | null;
      const isErr = res?.status === "error";
      // When the preview boots, light up the VNC panel. Prefer an explicit
      // display target from the result; otherwise fall back to the Yeast
      // default (127.0.0.1:5901).
      if (name === "start_preview" && !isErr) {
        const host = res?.display?.host ?? "127.0.0.1";
        const port = res?.display?.port ?? 5901;
        onDisplayUrl(`${host}:${port}`);
      }
      setEntries((prev) => {
        // Mark the most recent running tool with this name as finished.
        const idx = [...prev]
          .reverse()
          .findIndex((e) => e.kind === "tool" && e.name === name && e.status === "running");
        if (idx === -1) return prev;
        const realIdx = prev.length - 1 - idx;
        const copy = [...prev];
        const t = copy[realIdx] as Extract<Entry, { kind: "tool" }>;
        copy[realIdx] = {
          ...t,
          status: isErr ? "error" : "done",
          detail: res?.status,
        };
        return copy;
      });
    } else if ("Error" in ev) {
      setEntries((prev) => [...prev, { kind: "error", text: ev.Error.message }]);
    }
    // Start / Done are handled implicitly (spinner + running flag).
  }

  async function send() {
    const prompt = input.trim();
    if (!prompt || running) return;
    setInput("");
    setEntries((prev) => [...prev, { kind: "user", text: prompt }]);
    setRunning(true);

    const unlisten = await onAgentEvent(handleEvent);
    try {
      await runAgent(prompt);
    } catch (e) {
      setEntries((prev) => [
        ...prev,
        { kind: "error", text: String(e) },
      ]);
    } finally {
      unlisten();
      setRunning(false);
    }
  }

  function onKey(e: React.KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      send();
    }
  }

  return (
    <div className="chat">
      <div className="messages" ref={scrollRef}>
        {entries.length === 0 && (
          <div className="msg assistant">
            Describe a Linux desktop and I'll build it in a real VM.
            {"\n\n"}Try: <i>"Make a dark green i3 desktop called TwargaOS
            with kitty and rofi."</i>
          </div>
        )}
        {entries.map((e, i) => renderEntry(e, i))}
        {running && (
          <div className="msg tool">
            <span className="spinner" /> working…
          </div>
        )}
      </div>
      <div className="composer">
        <textarea
          value={input}
          placeholder="Describe your desktop…"
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={onKey}
          disabled={running}
        />
        <button onClick={send} disabled={running || !input.trim()}>
          {running ? "…" : "Build"}
        </button>
      </div>
    </div>
  );
}

function renderEntry(e: Entry, i: number) {
  switch (e.kind) {
    case "user":
      return (
        <div key={i} className="msg user">
          {e.text}
        </div>
      );
    case "assistant":
      return (
        <div key={i} className="msg assistant">
          {e.text}
        </div>
      );
    case "error":
      return (
        <div key={i} className="msg error">
          {e.text}
        </div>
      );
    case "tool": {
      const cls =
        e.status === "error" ? "msg tool err" : e.status === "done" ? "msg tool done" : "msg tool";
      const mark = e.status === "done" ? "✓" : e.status === "error" ? "✗" : "▸";
      return (
        <div key={i} className={cls}>
          <span className="tname">
            {mark} {e.name}
          </span>{" "}
          {e.status === "running" ? e.args : e.detail ?? "done"}
        </div>
      );
    }
  }
}
