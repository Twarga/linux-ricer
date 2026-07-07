import { useEffect, useRef, useState } from "react";
import {
  onAgentEvent,
  runAgent,
  exportProject,
  type AgentEvent,
} from "../lib/bridge";

type Entry =
  | { kind: "user"; text: string }
  | { kind: "assistant"; text: string }
  | { kind: "error"; text: string }
  | { kind: "info"; text: string }
  | {
      kind: "tool";
      name: string;
      args: string;
      status: "running" | "done" | "error";
      detail?: string;
    };

interface Props {
  onDisplayUrl: (url: string | null) => void;
  onAgentDone?: () => void;
}

export function ChatPanel({ onDisplayUrl, onAgentDone }: Props) {
  const [entries, setEntries] = useState<Entry[]>([]);
  const [input, setInput] = useState("");
  const [running, setRunning] = useState(false);
  const [projectName, setProjectName] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);
  const scrollRef = useRef<HTMLDivElement>(null);
  const startTimeRef = useRef<number>(0);

  useEffect(() => {
    scrollRef.current?.scrollTo(0, scrollRef.current.scrollHeight);
  }, [entries]);

  function handleEvent(ev: AgentEvent) {
    if ("Start" in ev) {
      if (ev.Start.iteration === 1) {
        startTimeRef.current = Date.now();
      }
      setEntries((prev) => [
        ...prev,
        { kind: "info", text: `Iteration ${ev.Start.iteration}` },
      ]);
    } else if ("TextDelta" in ev) {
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
        | {
            status?: string;
            display?: { host?: string; port?: number };
            project_name?: string;
          }
        | null;
      const isErr = res?.status === "error";

      if (name === "create_project" && !isErr && res?.project_name) {
        setProjectName(res.project_name);
      }

      if (name === "start_preview" && !isErr) {
        const host = res?.display?.host ?? "127.0.0.1";
        const port = res?.display?.port ?? 5901;
        onDisplayUrl(`${host}:${port}`);
      }
      setEntries((prev) => {
        const idx = [...prev]
          .reverse()
          .findIndex(
            (e) => e.kind === "tool" && e.name === name && e.status === "running"
          );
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
    } else if ("Done" in ev) {
      const elapsed = startTimeRef.current
        ? ((Date.now() - startTimeRef.current) / 1000).toFixed(1)
        : "?";
      setEntries((prev) => [
        ...prev,
        {
          kind: "info",
          text: `Done in ${ev.Done.total_iterations} iteration${ev.Done.total_iterations !== 1 ? "s" : ""}, ${ev.Done.usage.total_tokens.toLocaleString()} tokens, ${elapsed}s`,
        },
      ]);
    } else if ("Error" in ev) {
      setEntries((prev) => [
        ...prev,
        { kind: "error", text: ev.Error.message },
      ]);
    }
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
      onAgentDone?.();
    }
  }

  async function doExport(format: string) {
    if (!projectName || exporting) return;
    setExporting(true);
    setEntries((prev) => [
      ...prev,
      { kind: "info", text: `Exporting ${format}...` },
    ]);
    try {
      const output = await exportProject(projectName, format);
      setEntries((prev) => [
        ...prev,
        { kind: "info", text: `Export ${format}: ${output || "done"}` },
      ]);
    } catch (e) {
      setEntries((prev) => [
        ...prev,
        { kind: "error", text: `Export failed: ${e}` },
      ]);
    } finally {
      setExporting(false);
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
            <span className="spinner" /> working...
          </div>
        )}
      </div>
      <div className="composer">
        <textarea
          value={input}
          placeholder="Describe your desktop..."
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={onKey}
          disabled={running}
        />
        <button onClick={send} disabled={running || !input.trim()}>
          {running ? "..." : "Build"}
        </button>
      </div>
      {projectName && !running && (
        <div className="export-bar">
          <span className="export-label">Export:</span>
          <button
            className="export-btn"
            onClick={() => doExport("dotfiles")}
            disabled={exporting}
          >
            Dotfiles
          </button>
          <button
            className="export-btn"
            onClick={() => doExport("template")}
            disabled={exporting}
          >
            Template
          </button>
          <button
            className="export-btn"
            onClick={() => doExport("iso")}
            disabled={exporting}
          >
            ISO
          </button>
        </div>
      )}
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
    case "info":
      return (
        <div key={i} className="msg info">
          {e.text}
        </div>
      );
    case "tool": {
      const cls =
        e.status === "error"
          ? "msg tool err"
          : e.status === "done"
            ? "msg tool done"
            : "msg tool";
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
