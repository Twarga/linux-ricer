import { useEffect, useRef, useState } from "react";
import {
  onAgentEvent,
  runAgent,
  type AgentEvent,
  type ProjectSummary,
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
  project: ProjectSummary | null;
  onDisplayUrl: (url: string | null) => void;
  onProjectCreated?: (name: string) => void;
  onAgentDone?: () => void;
}

export function ChatPanel({
  project,
  onDisplayUrl,
  onProjectCreated,
  onAgentDone,
}: Props) {
  const [entries, setEntries] = useState<Entry[]>([]);
  const [input, setInput] = useState("");
  const [running, setRunning] = useState(false);
  const scrollRef = useRef<HTMLDivElement>(null);
  const startTimeRef = useRef<number>(0);

  useEffect(() => {
    scrollRef.current?.scrollTo(0, scrollRef.current.scrollHeight);
  }, [entries]);

  function handleEvent(ev: AgentEvent) {
    if ("Start" in ev) {
      if (ev.Start.iteration === 1) startTimeRef.current = Date.now();
      setEntries((prev) => [
        ...prev,
        { kind: "info", text: `Iteration ${ev.Start.iteration}` },
      ]);
    } else if ("TextDelta" in ev) {
      const delta = ev.TextDelta;
      setEntries((prev) => {
        const last = prev[prev.length - 1];
        if (last && last.kind === "assistant") {
          return [...prev.slice(0, -1), { ...last, text: last.text + delta }];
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
            name?: string;
          }
        | null;
      const isErr = res?.status === "error";

      if (name === "create_project" && !isErr && res?.name) {
        onProjectCreated?.(res.name);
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
        copy[realIdx] = { ...t, status: isErr ? "error" : "done", detail: res?.status };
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
          text: `Done · ${ev.Done.total_iterations} iter · ${ev.Done.usage.total_tokens.toLocaleString()} tokens · ${elapsed}s`,
        },
      ]);
    } else if ("Error" in ev) {
      setEntries((prev) => [...prev, { kind: "error", text: ev.Error.message }]);
    }
  }

  async function send() {
    const prompt = input.trim();
    if (!prompt || running) return;
    setInput("");
    setEntries((prev) => [...prev, { kind: "user", text: prompt }]);
    setRunning(true);

    // When a project is already open, steer the agent to edit that folder
    // instead of scaffolding a new one.
    const fullPrompt = project
      ? `Active project: "${project.name}" (image ${project.image}, ${project.desktop}). ` +
        `It already exists in the workspace. Use write_dotfiles with ` +
        `project_name="${project.name}" to add or change files — do NOT call ` +
        `create_project again.\n\n${prompt}`
      : prompt;

    const unlisten = await onAgentEvent(handleEvent);
    try {
      await runAgent(fullPrompt);
    } catch (e) {
      setEntries((prev) => [...prev, { kind: "error", text: String(e) }]);
    } finally {
      unlisten();
      setRunning(false);
      onAgentDone?.();
    }
  }

  function onKey(e: React.KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      send();
    }
  }

  return (
    <div className="pane-chat" style={{ flexBasis: 440, flexGrow: 0 }}>
      <div className="panel-header">Rice Chat</div>
      <div className="messages" ref={scrollRef}>
        {entries.length === 0 && (
          <div className="msg empty">
            {project ? (
              <>
                Working in <b>{project.name}</b>. Describe the look you want —
                e.g. <i>"dark green i3 theme, kitty terminal, rofi launcher"</i> —
                and I'll write the dotfiles.
              </>
            ) : (
              <>
                Describe a Linux desktop and I'll build it in a real VM.
                {"\n\n"}Tip: press <b>New</b> to set up a project folder first, or
                just describe one here and I'll create it.
              </>
            )}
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
          {running ? "…" : "Send"}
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
