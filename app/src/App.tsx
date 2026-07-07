import { useCallback, useEffect, useRef, useState } from "react";
import {
  aiStatus,
  projectStatus,
  buildProject,
  stopProject,
  exportProject,
  listProjects,
  type AiStatus,
  type ProjectSummary,
  type StatusInfo,
} from "./lib/bridge";
import { Toolbar } from "./components/Toolbar";
import { StatusBar } from "./components/StatusBar";
import { ChatPanel } from "./components/ChatPanel";
import { PreviewPanel } from "./components/PreviewPanel";
import { SettingsDialog } from "./components/SettingsDialog";
import { NewProjectDialog } from "./components/NewProjectDialog";
import { StartPage } from "./components/StartPage";

export function App() {
  const [ai, setAi] = useState<AiStatus | null>(null);
  const [project, setProject] = useState<ProjectSummary | null>(null);
  const [status, setStatus] = useState<StatusInfo | null>(null);
  const [displayUrl, setDisplayUrl] = useState<string | null>(null);

  const [building, setBuilding] = useState(false);
  const [buildStage, setBuildStage] = useState("");
  const [buildError, setBuildError] = useState<string | null>(null);

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [newOpen, setNewOpen] = useState(false);
  // Bumped to make the start page re-list projects (e.g. after delete).
  const [startKey, setStartKey] = useState(0);

  const refreshAi = useCallback(() => {
    aiStatus().then(setAi).catch(() => setAi(null));
  }, []);

  useEffect(() => {
    refreshAi();
    // Start on the launcher page — the user picks New or Open explicitly.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Keep the window title in sync with the active project.
  useEffect(() => {
    document.title = project ? `Linux Ricer — ${project.name}` : "Linux Ricer";
  }, [project]);

  // Poll VM status while a project is open, so the status bar and preview
  // reflect reality even if the VM changes outside our control.
  const pollRef = useRef<number | null>(null);
  useEffect(() => {
    if (!project) return;
    let alive = true;
    const tick = async () => {
      try {
        const s = await projectStatus(project.name);
        if (!alive) return;
        setStatus(s);
        if (s.running && s.vnc_host && s.vnc_port) {
          setDisplayUrl(`${s.vnc_host}:${s.vnc_port}`);
        } else if (!s.running) {
          setDisplayUrl(null);
        }
      } catch {
        /* transient — ignore */
      }
    };
    tick();
    pollRef.current = window.setInterval(tick, 4000);
    return () => {
      alive = false;
      if (pollRef.current) window.clearInterval(pollRef.current);
    };
  }, [project]);

  function selectProject(p: ProjectSummary) {
    setProject(p);
    setStatus(null);
    setDisplayUrl(null);
    setBuildError(null);
  }

  async function handleBuild() {
    if (!project || building) return;
    setBuilding(true);
    setBuildError(null);
    setBuildStage("Booting VM…");
    try {
      const s = await buildProject(project.name);
      setStatus(s);
      if (s.vnc_host && s.vnc_port) {
        setDisplayUrl(`${s.vnc_host}:${s.vnc_port}`);
      }
    } catch (e) {
      setBuildError(String(e));
    } finally {
      setBuilding(false);
      setBuildStage("");
    }
  }

  async function handleStop() {
    if (!project) return;
    try {
      await stopProject(project.name);
    } catch {
      /* ignore */
    }
    setDisplayUrl(null);
    setStatus((s) => (s ? { ...s, running: false } : s));
  }

  async function handleExport(format: string) {
    if (!project) return;
    try {
      await exportProject(project.name, format);
    } catch (e) {
      // Surface as an alert for now; the build-log panel comes later.
      alert(`Export ${format} failed:\n${e}`);
    }
  }

  // Return to the launcher. Stop any running VM first so we don't leak it.
  async function closeProject() {
    if (project && status?.running) {
      try {
        await stopProject(project.name);
      } catch {
        /* ignore */
      }
    }
    setProject(null);
    setStatus(null);
    setDisplayUrl(null);
    setBuildError(null);
    setStartKey((k) => k + 1);
  }

  // ── Launcher: no project open ──────────────────────────────────
  if (!project) {
    return (
      <div className="app">
        <StartPage
          ai={ai}
          reloadKey={startKey}
          onNew={() => setNewOpen(true)}
          onOpen={selectProject}
          onSettings={() => setSettingsOpen(true)}
        />
        <NewProjectDialog
          open={newOpen}
          onClose={() => setNewOpen(false)}
          onCreated={selectProject}
        />
        <SettingsDialog
          open={settingsOpen}
          onClose={() => setSettingsOpen(false)}
          onSaved={refreshAi}
        />
      </div>
    );
  }

  // ── Studio: a project is open ──────────────────────────────────
  return (
    <div className="app">
      <Toolbar
        project={project}
        building={building}
        running={!!status?.running}
        onNew={() => setNewOpen(true)}
        onOpen={selectProject}
        onHome={closeProject}
        onBuild={handleBuild}
        onStop={handleStop}
        onExport={handleExport}
        onSettings={() => setSettingsOpen(true)}
      />

      <div className="split">
        <ChatPanel
          project={project}
          onDisplayUrl={setDisplayUrl}
          onProjectCreated={async (name) => {
            // The AI created a project mid-chat; adopt it as active.
            const ps = await listProjects();
            const found = ps.find((p) => p.name === name);
            if (found) selectProject(found);
          }}
          onAgentDone={refreshAi}
        />
        <PreviewPanel
          project={project}
          building={building}
          buildStage={buildStage}
          buildError={buildError}
          status={status}
          displayUrl={displayUrl}
        />
      </div>

      <StatusBar project={project} status={status} ai={ai} yeastReady={true} />

      <NewProjectDialog
        open={newOpen}
        onClose={() => setNewOpen(false)}
        onCreated={selectProject}
      />
      <SettingsDialog
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        onSaved={refreshAi}
      />
    </div>
  );
}
