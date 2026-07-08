import { useEffect, useState } from "react";
import {
  listImages,
  createProject,
  type ImageInfo,
  type ProjectSummary,
} from "../lib/bridge";
import { IconChevronDown, IconX } from "./Icons";

interface Props {
  open: boolean;
  onClose: () => void;
  onCreated: (p: ProjectSummary) => void;
}

const DESKTOPS = [
  { id: "i3", name: "i3", desc: "X11 tiling WM" },
  { id: "sway", name: "Sway", desc: "Wayland compositor" },
];

export function NewProjectDialog({ open, onClose, onCreated }: Props) {
  const [images, setImages] = useState<ImageInfo[]>([]);
  const [name, setName] = useState("");
  const [image, setImage] = useState("debian-12");
  const [desktop, setDesktop] = useState("i3");
  const [advanced, setAdvanced] = useState(false);
  const [memory, setMemory] = useState(4096);
  const [cpus, setCpus] = useState(2);
  const [disk, setDisk] = useState("20G");
  const [vncPort, setVncPort] = useState(5901);
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!open) return;
    setName("");
    setImage("debian-12");
    setDesktop("i3");
    setAdvanced(false);
    setMemory(4096);
    setCpus(2);
    setDisk("20G");
    setVncPort(5901);
    setError("");
    setCreating(false);
    listImages().then(setImages).catch(() => setImages([]));
  }, [open]);

  const selectedImage = images.find((i) => i.id === image);

  async function handleCreate() {
    const trimmed = name.trim();
    if (!trimmed) {
      setError("Please enter a project name.");
      return;
    }
    setCreating(true);
    setError("");
    try {
      const p = await createProject({
        name: trimmed,
        image,
        desktop,
        memory_mb: memory,
        cpus,
        disk_size: disk,
        vnc_port: vncPort,
      });
      onCreated(p);
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setCreating(false);
    }
  }

  if (!open) return null;

  return (
    <div className="overlay" onClick={onClose}>
      <div className="dialog" onClick={(e) => e.stopPropagation()}>
        <div className="dialog-head">
          <h2>New Rice Project</h2>
          <button className="icon-btn" onClick={onClose}>
            <IconX size={16} />
          </button>
        </div>

        <div className="dialog-body">
          <label className="field">
            <span className="lbl">Project Name</span>
            <input
              type="text"
              value={name}
              autoFocus
              placeholder="TwargaOS"
              onChange={(e) => setName(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && handleCreate()}
            />
          </label>

          <label className="field">
            <span className="lbl">Base Image</span>
            <select value={image} onChange={(e) => setImage(e.target.value)}>
              {images.map((i) => (
                <option key={i.id} value={i.id}>
                  {i.label}
                </option>
              ))}
            </select>
            {selectedImage && <span className="hint">{selectedImage.description}</span>}
          </label>

          <div className="field">
            <span className="lbl">Desktop Session</span>
            <div className="radio-cards">
              {DESKTOPS.map((d) => (
                <button
                  key={d.id}
                  className={"radio-card" + (desktop === d.id ? " sel" : "")}
                  onClick={() => setDesktop(d.id)}
                >
                  <div className="rc-name">{d.name}</div>
                  <div className="rc-desc">{d.desc}</div>
                </button>
              ))}
            </div>
          </div>

          <button className="disclosure" onClick={() => setAdvanced((v) => !v)}>
            <span
              style={{
                display: "inline-flex",
                transform: advanced ? "rotate(0deg)" : "rotate(-90deg)",
                transition: "transform 200ms",
              }}
            >
              <IconChevronDown size={13} />
            </span>
            Advanced options
          </button>

          {advanced && (
            <div className="field-grid">
              <label className="field">
                <span className="lbl">RAM (MB)</span>
                <input
                  type="number"
                  value={memory}
                  min={512}
                  step={512}
                  onChange={(e) => setMemory(Number(e.target.value))}
                />
              </label>
              <label className="field">
                <span className="lbl">CPU Cores</span>
                <input
                  type="number"
                  value={cpus}
                  min={1}
                  max={16}
                  onChange={(e) => setCpus(Number(e.target.value))}
                />
              </label>
              <label className="field">
                <span className="lbl">Disk Size</span>
                <input type="text" value={disk} onChange={(e) => setDisk(e.target.value)} />
              </label>
              <label className="field">
                <span className="lbl">VNC Port</span>
                <input
                  type="number"
                  value={vncPort}
                  min={1024}
                  max={65535}
                  onChange={(e) => setVncPort(Number(e.target.value))}
                />
              </label>
            </div>
          )}

          {error && <div className="form-err">{error}</div>}
        </div>

        <div className="dialog-actions">
          <button className="btn btn-ghost" onClick={onClose} disabled={creating}>
            Cancel
          </button>
          <button className="btn btn-primary" onClick={handleCreate} disabled={creating}>
            {creating ? "Creating…" : "Create Project"}
          </button>
        </div>
      </div>
    </div>
  );
}
