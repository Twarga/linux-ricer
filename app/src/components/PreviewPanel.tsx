import { useEffect, useRef, useState } from "react";
// noVNC's package.json maps its main entry to core/rfb.js, so import the
// package root (the subpath is not exported).
import RFB from "@novnc/novnc";
import { startVncBridge } from "../lib/bridge";

interface Props {
  // "host:port" of the VM's VNC display, or null when nothing is running.
  displayUrl: string | null;
}

type ConnState = "idle" | "connecting" | "connected" | "error";

export function PreviewPanel({ displayUrl }: Props) {
  const canvasRef = useRef<HTMLDivElement>(null);
  const rfbRef = useRef<RFB | null>(null);
  const [state, setState] = useState<ConnState>("idle");
  const [detail, setDetail] = useState<string>("");

  useEffect(() => {
    if (!displayUrl) {
      cleanup();
      setState("idle");
      return;
    }

    let cancelled = false;
    setState("connecting");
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
        rfb.background = "#0a0f0a";
        rfb.addEventListener("connect", () => !cancelled && setState("connected"));
        rfb.addEventListener("disconnect", (e: any) => {
          if (cancelled) return;
          // A clean disconnect after connect is normal (VM shut down);
          // a failure before connect is an error worth surfacing.
          setState((s) => (s === "connected" ? "idle" : "error"));
          if (e?.detail && !e.detail.clean) setDetail("connection lost");
        });
        rfbRef.current = rfb;
      } catch (err) {
        if (!cancelled) {
          setState("error");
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

  return (
    <div className="preview">
      {/* noVNC draws into this element. Kept mounted so the ref is stable. */}
      <div
        ref={canvasRef}
        className="vnc-canvas"
        style={{ display: state === "connected" ? "block" : "none" }}
      />
      {state !== "connected" && (
        <div className="preview-overlay">
          {state === "idle" && (
            <>
              <div className="ph-title">Live preview</div>
              <div>The desktop appears here once you build a rice and it boots.</div>
            </>
          )}
          {state === "connecting" && (
            <>
              <div className="ph-title">
                <span className="spinner" /> Connecting to desktop…
              </div>
              <div>
                <code>{detail}</code>
              </div>
            </>
          )}
          {state === "error" && (
            <>
              <div className="ph-title" style={{ color: "var(--error)" }}>
                Preview unavailable
              </div>
              <div>{detail}</div>
              <div style={{ fontSize: 12 }}>
                Is the VM running with VNC enabled on this host?
              </div>
            </>
          )}
        </div>
      )}
    </div>
  );
}
