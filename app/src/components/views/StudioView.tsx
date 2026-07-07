import { ChatPanel } from "../ChatPanel";
import { PreviewPanel } from "../PreviewPanel";
import type { ProjectSummary, StatusInfo } from "../../lib/bridge";

interface Props {
  project: ProjectSummary;
  persona: string;
  building: boolean;
  buildStage: string;
  buildError: string | null;
  status: StatusInfo | null;
  displayUrl: string | null;
  onDisplayUrl: (url: string | null) => void;
  onProjectCreated: (name: string) => void;
  onAgentDone: () => void;
}

export function StudioView({
  project,
  persona,
  building,
  buildStage,
  buildError,
  status,
  displayUrl,
  onDisplayUrl,
  onProjectCreated,
  onAgentDone,
}: Props) {
  return (
    <div className="split">
      <ChatPanel
        project={project}
        persona={persona}
        onDisplayUrl={onDisplayUrl}
        onProjectCreated={onProjectCreated}
        onAgentDone={onAgentDone}
      />
      <PreviewPanel
        project={project}
        building={building}
        buildStage={buildStage}
        buildError={buildError}
        status={status}
        displayUrl={displayUrl}
      />
    </div>
  );
}
