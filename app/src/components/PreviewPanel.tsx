interface Props {
  displayUrl: string | null;
}

// Milestone 1: a placeholder. Milestone 2 replaces the body with a live
// noVNC canvas connected through the Rust WebSocket->TCP bridge.
export function PreviewPanel({ displayUrl }: Props) {
  return (
    <div className="preview">
      {displayUrl ? (
        <>
          <div className="ph-title">Desktop is booting…</div>
          <div>
            Live preview connects here — <code>{displayUrl}</code>
          </div>
        </>
      ) : (
        <>
          <div className="ph-title">Live preview</div>
          <div>
            The desktop appears here once you build a rice and it boots.
          </div>
        </>
      )}
    </div>
  );
}
