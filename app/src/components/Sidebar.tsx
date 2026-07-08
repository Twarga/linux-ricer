import { IconHome, IconCode, IconMonitor, IconGear } from "./Icons";

export type View = "studio" | "vm" | "settings";

interface Props {
  active: View;
  onChange: (v: View) => void;
  onHome: () => void;
  vmRunning: boolean;
}

const NAV: { id: View; icon: typeof IconHome; label: string }[] = [
  { id: "studio", icon: IconCode, label: "Studio" },
  { id: "vm", icon: IconMonitor, label: "Virtual Machine" },
];

export function Sidebar({ active, onChange, onHome, vmRunning }: Props) {
  return (
    <nav className="sidebar">
      <button className="sb-btn sb-home" onClick={onHome} title="Launcher">
        <IconHome size={21} />
      </button>

      <div className="sb-sep" />

      {NAV.map((item) => (
        <button
          key={item.id}
          className={
            "sb-btn" +
            (active === item.id ? " active" : "") +
            (item.id === "vm" && vmRunning ? " has-dot" : "")
          }
          onClick={() => onChange(item.id)}
          title={item.label}
        >
          <item.icon size={20} />
        </button>
      ))}

      <div className="sb-spacer" />

      <button
        className={"sb-btn" + (active === "settings" ? " active" : "")}
        onClick={() => onChange("settings")}
        title="Settings"
      >
        <IconGear size={20} />
      </button>
    </nav>
  );
}
