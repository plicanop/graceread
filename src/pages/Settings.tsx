import { defaultOllamaSettings } from "../services/storage";
import type { OllamaSettings } from "../types";

interface SettingsProps {
  settings: OllamaSettings;
  onSettingsChange: (settings: OllamaSettings) => void;
  models: string[];
  modelsLoading: boolean;
  modelsError: string;
  onRefreshModels: () => void;
}

export default function Settings({
  settings,
  onSettingsChange,
  models,
  modelsLoading,
  modelsError,
  onRefreshModels,
}: SettingsProps) {
  function update<K extends keyof OllamaSettings>(
    key: K,
    value: OllamaSettings[K],
  ) {
    onSettingsChange({ ...settings, [key]: value });
  }

  function resetGenerationOptions() {
    onSettingsChange({
      ...settings,
      temperature: defaultOllamaSettings.temperature,
      topP: defaultOllamaSettings.topP,
      numCtx: defaultOllamaSettings.numCtx,
      numPredict: defaultOllamaSettings.numPredict,
    });
  }

  return (
    <div className="page settings-page">
      <header className="page-header">
        <div>
          <h1 className="page-title">Settings</h1>
          <p className="page-description">
            Ollama model and generation options used for every chat request.
          </p>
        </div>
      </header>

      <section className="settings-section">
        <h2 className="section-label">Ollama connection</h2>

        <div className="form-row">
          <label htmlFor="settings-model">Model</label>
          <div className="inline-control-group">
            <select
              id="settings-model"
              value={settings.model}
              onChange={(event) => update("model", event.target.value)}
              disabled={modelsLoading || models.length === 0}
            >
              {models.length === 0 && (
                <option value="">
                  {modelsLoading ? "Loading models…" : "No models installed"}
                </option>
              )}
              {models.map((model) => (
                <option key={model} value={model}>
                  {model}
                </option>
              ))}
            </select>
            <button
              type="button"
              className="button-secondary"
              onClick={onRefreshModels}
              disabled={modelsLoading}
            >
              {modelsLoading ? "Refreshing…" : "Refresh"}
            </button>
          </div>
        </div>

        {modelsError ? (
          <div className="notice notice-error" role="alert">
            <span>{modelsError}</span>
            <button
              type="button"
              className="text-button"
              onClick={onRefreshModels}
              disabled={modelsLoading}
            >
              Retry
            </button>
          </div>
        ) : (
          <p className="hint-text">
            Models are read from Ollama at 127.0.0.1:11434. Only installed
            models are shown.
          </p>
        )}
      </section>

      <section className="settings-section">
        <div className="section-heading-row">
          <h2 className="section-label">Generation options</h2>
          <button
            type="button"
            className="button-ghost button-small"
            onClick={resetGenerationOptions}
          >
            Reset defaults
          </button>
        </div>

        <div className="form-row">
          <label htmlFor="settings-temperature">
            Temperature
            <span className="range-value">
              {settings.temperature.toFixed(2)}
            </span>
          </label>
          <input
            id="settings-temperature"
            type="range"
            min={0}
            max={2}
            step={0.05}
            value={settings.temperature}
            onChange={(event) =>
              update("temperature", Number(event.target.value))
            }
          />
        </div>

        <div className="form-row">
          <label htmlFor="settings-top-p">
            Top P
            <span className="range-value">{settings.topP.toFixed(2)}</span>
          </label>
          <input
            id="settings-top-p"
            type="range"
            min={0}
            max={1}
            step={0.05}
            value={settings.topP}
            onChange={(event) => update("topP", Number(event.target.value))}
          />
        </div>

        <div className="form-row">
          <label htmlFor="settings-num-ctx">Context length</label>
          <input
            id="settings-num-ctx"
            type="number"
            min={512}
            max={32768}
            step={512}
            value={settings.numCtx}
            onChange={(event) => {
              const value = Number(event.target.value);
              if (Number.isFinite(value)) {
                update(
                  "numCtx",
                  Math.round(Math.min(32768, Math.max(512, value))),
                );
              }
            }}
          />
        </div>

        <div className="form-row">
          <label htmlFor="settings-num-predict">
            Maximum generated tokens
          </label>
          <input
            id="settings-num-predict"
            type="number"
            min={16}
            max={4096}
            step={8}
            value={settings.numPredict}
            onChange={(event) => {
              const value = Number(event.target.value);
              if (Number.isFinite(value)) {
                update(
                  "numPredict",
                  Math.round(Math.min(4096, Math.max(16, value))),
                );
              }
            }}
          />
        </div>

        <p className="hint-text">
          Changes are saved locally and sent with the next Ollama request. The
          existing GraceRead system prompt in Rust is preserved unchanged.
        </p>
      </section>
    </div>
  );
}
