// Feather-style stroke icons (2px), inline so there's no icon dependency.
// Each takes an optional size; stroke inherits currentColor.

interface P {
  size?: number;
}

function svg(size: number, children: React.ReactNode) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {children}
    </svg>
  );
}

export const IconNew = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <path d="M12 5v14M5 12h14" />
    </>
  ));

export const IconOpen = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
    </>
  ));

export const IconSave = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z" />
      <path d="M17 21v-8H7v8M7 3v5h8" />
    </>
  ));

export const IconExport = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
      <path d="M7 10l5 5 5-5M12 15V3" />
    </>
  ));

export const IconBuild = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <polygon points="5 3 19 12 5 21 5 3" />
    </>
  ));

export const IconStop = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <rect x="6" y="6" width="12" height="12" rx="1" />
    </>
  ));

export const IconChevronDown = ({ size = 14 }: P) =>
  svg(size, <polyline points="6 9 12 15 18 9" />);

export const IconGear = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <circle cx="12" cy="12" r="3" />
      <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
    </>
  ));

export const IconExpand = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7" />
    </>
  ));

export const IconCamera = ({ size = 14 }: P) =>
  svg(size, (
    <>
      <path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z" />
      <circle cx="12" cy="13" r="4" />
    </>
  ));

export const IconHome = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <path d="M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
      <polyline points="9 22 9 12 15 12 15 22" />
    </>
  ));

export const IconMonitor = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <rect x="2" y="3" width="20" height="14" rx="2" ry="2" />
      <line x1="8" y1="21" x2="16" y2="21" />
      <line x1="12" y1="17" x2="12" y2="21" />
    </>
  ));

export const IconTerminal = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <polyline points="4 17 10 11 4 5" />
      <line x1="12" y1="19" x2="20" y2="19" />
    </>
  ));

export const IconRefresh = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <polyline points="23 4 23 10 17 10" />
      <path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10" />
    </>
  ));

export const IconCode = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <polyline points="16 18 22 12 16 6" />
      <polyline points="8 6 2 12 8 18" />
    </>
  ));

export const IconSend = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <line x1="22" y1="2" x2="11" y2="13" />
      <polygon points="22 2 15 22 11 13 2 9 22 2" />
    </>
  ));

export const IconSparkle = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <path d="M12 3l1.6 5.4L19 10l-5.4 1.6L12 17l-1.6-5.4L5 10l5.4-1.6z" />
    </>
  ));

export const IconCheck = ({ size = 16 }: P) =>
  svg(size, <polyline points="20 6 9 17 4 12" />);

export const IconX = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <line x1="18" y1="6" x2="6" y2="18" />
      <line x1="6" y1="6" x2="18" y2="18" />
    </>
  ));

export const IconChevronRight = ({ size = 16 }: P) =>
  svg(size, <polyline points="9 18 15 12 9 6" />);

export const IconLayers = ({ size = 16 }: P) =>
  svg(size, (
    <>
      <polygon points="12 2 2 7 12 12 22 7 12 2" />
      <polyline points="2 17 12 22 22 17" />
      <polyline points="2 12 12 17 22 12" />
    </>
  ));
