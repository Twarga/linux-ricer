import { useEffect, useRef, useState } from "react";
// noVNC's package.json maps its main entry to core/rfb.js, so import the
// package root (the subpath is not exported).
import RFB from "@novnc/novnc";
import { startVncBridge, type ProjectSummary, type StatusInfo } from "../lib/bridge";
import { IconExpand } from "./Icons";

interface Props {
  project: ProjectSummary | null;
  building: boolean;
  buildStage: string;
  buildError: string | null;
  status: StatusInfo | null;
  // "host:port" of the VM's VNC display, or null when nothing is running.
  displayUrl: string | null;
}

type ConnState = "idle" | "connecting" | "connected" | "error";

export function PreviewPanel({
  project,
  building,
  buildStage,
  buildError,
  status,
  displayUrl,
}: Props) {
  const canvasRef = useRef<HTMLDivElement>(null);
  const rfbRef = useRef<RFB | null>(null);
  const [conn, setConn] = useState<ConnState>("idle");
  const [detail, setDetail] = useState<string>("");
  const [infoOpen, setInfoOpen] = useState(false);

  useEffect(() => {
    if (!displayUrl) {
      cleanup();
      setConn("idle");
      return;
    }

    let cancelled = false;
    setConn("connecting");
    setDetail(displayUrl);

    (async () => {
      try {
        const [host, portStr] = displayUrl.replace(/^vnc:\/\//, "").split(":");
        const port = parseInt(portStr ?? "5901", 10);
        const wsUrl = await startVncBridge(host, port);
        if (cancelled || !canvasRef.current) return;

        cleanup();
        const rfb = new RFB(canvasRef.current, wsUrl, {});
        rfb.scaleViewport = true;
        rfb.background = "#0a0e14";
        rfb.addEventListener("connect", () => !cancelled && setConn("connected"));
        rfb.addEventListener("disconnect", (e: any) => {
          if (cancelled) return;
          setConn((s) => (s === "connected" ? "idle" : "error"));
          if (e?.detail && !e.detail.clean) setDetail("connection lost");
        });
        rfbRef.current = rfb;
      } catch (err) {
        if (!cancelled) {
          setConn("error");
          setDetail(String(err));
        }
      }
    })();

    return () => {
      cancelled = true;
      cleanup();
    };
  }, [displayUrl]);

  function cleanup() {
    if (rfbRef.current) {
      try {
        rfbRef.current.disconnect();
      } catch {
        /* ignore */
      }
      rfbRef.current = null;
    }
  }

  function toggleFullscreen() {
    const el = canvasRef.current?.parentElement;
    if (!el) return;
    if (document.fullscreenElement) document.exitFullscreen();
    else el.requestFullscreen?.();
  }

  const connected = conn === "connected";

  return (
    <div className="pane-preview">
      <div className="panel-header">
        Desktop Preview
        <div className="hspacer" />
        <button onClick={toggleFullscreen} title="Fullscreen (F11)">
          <IconExpand size={15} />
        </button>
      </div>

      <div className="preview-body">
        {/* noVNC draws here; kept mounted so the ref stays stable. */}
        <div
          ref={canvasRef}
          className="vnc-canvas"
          style={{ display: connected ? "block" : "none" }}
        />

        {!connected && (
          <div className={`preview-state ${buildError ? "failed" : ""}`}>
            {buildError ? (
              <>
                <div className="title">⚠ Build failed</div>
                <div className="sub">{buildError}</div>
              </>
            ) : building || conn === "connecting" ? (
              <>
                <div className="spinner-ring" />
                <div className="stage">{buildStage || "Booting VM…"}</div>
                <div className="sub">
                  First boot pulls the base image — this can take a few minutes.
                </div>
              </>
            ) : conn === "error" ? (
              <>
                <div className="title" style={{ color: "var(--error)" }}>
                  Preview unavailable
                </div>
                <div className="sub">{detail}</div>
              </>
            ) : !project ? (
              <>
                <div className="logo">
                  Linux<b>Ricer</b>
                </div>
                <div className="sub">
                  Create a project to begin. We'll build a real VM, apply your
                  rice, and show the live desktop here.
                </div>
              </>
            ) : (
              <>
                <div className="logo">{project.name}</div>
                <div className="sub">
                  Describe your rice in chat, then press <b>Build</b> to boot the
                  desktop and see it live.
                </div>
              </>
            )}
          </div>
        )}
      </div>

      {project && (
        <div className="info-bar">
          <span>
            <span className="k">status </span>
            <span className="v">
              {status?.running ? "running" : building ? "building" : "idle"}
            </span>
          </span>
          {status?.vnc_url && (
            <span>
              <span className="k">display </span>
              <span className="v">{status.vnc_url}</span>
            </span>
          )}
          <span>
            <span className="k">vnc </span>
            <span className="v">
              {connected ? "connected" : conn === "connecting" ? "connecting" : "—"}
            </span>
          </span>
          <button
            className="link-btn"
            style={{ marginLeft: "auto" }}
            onClick={() => setInfoOpen((v) => !v)}
          >
            {infoOpen ? "less" : "more"}
          </button>
        </div>
      )}
    </div>
  );
}
