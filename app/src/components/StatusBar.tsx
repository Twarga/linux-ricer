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
      <span className={`dot ${yeastReady ? "green" : "red"}`} />
      <span>yeast</span>
      {project && (
        <>
          <span className="sep">·</span>
          <span>{project.image}</span>
          <span className="sep">·</span>
          <span>{project.desktop}</span>
        </>
      )}

      <div className="right">
        {ai && (
          <>
            <span>
              {ai.provider}/{ai.model}
            </span>
            <span className="sep">·</span>
            {ai.has_key ? (
              <span className="ok">AI ready</span>
            ) : (
              <span className="warn">no API key</span>
            )}
          </>
        )}
        {project ? (
          <>
            <span className="sep">·</span>
            <span>{project.name}</span>
            <span className="sep">·</span>
            {vmRunning ? (
              <span className="ok">VM running</span>
            ) : (
              <span>idle</span>
            )}
          </>
        ) : (
          <>
            <span className="sep">·</span>
            <span>no project</span>
          </>
        )}
      </div>
    </div>
  );
}
