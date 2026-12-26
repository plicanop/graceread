import { useEffect, useState } from "react";
import type { SarvamPreferences, SarvamTranslationModel } from "../../types";
import {
  translatePassage,
  translationLanguages,
} from "../../services/companion";
import { sarvamError } from "../../services/sarvam";

export default function Translation({
  text,
  language,
  settings,
  update,
}: {
  text: string;
  language?: string;
  settings: SarvamPreferences;
  update: (s: SarvamPreferences) => void;
}) {
  const { translationModel: model, translationTargetLanguage: savedTarget } =
    settings;
  const choices = translationLanguages(model);
  const automatic = model === "mayura:v1";
  const detected = Object.keys(choices).find(
    (code) => code.split("-")[0] === language?.toLowerCase().split("-")[0],
  );
  const [source, setSource] = useState(
    automatic ? "auto" : detected || "en-IN",
  );
  const target =
    choices[savedTarget] && savedTarget !== source
      ? savedTarget
      : source === "hi-IN"
        ? "en-IN"
        : "hi-IN";
  const [mode, setMode] = useState(0);
  const [error, setError] = useState("");
  const [copied, setCopied] = useState(false);
  const [copyError, setCopyError] = useState(false);
  const [results, setResults] = useState<Record<string, string>>({});
  const key = JSON.stringify([model, source, target, mode]);
  const value = mode === 0 ? text : results[key];
  const mixed = automatic && target !== "en-IN";
  const steps = mixed
    ? ["Original", "Code-mix", "Native"]
    : ["Original", "Native"];
  useEffect(() => {
    setError("");
    setCopied(false);
    setCopyError(false);
    if (value || !mode || !text) return;
    const controller = new AbortController();
    translatePassage(
      text,
      model,
      source,
      target,
      mixed && mode === 1,
      controller.signal,
    )
      .then((result) => {
        if (!controller.signal.aborted)
          setResults((prev) => ({ ...prev, [key]: result }));
      })
      .catch((e) => {
        if (!controller.signal.aborted) setError(sarvamError(e));
      });
    return () => controller.abort();
  }, [key, text, value, mode, model, source, target, mixed]);
  function change(next: SarvamTranslationModel, from: string, to: string) {
    const choices = translationLanguages(next);
    setMode(0);
    setSource(from);
    update({
      ...settings,
      translationModel: next,
      translationTargetLanguage:
        choices[to] && to !== from ? to : from === "hi-IN" ? "en-IN" : "hi-IN",
    });
  }
  const options = Object.entries(choices);
  return (
    <>
      <label>
        Translation model
        <select
          value={model}
          onChange={(e) =>
            change(
              e.target.value as SarvamTranslationModel,
              automatic ? detected || "en-IN" : "auto",
              target,
            )
          }
        >
          <option value="mayura:v1">Mayura</option>
          <option value="sarvam-translate:v1">Sarvam Translate</option>
        </select>
      </label>
      <div className="language-pair">
        <label>
          From
          <select
            value={source}
            onChange={(e) => change(model, e.target.value, target)}
          >
            {automatic && <option value="auto">Detect</option>}
            {options.map(([code, name]) => (
              <option key={code} value={code}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <label>
          To
          <select
            value={target}
            onChange={(e) => change(model, source, e.target.value)}
          >
            {options
              .filter(([code]) => source !== code)
              .map(([code, name]) => (
                <option key={code} value={code}>
                  {name}
                </option>
              ))}
          </select>
        </label>
      </div>
      <label>
        Comfort Slider
        <input
          aria-valuetext={steps[mode]}
          type="range"
          min="0"
          max={steps.length - 1}
          value={mode}
          onChange={(e) => setMode(e.target.valueAsNumber)}
        />
      </label>
      <div className="comfort">
        {steps.map((s, i) => (
          <button
            key={s}
            className="toolbar-button"
            aria-pressed={mode === i}
            onClick={() => setMode(i)}
          >
            {s}
          </button>
        ))}
      </div>
      {!text ? (
        <p>Select text or open a page with text.</p>
      ) : error ? (
        <p role="alert">{error}</p>
      ) : !value ? (
        <p role="status">Translating…</p>
      ) : (
        <>
          <div className="translation-result" dir="auto">
            {value}
          </div>
          {mode > 0 && (
            <>
              <button
                className="button-secondary"
                onClick={async () => {
                  try {
                    await navigator.clipboard.writeText(value);
                    setCopied(true);
                  } catch {
                    setCopyError(true);
                  }
                }}
              >
                {copied ? "Copied" : "Copy translation"}
              </button>
              {copyError && (
                <p>Select the text above and use your system copy shortcut.</p>
              )}
              <details>
                <summary>Original passage</summary>
                <p>{text}</p>
              </details>
            </>
          )}
        </>
      )}
    </>
  );
}
