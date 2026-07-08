import type { ProjectSummary, StatusInfo, AiStatus } from "../lib/bridge";

interface Props {
  project: ProjectSummary | null;
  status: StatusInfo | null;
  ai: AiStatus | null;
  yeastReady: boolean;
}

export function StatusBar({ project, status, ai, yeastReady }: Props) {
  const vmRunning = !!status?.running;

  return (
    <div className="statusbar">
      <span className="sb-item">
        <span className={`dot ${yeastReady ? "green" : "red"}`} />
        yeast
      </span>
      {project && (
        <>
          <span className="sep">·</span>
          <span className="sb-item">{project.image}</span>
          {project.desktop && (
            <>
              <span className="sep">·</span>
              <span className="sb-item">{project.desktop}</span>
            </>
          )}
        </>
      )}

      <div className="right">
        {ai && (
          <>
            <span className="sb-item">
              {ai.provider} · {ai.model}
            </span>
            <span className="sep">·</span>
            {ai.has_key ? (
              <span className="ok">AI ready</span>
            ) : (
              <span className="warn">no API key</span>
            )}
          </>
        )}
        {project && (
          <>
            <span className="sep">·</span>
            <span className="sb-item">
              <span className={`dot ${vmRunning ? "green" : "amber"}`} />
              {vmRunning ? "VM running" : "idle"}
            </span>
          </>
        )}
      </div>
    </div>
  );
}
