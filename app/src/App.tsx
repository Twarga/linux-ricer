import { useCallback, useEffect, useRef, useState } from "react";
import {
  aiStatus,
  projectStatus,
  buildProject,
  stopProject,
  listProjects,
  type AiStatus,
  type ProjectSummary,
  type StatusInfo,
} from "./lib/bridge";
import { Sidebar, type View } from "./components/Sidebar";
import { StatusBar } from "./components/StatusBar";
import { StudioView } from "./components/views/StudioView";
import { VmView } from "./components/views/VmView";
import { SettingsView } from "./components/views/SettingsView";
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

  const [view, setView] = useState<View>("studio");
  const [newOpen, setNewOpen] = useState(false);
  const [startKey, setStartKey] = useState(0);
  const [persona, setPersona] = useState("");
  // When true, we're on the launcher but showing a full-screen settings page.
  const [launcherSettings, setLauncherSettings] = useState(false);

  const refreshAi = useCallback(() => {
    aiStatus().then(setAi).catch(() => setAi(null));
  }, []);

  useEffect(() => {
    refreshAi();
  }, [refreshAi]);

  useEffect(() => {
    document.title = project ? `Linux Ricer — ${project.name}` : "Linux Ricer";
  }, [project]);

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
        /* transient */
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
    setView("studio");
  }

  async function handleBuild() {
    if (!project || building) return;
    setBuilding(true);
    setBuildError(null);
    setBuildStage("Booting VM…");
    try {
      const s = await buildProject(project.name);
      setStatus(s);
      if (s.vnc_host && s.vnc_port) setDisplayUrl(`${s.vnc_host}:${s.vnc_port}`);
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

  // ── Launcher (no project open) ───────────────────────────────
  if (!project) {
    if (launcherSettings) {
      return (
        <div className="app">
          <div className="shell">
            <Sidebar
              active="settings"
              onChange={(v) => v !== "settings" && setLauncherSettings(false)}
              onHome={() => setLauncherSettings(false)}
              vmRunning={false}
            />
            <div className="view-region">
              <div className="view-body">
                <SettingsView
                  onSaved={refreshAi}
                  persona={persona}
                  onPersonaChange={setPersona}
                />
              </div>
            </div>
          </div>
        </div>
      );
    }
    return (
      <div className="app">
        <StartPage
          ai={ai}
          reloadKey={startKey}
          onNew={() => setNewOpen(true)}
          onOpen={selectProject}
          onSettings={() => setLauncherSettings(true)}
        />
        <NewProjectDialog
          open={newOpen}
          onClose={() => setNewOpen(false)}
          onCreated={selectProject}
        />
      </div>
    );
  }

  // ── Studio shell (project open) ──────────────────────────────
  return (
    <div className="app">
      <div className="shell">
        <Sidebar
          active={view}
          onChange={setView}
          onHome={closeProject}
          vmRunning={!!status?.running}
        />
        <div className="view-region">
          <div className="view-body">
            {view === "studio" && (
              <StudioView
                project={project}
                persona={persona}
                building={building}
                buildStage={buildStage}
                buildError={buildError}
                status={status}
                displayUrl={displayUrl}
                onDisplayUrl={setDisplayUrl}
                onProjectCreated={async (name) => {
                  const ps = await listProjects();
                  const found = ps.find((p) => p.name === name);
                  if (found) selectProject(found);
                }}
                onAgentDone={refreshAi}
              />
            )}
            {view === "vm" && (
              <VmView
                project={project}
                status={status}
                building={building}
                onBuild={handleBuild}
                onStop={handleStop}
                onStatusChange={setStatus}
              />
            )}
            {view === "settings" && (
              <SettingsView
                onSaved={refreshAi}
                persona={persona}
                onPersonaChange={setPersona}
              />
            )}
          </div>
          <StatusBar project={project} status={status} ai={ai} yeastReady={true} />
        </div>
      </div>

      <NewProjectDialog
        open={newOpen}
        onClose={() => setNewOpen(false)}
        onCreated={selectProject}
      />
    </div>
  );
}
