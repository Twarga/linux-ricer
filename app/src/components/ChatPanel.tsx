import { useEffect, useRef, useState } from "react";
import {
  onAgentEvent,
  runAgent,
  type AgentEvent,
  type LlmMessage,
  type ProjectSummary,
} from "../lib/bridge";
import { Composer } from "./chat/Composer";
import {
  IconSparkle,
  IconCheck,
  IconX,
  IconChevronRight,
} from "./Icons";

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
  persona: string;
  onDisplayUrl: (url: string | null) => void;
  onProjectCreated?: (name: string) => void;
  onAgentDone?: () => void;
}

export function ChatPanel({
  project,
  persona,
  onDisplayUrl,
  onProjectCreated,
  onAgentDone,
}: Props) {
  const [entries, setEntries] = useState<Entry[]>([]);
  const [input, setInput] = useState("");
  const [running, setRunning] = useState(false);
  const scrollRef = useRef<HTMLDivElement>(null);
  const startTimeRef = useRef<number>(0);
  const historyRef = useRef<LlmMessage[]>([]);

  useEffect(() => {
    scrollRef.current?.scrollTo(0, scrollRef.current.scrollHeight);
  }, [entries]);

  function clearChat() {
    setEntries([]);
    historyRef.current = [];
  }

  function handleEvent(ev: AgentEvent) {
    if ("Start" in ev) {
      if (ev.Start.iteration === 1) startTimeRef.current = Date.now();
      setEntries((prev) => [
        ...prev,
        { kind: "info", text: `iteration ${ev.Start.iteration}` },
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
          text: `done · ${ev.Done.total_iterations} iter · ${ev.Done.usage.total_tokens.toLocaleString()} tok · ${elapsed}s`,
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

    const fullPrompt = project
      ? `Active project: "${project.name}" (image ${project.image}, ${project.desktop}). ` +
        `It already exists in the workspace. Use write_dotfiles with ` +
        `project_name="${project.name}" to add or change files — do NOT call ` +
        `create_project again.\n\n${prompt}`
      : prompt;

    const systemPrompt = persona.trim() || undefined;
    const priorHistory =
      historyRef.current.length > 0 ? historyRef.current : undefined;

    const unlisten = await onAgentEvent(handleEvent);
    try {
      const result = await runAgent(fullPrompt, priorHistory, systemPrompt);
      historyRef.current = result.history;
    } catch (e) {
      setEntries((prev) => [...prev, { kind: "error", text: String(e) }]);
    } finally {
      unlisten();
      setRunning(false);
      onAgentDone?.();
    }
  }

  const turns = historyRef.current.filter((m) => m.role === "user").length;

  return (
    <div className="pane-chat">
      <div className="panel-head">
        <IconSparkle size={15} />
        <span className="title">Rice Chat</span>
        {turns > 0 && (
          <span className="mem-badge" title="Conversation turns in memory">
            {turns} turn{turns !== 1 ? "s" : ""}
          </span>
        )}
        <div className="hspacer" />
        {running && <span className="spinner" />}
        {entries.length > 0 && !running && (
          <button className="btn-subtle btn" style={{ height: 26, padding: "0 10px", fontSize: "var(--fz-xs)" }} onClick={clearChat}>
            Clear
          </button>
        )}
      </div>

      <div className="messages" ref={scrollRef}>
        {entries.length === 0 ? (
          <div className="chat-empty">
            <div className="glyph">
              <IconSparkle size={24} />
            </div>
            {project ? (
              <>
                Working in <b>{project.name}</b>. Describe the look you want —
                e.g. <i>"dark gruvbox i3, kitty terminal, rofi launcher"</i> — and
                I'll write the dotfiles.
              </>
            ) : (
              <>
                Describe a Linux desktop and I'll build it in a real VM. Press{" "}
                <b>New Project</b> first, or just describe one here.
              </>
            )}
          </div>
        ) : (
          entries.map((e, i) => <Message key={i} e={e} />)
        )}
        {running && (
          <div className="tool-card running">
            <span className="tc-icon">
              <span className="spinner" />
            </span>
            <span className="tc-detail">working…</span>
          </div>
        )}
      </div>

      <Composer value={input} onChange={setInput} onSend={send} disabled={running} />
    </div>
  );
}

function Message({ e }: { e: Entry }) {
  switch (e.kind) {
    case "user":
      return (
        <div className="msg msg-user">
          <div className="msg-row">
            <div className="msg-who">
              <span className="badge you">Y</span> You
            </div>
            <div className="bubble">{e.text}</div>
          </div>
        </div>
      );
    case "assistant":
      return (
        <div className="msg msg-ai">
          <div className="msg-row">
            <div className="msg-who">
              <span className="badge ai">AI</span> Assistant
            </div>
            <div className="bubble">{e.text}</div>
          </div>
        </div>
      );
    case "error":
      return <div className="msg msg-error">{e.text}</div>;
    case "info":
      return <div className="msg msg-info">{e.text}</div>;
    case "tool": {
      const cls =
        e.status === "error"
          ? "tool-card err"
          : e.status === "done"
            ? "tool-card done"
            : "tool-card running";
      const icon =
        e.status === "done" ? (
          <IconCheck size={13} />
        ) : e.status === "error" ? (
          <IconX size={13} />
        ) : (
          <IconChevronRight size={13} />
        );
      return (
        <div className={"msg " + cls}>
          <span className="tc-icon">{icon}</span>
          <span className="tc-name">{e.name}</span>
          <span className="tc-detail">
            {e.status === "running" ? e.args : e.detail ?? "done"}
          </span>
        </div>
      );
    }
  }
}
