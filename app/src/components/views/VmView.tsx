import { useEffect, useState } from "react";
import {
  restartProject,
  vmLogs,
  takeScreenshot,
  listSnapshots,
  createSnapshot,
  restoreSnapshot,
  type ProjectSummary,
  type StatusInfo,
} from "../../lib/bridge";
import { IconBuild, IconStop, IconRefresh, IconCamera } from "../Icons";

interface Props {
  project: ProjectSummary;
  status: StatusInfo | null;
  building: boolean;
  onBuild: () => void;
  onStop: () => void;
  onStatusChange: (s: StatusInfo) => void;
}

export function VmView({
  project,
  status,
  building,
  onBuild,
  onStop,
  onStatusChange,
}: Props) {
  const [logs, setLogs] = useState("");
  const [logsLoading, setLogsLoading] = useState(false);
  const [restarting, setRestarting] = useState(false);
  const [screenshotMsg, setScreenshotMsg] = useState("");
  const [snapshots, setSnapshots] = useState<string[]>([]);
  const [snapName, setSnapName] = useState("");
  const [snapBusy, setSnapBusy] = useState(false);

  const running = !!status?.running;

  async function handleRestart() {
    setRestarting(true);
    try {
      const s = await restartProject(project.name);
      onStatusChange(s);
    } catch {
      /* ignore */
    } finally {
      setRestarting(false);
    }
  }

  async function refreshLogs() {
    setLogsLoading(true);
    try {
      const text = await vmLogs(project.name);
      setLogs(text);
    } catch (e) {
      setLogs(`Error: ${e}`);
    } finally {
      setLogsLoading(false);
    }
  }

  async function handleScreenshot() {
    try {
      const path = await takeScreenshot(project.name);
      setScreenshotMsg(`Saved: ${path}`);
      setTimeout(() => setScreenshotMsg(""), 4000);
    } catch (e) {
      setScreenshotMsg(`Error: ${e}`);
    }
  }

  async function refreshSnapshots() {
    try {
      const raw = await listSnapshots(project.name);
      const parsed = JSON.parse(raw || "{}");
      const snaps = parsed?.snapshots;
      if (Array.isArray(snaps)) {
        setSnapshots(snaps.map((s: any) => s.name || s));
      } else {
        setSnapshots([]);
      }
    } catch {
      setSnapshots([]);
    }
  }

  async function handleCreateSnapshot() {
    if (!snapName.trim()) return;
    setSnapBusy(true);
    try {
      await createSnapshot(project.name, snapName.trim());
      setSnapName("");
      refreshSnapshots();
    } catch {
      /* ignore */
    } finally {
      setSnapBusy(false);
    }
  }

  async function handleRestore(name: string) {
    setSnapBusy(true);
    try {
      await restoreSnapshot(project.name, name);
    } catch {
      /* ignore */
    } finally {
      setSnapBusy(false);
    }
  }

  useEffect(() => {
    refreshLogs();
    refreshSnapshots();
  }, [project.name]);

  return (
    <div className="vm-view">
      <div className="vm-header">
        <h2>Virtual Machine</h2>
        <span className="vm-project-name">{project.name}</span>
      </div>

      <div className="vm-content">
        {/* Status card */}
        <div className="vm-card">
          <div className="vm-card-header">Status</div>
          <div className="vm-status-row">
            <span className={`dot ${running ? "green" : "amber"}`} />
            <span className="vm-status-label">
              {running ? "Running" : building || restarting ? "Starting..." : "Stopped"}
            </span>
          </div>
          <div className="vm-info-grid">
            <div className="vm-info-item">
              <span className="vm-info-label">Image</span>
              <span className="vm-info-value">{project.image}</span>
            </div>
            <div className="vm-info-item">
              <span className="vm-info-label">Desktop</span>
              <span className="vm-info-value">{project.desktop || "—"}</span>
            </div>
            {status?.vnc_host && status.vnc_port && (
              <div className="vm-info-item">
                <span className="vm-info-label">Display</span>
                <span className="vm-info-value">
                  {status.vnc_host}:{status.vnc_port}
                </span>
              </div>
            )}
            {status?.vnc_url && (
              <div className="vm-info-item">
                <span className="vm-info-label">VNC URL</span>
                <span className="vm-info-value">{status.vnc_url}</span>
              </div>
            )}
          </div>
        </div>

        {/* Controls card */}
        <div className="vm-card">
          <div className="vm-card-header">Controls</div>
          <div className="vm-controls">
            <button
              className="vm-btn vm-btn-start"
              disabled={running || building || restarting}
              onClick={onBuild}
            >
              <IconBuild size={14} /> Start
            </button>
            <button
              className="vm-btn vm-btn-stop"
              disabled={!running && !building}
              onClick={onStop}
            >
              <IconStop size={14} /> Stop
            </button>
            <button
              className="vm-btn"
              disabled={!running || restarting}
              onClick={handleRestart}
            >
              <IconRefresh size={14} /> {restarting ? "Restarting..." : "Restart"}
            </button>
            <button
              className="vm-btn"
              disabled={!running}
              onClick={handleScreenshot}
            >
              <IconCamera size={14} /> Screenshot
            </button>
          </div>
          {screenshotMsg && (
            <div className="vm-screenshot-msg">{screenshotMsg}</div>
          )}
        </div>

        {/* Snapshots card */}
        <div className="vm-card">
          <div className="vm-card-header">
            Snapshots
            <button
              className="vm-logs-refresh"
              onClick={refreshSnapshots}
              title="Refresh snapshots"
            >
              <IconRefresh size={13} />
            </button>
          </div>
          <div className="vm-snap-create">
            <input
              type="text"
              value={snapName}
              onChange={(e) => setSnapName(e.target.value)}
              placeholder="Snapshot name..."
              disabled={snapBusy}
            />
            <button
              className="btn-primary"
              disabled={!snapName.trim() || snapBusy}
              onClick={handleCreateSnapshot}
            >
              Create
            </button>
          </div>
          {snapshots.length === 0 ? (
            <div className="vm-snap-empty">No snapshots yet.</div>
          ) : (
            <div className="vm-snap-list">
              {snapshots.map((s) => (
                <div key={s} className="vm-snap-item">
                  <span>{s}</span>
                  <button
                    className="btn-secondary"
                    disabled={snapBusy}
                    onClick={() => handleRestore(s)}
                  >
                    Restore
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>

        {/* Logs card */}
        <div className="vm-card vm-logs-card">
          <div className="vm-card-header">
            Logs
            <button
              className="vm-logs-refresh"
              onClick={refreshLogs}
              disabled={logsLoading}
              title="Refresh logs"
            >
              <IconRefresh size={13} />
            </button>
          </div>
          <pre className="vm-logs">
            {logsLoading ? "Loading..." : logs || "No logs available."}
          </pre>
        </div>
      </div>
    </div>
  );
}
