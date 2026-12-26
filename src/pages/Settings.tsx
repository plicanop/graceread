import VoiceSettings from "../components/VoiceSettings";
import Connection from "../components/SarvamConnection";
import type { SarvamConnection } from "../hooks/useSarvamConnection";
import { defaultSarvamPreferences } from "../services/storage";
import type { SarvamPreferences } from "../types";

interface SettingsProps {
  connection: SarvamConnection;
  settings: SarvamPreferences;
  onSettingsChange: (settings: SarvamPreferences) => void;
}

export default function Settings({
  connection,
  settings,
  onSettingsChange,
}: SettingsProps) {
  return (
    <div className="page settings-page">
      <header className="page-header">
        <h1 className="page-title">Settings</h1>
      </header>
      <Connection connection={connection} />
      <VoiceSettings settings={settings} onChange={onSettingsChange} />
      <section className="settings-section">
        <div className="section-heading-row">
          <h2 className="section-label">Chat replies</h2>
          <button
            className="text-button"
            onClick={() =>
              onSettingsChange({
                ...settings,
                chatTemperature: defaultSarvamPreferences.chatTemperature,
                chatMaxTokens: defaultSarvamPreferences.chatMaxTokens,
              })
            }
          >
            Reset to defaults
          </button>
        </div>
        <div className="form-row">
          <label htmlFor="temperature">
            Temperature{" "}
            <span className="range-value">
              {settings.chatTemperature.toFixed(1)}
            </span>
          </label>
          <input
            id="temperature"
            type="range"
            min="0"
            max="2"
            step="0.1"
            value={settings.chatTemperature}
            onChange={(event) =>
              onSettingsChange({
                ...settings,
                chatTemperature: event.target.valueAsNumber,
              })
            }
          />
        </div>
        <div className="form-row">
          <label htmlFor="tokens">
            Maximum tokens{" "}
            <span className="range-value">{settings.chatMaxTokens}</span>
          </label>
          <input
            id="tokens"
            type="range"
            min="64"
            max="4096"
            value={settings.chatMaxTokens}
            onChange={(event) =>
              onSettingsChange({
                ...settings,
                chatMaxTokens: event.target.valueAsNumber,
              })
            }
          />
        </div>
        <p className="hint-text">
          A lower temperature keeps replies more predictable. The token limit
          controls how long a reply can be.
        </p>
      </section>
    </div>
  );
}
