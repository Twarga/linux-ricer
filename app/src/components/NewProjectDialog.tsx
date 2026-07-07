import { useEffect, useState } from "react";
import {
  listImages,
  createProject,
  type ImageInfo,
  type ProjectSummary,
} from "../lib/bridge";
import { IconChevronDown } from "./Icons";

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
    // Reset to defaults each time the dialog opens.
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
          <button className="x" onClick={onClose}>
            ×
          </button>
        </div>

        <div className="dialog-body">
          <label className="field">
            <span>Project Name</span>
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
            <span>Base Image</span>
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
            <span>Desktop Session</span>
            <div className="radio-row">
              {DESKTOPS.map((d) => (
                <div
                  key={d.id}
                  className={`radio-card ${desktop === d.id ? "on" : ""}`}
                  onClick={() => setDesktop(d.id)}
                >
                  <span className="name">{d.name}</span>
                  <span className="desc">{d.desc}</span>
                </div>
              ))}
            </div>
          </div>

          <button
            className="disclosure"
            onClick={() => setAdvanced((v) => !v)}
            style={{ transform: advanced ? "none" : "none" }}
          >
            <span style={{ display: "inline-flex", transform: advanced ? "rotate(0deg)" : "rotate(-90deg)" }}>
              <IconChevronDown size={13} />
            </span>
            Advanced
          </button>

          {advanced && (
            <>
              <div className="grid2">
                <label className="field mono">
                  <span>RAM (MB)</span>
                  <input
                    type="number"
                    value={memory}
                    min={512}
                    step={512}
                    onChange={(e) => setMemory(Number(e.target.value))}
                  />
                </label>
                <label className="field mono">
                  <span>CPU Cores</span>
                  <input
                    type="number"
                    value={cpus}
                    min={1}
                    max={16}
                    onChange={(e) => setCpus(Number(e.target.value))}
                  />
                </label>
                <label className="field mono">
                  <span>Disk Size</span>
                  <input
                    type="text"
                    value={disk}
                    onChange={(e) => setDisk(e.target.value)}
                  />
                </label>
                <label className="field mono">
                  <span>VNC Port</span>
                  <input
                    type="number"
                    value={vncPort}
                    min={1024}
                    max={65535}
                    onChange={(e) => setVncPort(Number(e.target.value))}
                  />
                </label>
              </div>
            </>
          )}

          {error && <div className="dialog-error">{error}</div>}
        </div>

        <div className="dialog-actions">
          <button className="btn-secondary" onClick={onClose} disabled={creating}>
            Cancel
          </button>
          <button className="btn-primary" onClick={handleCreate} disabled={creating}>
            {creating ? "Creating…" : "Create"}
          </button>
        </div>
      </div>
    </div>
  );
}
