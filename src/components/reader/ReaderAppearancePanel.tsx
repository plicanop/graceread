import type { ReaderPreferences, ReaderTheme, ReadingMode } from "../../types";

interface ReaderAppearancePanelProps {
  ambient: boolean;
  toggleAmbient: () => void;
  preferences: ReaderPreferences;
  onChange: (preferences: ReaderPreferences) => void;
  onClose: () => void;
}

const FONT_OPTIONS = [
  { label: "Georgia", value: "Georgia, 'Times New Roman', serif" },
  {
    label: "Palatino",
    value: "'Palatino Linotype', Palatino, 'Book Antiqua', serif",
  },
  {
    label: "Charter",
    value: "Charter, 'Bitstream Charter', 'Sitka Text', Cambria, serif",
  },
  {
    label: "System sans",
    value: "system-ui, -apple-system, 'Segoe UI', sans-serif",
  },
  { label: "Monospace", value: "'Courier New', Courier, monospace" },
];

const THEME_OPTIONS: Array<{ id: ReaderTheme; label: string }> = [
  { id: "light", label: "Light" },
  { id: "sepia", label: "Sepia" },
  { id: "dark", label: "Dark" },
];

const MODE_OPTIONS: Array<{ id: ReadingMode; label: string }> = [
  { id: "paginated", label: "Pages" },
  { id: "continuous", label: "Scroll" },
];

export default function ReaderAppearancePanel({
  ambient,
  toggleAmbient,
  preferences,
  onChange,
  onClose,
}: ReaderAppearancePanelProps) {
  return (
    <aside
      className="reader-panel appearance-panel"
      aria-label="Reading appearance"
    >
      <div className="reader-panel-header">
        <span className="section-label">Appearance</span>
        <button
          type="button"
          className="panel-close"
          aria-label="Close appearance settings"
          onClick={onClose}
        >
          ×
        </button>
      </div>

      <div className="appearance-controls">
        <label>
          <input
            type="checkbox"
            checked={!!preferences.spotlight}
            onChange={(e) =>
              onChange({ ...preferences, spotlight: e.target.checked })
            }
          />{" "}
          Focus tunnel · follow pointer
        </label>
        <label>
          <input type="checkbox" checked={ambient} onChange={toggleAmbient} />{" "}
          Soft background noise
        </label>
        <label>
          <input
            type="checkbox"
            checked={!!preferences.adaptive}
            onChange={(e) =>
              onChange({ ...preferences, adaptive: e.target.checked })
            }
          />{" "}
          Reading suggestions
          <div className="hint-text">
            When connected, send pause duration, back turns and word count to
            Sarvam Prism after a long pause or repeated backtracking. Uses API
            credits.
          </div>
        </label>
        <div className="control-field">
          <span className="control-label">Reading mode</span>
          <div className="theme-options two-options">
            {MODE_OPTIONS.map((mode) => (
              <button
                key={mode.id}
                type="button"
                className={`theme-option${preferences.mode === mode.id ? " active" : ""}`}
                aria-pressed={preferences.mode === mode.id}
                onClick={() => onChange({ ...preferences, mode: mode.id })}
              >
                {mode.label}
              </button>
            ))}
          </div>
        </div>

        <div className="control-field">
          <span className="control-label">Theme</span>
          <div className="theme-options">
            {THEME_OPTIONS.map((theme) => (
              <button
                key={theme.id}
                type="button"
                className={`theme-option${preferences.theme === theme.id ? " active" : ""}`}
                aria-pressed={preferences.theme === theme.id}
                onClick={() => onChange({ ...preferences, theme: theme.id })}
              >
                {theme.label}
              </button>
            ))}
          </div>
        </div>

        <div className="control-field">
          <label htmlFor="reader-font-family" className="control-label">
            Font family
          </label>
          <select
            id="reader-font-family"
            value={preferences.fontFamily}
            onChange={(event) =>
              onChange({ ...preferences, fontFamily: event.target.value })
            }
          >
            {FONT_OPTIONS.map((font) => (
              <option key={font.label} value={font.value}>
                {font.label}
              </option>
            ))}
          </select>
        </div>

        <div className="control-field">
          <label htmlFor="reader-font-size" className="control-label">
            Font size
            <span>{preferences.fontSize}px</span>
          </label>
          <input
            id="reader-font-size"
            type="range"
            min={12}
            max={32}
            step={1}
            value={preferences.fontSize}
            onChange={(event) =>
              onChange({
                ...preferences,
                fontSize: Number(event.target.value),
              })
            }
          />
        </div>

        <div className="control-field">
          <label htmlFor="reader-line-height" className="control-label">
            Line spacing
            <span>{preferences.lineHeight.toFixed(2)}</span>
          </label>
          <input
            id="reader-line-height"
            type="range"
            min={1.2}
            max={2.4}
            step={0.05}
            value={preferences.lineHeight}
            onChange={(event) =>
              onChange({
                ...preferences,
                lineHeight: Number(event.target.value),
              })
            }
          />
        </div>

        <div className="control-field">
          <label htmlFor="reader-paragraph-spacing" className="control-label">
            Paragraph spacing
            <span>{preferences.paragraphSpacing.toFixed(2)}em</span>
          </label>
          <input
            id="reader-paragraph-spacing"
            type="range"
            min={0}
            max={2}
            step={0.1}
            value={preferences.paragraphSpacing}
            onChange={(event) =>
              onChange({
                ...preferences,
                paragraphSpacing: Number(event.target.value),
              })
            }
          />
        </div>

        <div className="control-field">
          <label htmlFor="reader-margins" className="control-label">
            Reading margins
            <span>{preferences.margins}px</span>
          </label>
          <input
            id="reader-margins"
            type="range"
            min={12}
            max={140}
            step={4}
            value={preferences.margins}
            onChange={(event) =>
              onChange({ ...preferences, margins: Number(event.target.value) })
            }
          />
        </div>
      </div>
    </aside>
  );
}
