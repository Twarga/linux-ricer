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
  const [modelOpen, setModelOpen] = useState(false);
  const taRef = useRef<HTMLTextAreaElement>(null);
  const dropRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    listModels()
      .then((ms) => {
        setModels(ms);
        if (ms.length > 0) setActiveModel(ms[0]);
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    function handler(e: MouseEvent) {
      if (dropRef.current && !dropRef.current.contains(e.target as Node)) {
        setModelOpen(false);
      }
    }
    document.addEventListener("mousedown", handler);
    return () => document.removeEventListener("mousedown", handler);
  }, []);

  useEffect(() => {
    if (taRef.current) {
      taRef.current.style.height = "auto";
      taRef.current.style.height =
        Math.min(taRef.current.scrollHeight, 140) + "px";
    }
  }, [value]);

  function onKey(e: React.KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      onSend();
    }
  }

  function pickModel(m: string) {
    setActiveModel(m);
    setModelOpen(false);
    persistModel(m).catch(() => {});
  }

  return (
    <div className="composer-v2">
      <div className="composer-top">
        <div className="composer-model" ref={dropRef}>
          <button
            className="composer-model-btn"
            onClick={() => setModelOpen((v) => !v)}
            title="Change model"
          >
            {activeModel || "model"}
            <IconChevronDown size={11} />
          </button>
          {modelOpen && models.length > 0 && (
            <div className="composer-model-menu">
              {models.map((m) => (
                <button
                  key={m}
                  className={m === activeModel ? "active" : ""}
                  onClick={() => pickModel(m)}
                >
                  {m}
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
      <div className="composer-input-row">
        <textarea
          ref={taRef}
          value={value}
          placeholder="Describe your desktop..."
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={onKey}
          disabled={disabled}
          rows={1}
        />
        <button
          className="composer-send"
          onClick={onSend}
          disabled={disabled || !value.trim()}
          title="Send (Enter)"
        >
          <IconSend size={16} />
        </button>
      </div>
    </div>
  );
}
