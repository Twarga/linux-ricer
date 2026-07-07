import { useEffect, useState } from "react";
import { aiStatus, type AiStatus } from "./lib/bridge";
import { ChatPanel } from "./components/ChatPanel";
import { PreviewPanel } from "./components/PreviewPanel";
import { SettingsDialog } from "./components/SettingsDialog";

export function App() {
  const [status, setStatus] = useState<AiStatus | null>(null);
  const [displayUrl, setDisplayUrl] = useState<string | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);

  function refreshStatus() {
    aiStatus().then(setStatus).catch(() => setStatus(null));
  }

  useEffect(() => {
    refreshStatus();
  }, []);

  return (
    <div className="app">
      <div className="toolbar">
        <div className="logo">
          Linux<b>Ricer</b>
        </div>
        <div className="spacer" />
        <div
          className="status"
          onClick={() => setSettingsOpen(true)}
          title="Open settings"
        >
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
        <button
          className="gear-btn"
          onClick={() => setSettingsOpen(true)}
          title="Settings"
        >
          &#9881;
        </button>
      </div>
      <div className="split">
        <ChatPanel onDisplayUrl={setDisplayUrl} onAgentDone={refreshStatus} />
        <PreviewPanel displayUrl={displayUrl} />
      </div>
      <SettingsDialog
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        onSaved={refreshStatus}
      />
    </div>
  );
}
