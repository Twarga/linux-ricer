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
import {
  IconBuild,
  IconStop,
  IconRefresh,
  IconCamera,
  IconMonitor,
} from "../Icons";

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
  const [shotMsg, setShotMsg] = useState("");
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
      setLogs(await vmLogs(project.name));
    } catch (e) {
      setLogs(`Error: ${e}`);
    } finally {
      setLogsLoading(false);
    }
  }

  async function handleShot() {
    try {
      const path = await takeScreenshot(project.name);
      setShotMsg(`Saved → ${path}`);
      setTimeout(() => setShotMsg(""), 4000);
    } catch (e) {
      setShotMsg(`Error: ${e}`);
    }
  }

  async function refreshSnaps() {
    try {
      const raw = await listSnapshots(project.name);
      const parsed = JSON.parse(raw || "{}");
      const s = parsed?.snapshots;
      setSnapshots(Array.isArray(s) ? s.map((x: any) => x.name || x) : []);
    } catch {
      setSnapshots([]);
    }
  }

  async function createSnap() {
    if (!snapName.trim()) return;
    setSnapBusy(true);
    try {
      await createSnapshot(project.name, snapName.trim());
      setSnapName("");
      refreshSnaps();
    } catch {
      /* ignore */
    } finally {
      setSnapBusy(false);
    }
  }

  async function restoreSnap(name: string) {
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
    refreshSnaps();
  }, [project.name]);

  return (
    <div className="vm">
      <div className="vm-inner">
        <div className="vm-title">
          <h1>Virtual Machine</h1>
          <span className="name">{project.name}</span>
        </div>

        {/* Status */}
        <div className="card">
          <div className="card-head">
            <IconMonitor size={13} /> Status
          </div>
          <div className="vm-status">
            <span className={`dot ${running ? "green pulse" : "amber"}`} />
            <span className="label">
              {running
                ? "Running"
                : building || restarting
                  ? "Starting…"
                  : "Stopped"}
            </span>
          </div>
          <div className="info-grid">
            <div className="info-cell">
              <span className="lbl">Image</span>
              <span className="val">{project.image}</span>
            </div>
            <div className="info-cell">
              <span className="lbl">Desktop</span>
              <span className="val">{project.desktop || "—"}</span>
            </div>
            {status?.vnc_host && status.vnc_port && (
              <div className="info-cell">
                <span className="lbl">Display</span>
                <span className="val">
                  {status.vnc_host}:{status.vnc_port}
                </span>
              </div>
            )}
            {status?.vnc_url && (
              <div className="info-cell">
                <span className="lbl">VNC URL</span>
                <span className="val">{status.vnc_url}</span>
              </div>
            )}
          </div>
        </div>

        {/* Controls */}
        <div className="card">
          <div className="card-head">Controls</div>
          <div className="control-row">
            <button
              className="btn btn-primary"
              disabled={running || building || restarting}
              onClick={onBuild}
            >
              <IconBuild size={14} /> Start
            </button>
            <button
              className="btn btn-ghost btn-danger"
              disabled={!running && !building}
              onClick={onStop}
            >
              <IconStop size={14} /> Stop
            </button>
            <button
              className="btn btn-ghost"
              disabled={!running || restarting}
              onClick={handleRestart}
            >
              <IconRefresh size={14} /> {restarting ? "Restarting…" : "Restart"}
            </button>
            <button className="btn btn-ghost" disabled={!running} onClick={handleShot}>
              <IconCamera size={14} /> Screenshot
            </button>
          </div>
          {shotMsg && <div className="vm-msg">{shotMsg}</div>}
        </div>

        {/* Snapshots */}
        <div className="card">
          <div className="card-head">
            Snapshots
            <button className="icon-btn" onClick={refreshSnaps} title="Refresh">
              <IconRefresh size={13} />
            </button>
          </div>
          <div className="snap-create">
            <input
              type="text"
              value={snapName}
              onChange={(e) => setSnapName(e.target.value)}
              placeholder="Snapshot name…"
              disabled={snapBusy}
            />
            <button
              className="btn btn-primary"
              disabled={!snapName.trim() || snapBusy}
              onClick={createSnap}
            >
              Create
            </button>
          </div>
          {snapshots.length === 0 ? (
            <div className="snap-empty">No snapshots yet.</div>
          ) : (
            <div className="snap-list">
              {snapshots.map((s) => (
                <div key={s} className="snap-item">
                  <span>{s}</span>
                  <button
                    className="btn btn-ghost"
                    style={{ height: 28, padding: "0 12px" }}
                    disabled={snapBusy}
                    onClick={() => restoreSnap(s)}
                  >
                    Restore
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>

        {/* Logs */}
        <div className="card">
          <div className="card-head">
            Logs
            <button
              className="icon-btn"
              onClick={refreshLogs}
              disabled={logsLoading}
              title="Refresh"
            >
              <IconRefresh size={13} />
            </button>
          </div>
          <pre className="logs">
            {logsLoading ? "Loading…" : logs || "No logs available."}
          </pre>
        </div>
      </div>
    </div>
  );
}
