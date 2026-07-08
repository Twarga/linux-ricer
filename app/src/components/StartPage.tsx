import { useEffect, useState } from "react";
import { listProjects, type ProjectSummary, type AiStatus } from "../lib/bridge";
import { IconNew, IconGear, IconLayers, IconChevronRight } from "./Icons";

interface Props {
  ai: AiStatus | null;
  onNew: () => void;
  onOpen: (p: ProjectSummary) => void;
  onSettings: () => void;
  reloadKey: number;
}

export function StartPage({ ai, onNew, onOpen, onSettings, reloadKey }: Props) {
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    listProjects()
      .then((ps) => {
        setProjects(ps);
        setLoaded(true);
      })
      .catch(() => setLoaded(true));
  }, [reloadKey]);

  return (
    <div className="start">
      <div className="start-top">
        <div className="brand">
          <span className="mark">
            <IconLayers size={20} />
          </span>
          Linux<b>Ricer</b>
        </div>
        <div className="hspacer" />
        <button className="icon-btn" onClick={onSettings} title="Settings">
          <IconGear size={18} />
        </button>
      </div>

      <div className="start-hero">
        <h1>
          Describe a desktop.
          <br />
          Get a real <b>Linux VM.</b>
        </h1>
        <p>
          Tell the AI what you want — the theme, window manager, terminal,
          launcher — and watch it build a bootable desktop live.
        </p>
        <div className="start-actions">
          <button className="btn btn-primary" onClick={onNew}>
            <IconNew size={16} /> New Project
          </button>
          <button className="btn btn-ghost" onClick={onSettings}>
            <IconGear size={16} /> Configure AI
          </button>
        </div>
      </div>

      <div className="start-section">
        <div className="start-section-head">
          <h2>Recent projects</h2>
          {loaded && projects.length > 0 && (
            <span className="count">{projects.length}</span>
          )}
        </div>

        {!loaded ? (
          <div className="start-empty">Loading…</div>
        ) : projects.length === 0 ? (
          <div className="start-empty">
            No projects yet — create your first rice above.
          </div>
        ) : (
          <div className="project-grid">
            {projects.map((p) => (
              <button
                key={p.name}
                className="project-card"
                onClick={() => onOpen(p)}
              >
                <div className="pc-top">
                  <span className="pc-icon">
                    <IconLayers size={18} />
                  </span>
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div className="pc-name">{p.name}</div>
                    <div className="pc-meta">{p.image}</div>
                  </div>
                  <IconChevronRight size={16} />
                </div>
                <div className="pc-tags">
                  {p.desktop && <span className="chip chip-neutral">{p.desktop}</span>}
                </div>
              </button>
            ))}
          </div>
        )}
      </div>

      <div className="start-foot">
        {ai ? (
          <>
            <span className={`dot ${ai.has_key ? "green" : "red"}`} />
            <span>
              {ai.provider} · {ai.model}
            </span>
            <span className="sep">/</span>
            {ai.has_key ? (
              <span style={{ color: "var(--brand)" }}>ready</span>
            ) : (
              <button
                onClick={onSettings}
                style={{ color: "var(--amber)", background: "none" }}
              >
                add API key →
              </button>
            )}
          </>
        ) : (
          <button
            onClick={onSettings}
            style={{ color: "var(--brand-hi)", background: "none" }}
          >
            configure AI →
          </button>
        )}
      </div>
    </div>
  );
}
