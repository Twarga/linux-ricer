import { useEffect, useState } from "react";
import { listProjects, type ProjectSummary, type AiStatus } from "../lib/bridge";
import { IconNew, IconGear } from "./Icons";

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
      {/* Draggable strip so the frameless-feeling window still moves. */}
      <div className="start-dragbar" />

      <button className="start-gear" onClick={onSettings} title="Settings">
        <IconGear size={18} />
      </button>

      <div className="start-card">
        <div className="start-brand">
          Linux<b>Ricer</b>
        </div>
        <div className="start-tag">
          Describe a Linux desktop — get a real, bootable VM you can watch build
          live.
        </div>

        <button className="start-new" onClick={onNew}>
          <IconNew size={18} /> New Project
        </button>

        <div className="start-section">
          <span>Open a project</span>
          <div className="start-line" />
        </div>

        {!loaded ? (
          <div className="start-empty">Loading…</div>
        ) : projects.length === 0 ? (
          <div className="start-empty">
            No projects yet. Create your first one above.
          </div>
        ) : (
          <div className="start-list">
            {projects.map((p) => (
              <button
                key={p.name}
                className="start-item"
                onClick={() => onOpen(p)}
              >
                <div className="start-item-main">
                  <span className="start-item-name">{p.name}</span>
                  <span className="start-item-meta">
                    {p.image}
                    {p.desktop ? ` · ${p.desktop}` : ""}
                  </span>
                </div>
                <span className="start-item-arrow">→</span>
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
              {ai.provider}/{ai.model}
            </span>
            <span className="sep">·</span>
            {ai.has_key ? (
              <span className="ok">AI ready</span>
            ) : (
              <button className="link-btn" onClick={onSettings}>
                add API key
              </button>
            )}
          </>
        ) : (
          <button className="link-btn" onClick={onSettings}>
            configure AI
          </button>
        )}
      </div>
    </div>
  );
}
