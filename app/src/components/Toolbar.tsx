import { useEffect, useRef, useState } from "react";
import type { ProjectSummary } from "../lib/bridge";
import { listProjects } from "../lib/bridge";
import {
  IconNew,
  IconOpen,
  IconSave,
  IconExport,
  IconBuild,
  IconStop,
  IconChevronDown,
  IconGear,
} from "./Icons";

interface Props {
  project: ProjectSummary | null;
  building: boolean;
  running: boolean;
  onNew: () => void;
  onOpen: (p: ProjectSummary) => void;
  onHome: () => void;
  onBuild: () => void;
  onStop: () => void;
  onExport: (format: string) => void;
  onSettings: () => void;
}

export function Toolbar({
  project,
  building,
  running,
  onNew,
  onOpen,
  onHome,
  onBuild,
  onStop,
  onExport,
  onSettings,
}: Props) {
  const [exportOpen, setExportOpen] = useState(false);
  const [openMenu, setOpenMenu] = useState(false);
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  const barRef = useRef<HTMLDivElement>(null);

  // Close any open dropdown on outside click.
  useEffect(() => {
    function onDoc(e: MouseEvent) {
      if (barRef.current && !barRef.current.contains(e.target as Node)) {
        setExportOpen(false);
        setOpenMenu(false);
      }
    }
    document.addEventListener("mousedown", onDoc);
    return () => document.removeEventListener("mousedown", onDoc);
  }, []);

  async function toggleOpen() {
    if (!openMenu) setProjects(await listProjects());
    setOpenMenu((v) => !v);
    setExportOpen(false);
  }

  const hasProject = !!project;

  return (
    <div className="toolbar" ref={barRef}>
      <button
        className="tb-home"
        onClick={onHome}
        title="Back to projects"
      >
        Linux<b>Ricer</b>
      </button>
      <div className="sep" />
      <div className="group">
        <button className="tbtn" onClick={onNew} title="New project (Ctrl+N)">
          <IconNew /> New
        </button>

        <div className="split-btn">
          <button className="tbtn" onClick={toggleOpen} title="Open project (Ctrl+O)">
            <IconOpen /> Open <IconChevronDown size={12} />
          </button>
          {openMenu && (
            <div className="menu">
              {projects.length === 0 ? (
                <button disabled>No projects yet</button>
              ) : (
                projects.map((p) => (
                  <button
                    key={p.name}
                    onClick={() => {
                      onOpen(p);
                      setOpenMenu(false);
                    }}
                  >
                    {p.name} · {p.image}
                  </button>
                ))
              )}
            </div>
          )}
        </div>

        <button className="tbtn" disabled title="Saved automatically">
          <IconSave /> Save
        </button>

        <div className="split-btn">
          <button
            className="tbtn"
            disabled={!hasProject}
            onClick={() => {
              setExportOpen((v) => !v);
              setOpenMenu(false);
            }}
          >
            <IconExport /> Export <IconChevronDown size={12} />
          </button>
          {exportOpen && hasProject && (
            <div className="menu">
              <button onClick={() => { onExport("dotfiles"); setExportOpen(false); }}>
                Export Dotfiles
              </button>
              <button onClick={() => { onExport("template"); setExportOpen(false); }}>
                Export Yeast Template
              </button>
              <button onClick={() => { onExport("iso"); setExportOpen(false); }}>
                Export ISO…
              </button>
            </div>
          )}
        </div>
      </div>

      <div className="spacer" />

      <div className="group">
        <button
          className="tbtn accent"
          disabled={!hasProject || building || running}
          onClick={onBuild}
          title="Build — boot the VM (Ctrl+B)"
        >
          <IconBuild /> {building ? "Building…" : running ? "Running" : "Build"}
        </button>
        <button
          className="tbtn danger"
          disabled={!running && !building}
          onClick={onStop}
          title="Stop the VM"
        >
          <IconStop /> Stop
        </button>
        <div className="sep" />
        <button className="tbtn" onClick={onSettings} title="Settings (Ctrl+,)">
          <IconGear />
        </button>
      </div>
    </div>
  );
}
