import {
  inputLanguages,
  outputLanguages,
  selectedVoice,
  speakers,
} from "../services/voices";
import type { SarvamPreferences } from "../types";

function Choice({
  id,
  label,
  value,
  options,
  onChange,
}: {
  id: string;
  label: string;
  value: string;
  options: Record<string, string>;
  onChange: (value: string) => void;
}) {
  return (
    <div className="form-row">
      <label htmlFor={id}>{label}</label>
      <select
        id={id}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      >
        {Object.entries(options).map(([code, name]) => (
          <option key={code} value={code}>
            {name}
          </option>
        ))}
      </select>
    </div>
  );
}

export default function VoiceSettings({
  settings,
  onChange,
}: {
  settings: SarvamPreferences;
  onChange: (s: SarvamPreferences) => void;
}) {
  const update = (changes: Partial<SarvamPreferences>) =>
    onChange({ ...settings, ...changes });
  return (
    <>
      <section className="settings-section">
        <h2 className="section-label">Dictation</h2>
        <Choice
          id="stt-language"
          label="Spoken language"
          value={settings.sttLanguage}
          options={inputLanguages}
          onChange={(sttLanguage) => update({ sttLanguage })}
        />
        <label className="check-row">
          <input
            type="checkbox"
            id="stt-code-mix"
            checked={settings.sttMode === "codemix"}
            onChange={(event) =>
              update({
                sttMode: event.target.checked ? "codemix" : "transcribe",
              })
            }
          />
          Keep English words in English when switching languages
        </label>
        <p className="hint-text">
          While the microphone is on, Sarvam transcribes your speech into an
          editable draft. Recording stops after five minutes.
        </p>
      </section>
      <section className="settings-section">
        <h2 className="section-label">Read aloud</h2>
        <Choice
          id="tts-language"
          label="Reading language"
          value={settings.ttsLanguage}
          options={outputLanguages}
          onChange={(ttsLanguage) =>
            update({ ttsLanguage, ttsSpeaker: selectedVoice(ttsLanguage) })
          }
        />
        <Choice
          id="tts-speaker"
          label="Voice"
          value={settings.ttsSpeaker}
          options={speakers[settings.ttsLanguage]}
          onChange={(ttsSpeaker) => update({ ttsSpeaker })}
        />
        <div className="form-row">
          <label htmlFor="tts-pace">
            Speaking speed{" "}
            <span className="range-value">{settings.ttsPace.toFixed(1)}×</span>
          </label>
          <input
            type="range"
            id="tts-pace"
            min="0.5"
            max="2"
            step="0.1"
            value={settings.ttsPace}
            onChange={(event) =>
              update({ ttsPace: event.target.valueAsNumber })
            }
          />
        </div>
        <label className="check-row">
          <input
            id="auto-speak"
            type="checkbox"
            checked={settings.autoSpeak}
            onChange={(event) => update({ autoSpeak: event.target.checked })}
          />
          Read new chat replies aloud automatically
        </label>
        <p className="hint-text">
          Read aloud sends the reply to Sarvam for speech synthesis. The reading
          language controls pronunciation and does not translate the text.
        </p>
      </section>
    </>
  );
}
