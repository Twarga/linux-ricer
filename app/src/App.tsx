import { useEffect, useState } from "react";
import { aiStatus, type AiStatus } from "./lib/bridge";
import { ChatPanel } from "./components/ChatPanel";
import { PreviewPanel } from "./components/PreviewPanel";

export function App() {
  const [status, setStatus] = useState<AiStatus | null>(null);
  const [displayUrl, setDisplayUrl] = useState<string | null>(null);

  useEffect(() => {
    aiStatus().then(setStatus).catch(() => setStatus(null));
  }, []);

  return (
    <div className="app">
      <div className="toolbar">
        <div className="logo">
          Linux<b>Ricer</b>
        </div>
        <div className="spacer" />
        <div className="status">
          {status ? (
            <>
              {status.provider} · {status.model} ·{" "}
              {status.has_key ? (
                <span className="ok">ready</span>
              ) : (
                <span className="warn">no API key</span>
              )}
            </>
          ) : (
            <span className="warn">settings unavailable</span>
          )}
        </div>
      </div>
      <div className="split">
        <ChatPanel onDisplayUrl={setDisplayUrl} />
        <PreviewPanel displayUrl={displayUrl} />
      </div>
    </div>
  );
}
