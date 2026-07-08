import { useEffect, useRef, useState } from "react";
import { listModels, setModel as persistModel } from "../../lib/bridge";
import { IconSend, IconChevronDown } from "../Icons";

interface Props {
  value: string;
  onChange: (v: string) => void;
  onSend: () => void;
  disabled: boolean;
}

export function Composer({ value, onChange, onSend, disabled }: Props) {
  const [models, setModels] = useState<string[]>([]);
  const [activeModel, setActiveModel] = useState("");
  const [menuOpen, setMenuOpen] = useState(false);
  const taRef = useRef<HTMLTextAreaElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    listModels()
      .then((ms) => {
        setModels(ms);
        if (ms.length > 0) setActiveModel(ms[0]);
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    function onDoc(e: MouseEvent) {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setMenuOpen(false);
      }
    }
    document.addEventListener("mousedown", onDoc);
    return () => document.removeEventListener("mousedown", onDoc);
  }, []);

  useEffect(() => {
    const ta = taRef.current;
    if (ta) {
      ta.style.height = "auto";
      ta.style.height = Math.min(ta.scrollHeight, 160) + "px";
    }
  }, [value]);

  function onKey(e: React.KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      onSend();
    }
  }

  function pick(m: string) {
    setActiveModel(m);
    setMenuOpen(false);
    persistModel(m).catch(() => {});
  }

  return (
    <div className="composer">
      <div className="composer-box">
        <textarea
          ref={taRef}
          value={value}
          placeholder="Describe your desktop…"
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={onKey}
          disabled={disabled}
          rows={1}
        />
        <div className="composer-bar">
          <div className="model-select" ref={menuRef}>
            <button
              className="model-btn"
              onClick={() => setMenuOpen((v) => !v)}
              title="Model"
            >
              {activeModel || "model"}
              <IconChevronDown size={11} />
            </button>
            {menuOpen && models.length > 0 && (
              <div className="model-menu">
                {models.map((m) => (
                  <button
                    key={m}
                    className={m === activeModel ? "active" : ""}
                    onClick={() => pick(m)}
                  >
                    {m}
                  </button>
                ))}
              </div>
            )}
          </div>

          <span className="composer-hint">
            <kbd>↵</kbd> send · <kbd>⇧↵</kbd> newline
          </span>

          <div className="hspacer" />

          <button
            className="composer-send"
            onClick={onSend}
            disabled={disabled || !value.trim()}
            title="Send"
          >
            <IconSend size={15} />
          </button>
        </div>
      </div>
    </div>
  );
}
