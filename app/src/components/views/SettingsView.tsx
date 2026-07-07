import { useEffect, useState } from "react";
import {
  listProviders,
  getSettings,
  saveSettings,
  setApiKey,
  aiStatus,
  listModels,
  type ProviderInfo,
  type AppSettings,
} from "../../lib/bridge";

interface Props {
  onSaved: () => void;
  persona: string;
  onPersonaChange: (p: string) => void;
}

type Section = "ai" | "persona" | "about";

export function SettingsView({ onSaved, persona, onPersonaChange }: Props) {
  const [section, setSection] = useState<Section>("ai");
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [provider, setProvider] = useState("openai");
  const [model, setModel] = useState("");
  const [models, setModels] = useState<string[]>([]);
  const [baseUrl, setBaseUrl] = useState("");
  const [maxTokens, setMaxTokens] = useState("");
  const [apiKey, setApiKeyVal] = useState("");
  const [hasKey, setHasKey] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [success, setSuccess] = useState("");

  useEffect(() => {
    loadAll();
  }, []);

  async function loadAll() {
    try {
      const [provs, settings, status] = await Promise.all([
        listProviders(),
        getSettings(),
        aiStatus(),
      ]);
      setProviders(provs);
      setProvider(settings.ai.provider);
      setModel(settings.ai.model);
      setBaseUrl(settings.ai.base_url);
      setMaxTokens(settings.ai.max_tokens?.toString() ?? "");
      setHasKey(status.has_key);

      listModels().then(setModels).catch(() => {});
    } catch (e) {
      setError(String(e));
    }
  }

  function onProviderChange(id: string) {
    setProvider(id);
    const p = providers.find((x) => x.id === id);
    if (p) setModel(p.default_model);
    setModels([]);
    setTimeout(() => listModels().then(setModels).catch(() => {}), 100);
  }

  async function handleSave() {
    setSaving(true);
    setError("");
    setSuccess("");
    try {
      const current = await getSettings();
      const updated: AppSettings = {
        ...current,
        ai: {
          ...current.ai,
          provider,
          model,
          base_url: baseUrl,
          max_tokens: maxTokens ? parseInt(maxTokens, 10) : null,
        },
      };
      await saveSettings(updated);

      if (apiKey.trim()) {
        await setApiKey(provider, apiKey.trim());
        setApiKeyVal("");
        setHasKey(true);
      }

      onSaved();
      setSuccess("Settings saved.");
      setTimeout(() => setSuccess(""), 3000);
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  const selectedPreset = providers.find((p) => p.id === provider);
  const needsKey = selectedPreset?.needs_key ?? true;

  const NAV: { id: Section; label: string }[] = [
    { id: "ai", label: "AI Provider" },
    { id: "persona", label: "Persona" },
    { id: "about", label: "About" },
  ];

  return (
    <div className="settings-view">
      <div className="settings-sidebar">
        <div className="settings-nav-title">Settings</div>
        {NAV.map((item) => (
          <button
            key={item.id}
            className={`settings-nav-item${section === item.id ? " active" : ""}`}
            onClick={() => setSection(item.id)}
          >
            {item.label}
          </button>
        ))}
      </div>

      <div className="settings-content">
        {section === "ai" && (
          <div className="settings-section">
            <h3>AI Provider</h3>
            <p className="settings-desc">
              Configure the LLM provider, model, and API credentials used by the
              agent.
            </p>

            <div className="settings-form">
              <label className="field">
                <span>Provider</span>
                <select
                  value={provider}
                  onChange={(e) => onProviderChange(e.target.value)}
                >
                  {providers.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.label}
                    </option>
                  ))}
                </select>
              </label>

              <label className="field mono">
                <span>Model</span>
                {models.length > 1 ? (
                  <select
                    value={model}
                    onChange={(e) => setModel(e.target.value)}
                  >
                    {models.map((m) => (
                      <option key={m} value={m}>
                        {m}
                      </option>
                    ))}
                  </select>
                ) : (
                  <input
                    type="text"
                    value={model}
                    onChange={(e) => setModel(e.target.value)}
                    placeholder="e.g. deepseek-v4-flash-free"
                  />
                )}
              </label>

              {needsKey && (
                <label className="field mono">
                  <span>
                    API Key{" "}
                    {hasKey && !apiKey && (
                      <span className="key-set">(set)</span>
                    )}
                  </span>
                  <input
                    type="password"
                    value={apiKey}
                    onChange={(e) => setApiKeyVal(e.target.value)}
                    placeholder={
                      hasKey ? "leave blank to keep current" : "sk-..."
                    }
                  />
                </label>
              )}

              <label className="field mono">
                <span>Base URL</span>
                <input
                  type="text"
                  value={baseUrl}
                  onChange={(e) => setBaseUrl(e.target.value)}
                  placeholder={
                    selectedPreset?.base_url ?? "https://api.openai.com/v1"
                  }
                />
                <span className="hint">
                  Leave blank to use the provider's default endpoint.
                </span>
              </label>

              <label className="field mono">
                <span>Max Tokens</span>
                <input
                  type="number"
                  value={maxTokens}
                  onChange={(e) => setMaxTokens(e.target.value)}
                  placeholder="4096"
                />
              </label>

              {error && <div className="dialog-error">{error}</div>}
              {success && <div className="settings-success">{success}</div>}

              <div className="settings-actions">
                <button
                  className="btn-primary"
                  onClick={handleSave}
                  disabled={saving}
                >
                  {saving ? "Saving..." : "Save Settings"}
                </button>
              </div>
            </div>
          </div>
        )}

        {section === "persona" && (
          <div className="settings-section">
            <h3>System Prompt / Persona</h3>
            <p className="settings-desc">
              Define a custom system prompt that shapes the AI's behavior.
              For example: "You are an i3wm ricing expert who prefers minimal
              setups with gruvbox colors." Leave blank for the default.
            </p>
            <div className="settings-form">
              <label className="field">
                <span>Persona</span>
                <textarea
                  className="persona-textarea"
                  value={persona}
                  onChange={(e) => onPersonaChange(e.target.value)}
                  placeholder="You are a Linux desktop customization expert..."
                  rows={6}
                />
                <span className="hint">
                  This is prepended to the AI's system prompt for every
                  conversation in this session.
                </span>
              </label>
              {persona.trim() && (
                <button
                  className="btn-secondary"
                  onClick={() => onPersonaChange("")}
                >
                  Reset to default
                </button>
              )}
            </div>
          </div>
        )}

        {section === "about" && (
          <div className="settings-section">
            <h3>About Linux Ricer</h3>
            <p className="settings-desc">
              Turn natural-language descriptions into real, bootable Linux
              desktops.
            </p>
            <div className="settings-about-grid">
              <span className="vm-info-label">Frontend</span>
              <span className="vm-info-value">React + Tauri v2</span>
              <span className="vm-info-label">Backend</span>
              <span className="vm-info-value">Rust + yeast VM engine</span>
              <span className="vm-info-label">VM</span>
              <span className="vm-info-value">QEMU/KVM via yeast</span>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
