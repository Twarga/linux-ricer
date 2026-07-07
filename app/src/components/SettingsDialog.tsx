import { useEffect, useState } from "react";
import {
  listProviders,
  getSettings,
  saveSettings,
  setApiKey,
  aiStatus,
  type ProviderInfo,
  type AppSettings,
} from "../lib/bridge";

interface Props {
  open: boolean;
  onClose: () => void;
  onSaved: () => void;
}

export function SettingsDialog({ open, onClose, onSaved }: Props) {
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [provider, setProvider] = useState("openai");
  const [model, setModel] = useState("");
  const [baseUrl, setBaseUrl] = useState("");
  const [apiKey, setApiKeyVal] = useState("");
  const [hasKey, setHasKey] = useState(false);
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!open) return;
    setError("");
    setSaving(false);
    setApiKeyVal("");

    Promise.all([listProviders(), getSettings(), aiStatus()]).then(
      ([provs, settings, status]) => {
        setProviders(provs);
        setProvider(settings.ai.provider);
        setModel(settings.ai.model);
        setBaseUrl(settings.ai.base_url);
        setHasKey(status.has_key);
        setShowAdvanced(!!settings.ai.base_url);
      }
    );
  }, [open]);

  function onProviderChange(id: string) {
    setProvider(id);
    const p = providers.find((x) => x.id === id);
    if (p) setModel(p.default_model);
  }

  async function handleSave() {
    setSaving(true);
    setError("");
    try {
      const current = await getSettings();
      const updated: AppSettings = {
        ...current,
        ai: { ...current.ai, provider, model, base_url: baseUrl },
      };
      await saveSettings(updated);

      if (apiKey.trim()) {
        await setApiKey(provider, apiKey.trim());
      }

      onSaved();
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  if (!open) return null;

  const selectedPreset = providers.find((p) => p.id === provider);
  const needsKey = selectedPreset?.needs_key ?? true;

  return (
    <div className="overlay" onClick={onClose}>
      <div className="dialog" onClick={(e) => e.stopPropagation()}>
        <div className="dialog-head">
          <h2>Settings</h2>
          <button className="x" onClick={onClose}>
            ×
          </button>
        </div>

        <div className="dialog-body">
          <label className="field">
            <span>Provider</span>
            <select value={provider} onChange={(e) => onProviderChange(e.target.value)}>
              {providers.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.label}
                </option>
              ))}
            </select>
          </label>

          <label className="field mono">
            <span>Model</span>
            <input
              type="text"
              value={model}
              onChange={(e) => setModel(e.target.value)}
              placeholder="e.g. deepseek-v4-flash-free"
            />
          </label>

          {needsKey && (
            <label className="field mono">
              <span>
                API Key{" "}
                {hasKey && !apiKey && <span className="key-set">(set)</span>}
              </span>
              <input
                type="password"
                value={apiKey}
                onChange={(e) => setApiKeyVal(e.target.value)}
                placeholder={hasKey ? "leave blank to keep current" : "sk-…"}
              />
            </label>
          )}

          <button className="disclosure" onClick={() => setShowAdvanced(!showAdvanced)}>
            {showAdvanced ? "Hide" : "Show"} advanced
          </button>

          {showAdvanced && (
            <label className="field mono">
              <span>Base URL</span>
              <input
                type="text"
                value={baseUrl}
                onChange={(e) => setBaseUrl(e.target.value)}
                placeholder={selectedPreset?.base_url ?? "https://api.openai.com/v1"}
              />
            </label>
          )}

          {error && <div className="dialog-error">{error}</div>}
        </div>

        <div className="dialog-actions">
          <button className="btn-secondary" onClick={onClose} disabled={saving}>
            Cancel
          </button>
          <button className="btn-primary" onClick={handleSave} disabled={saving}>
            {saving ? "Saving…" : "Save"}
          </button>
        </div>
      </div>
    </div>
  );
}
