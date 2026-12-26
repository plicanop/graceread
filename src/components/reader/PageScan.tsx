import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { sarvamError } from "../../services/sarvam";

export default function PageScan({
  save,
  use,
  disabled,
}: {
  save: (s: string) => boolean;
  use: (s: string) => void;
  disabled: boolean;
}) {
  const [file, setFile] = useState<File>();
  const [text, setText] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function scan() {
    if (!file || busy) return;
    if (file.size > 6 * 1024 * 1024) {
      setError("Choose a JPEG or PNG up to 6 MB.");
      return;
    }
    setBusy(true);
    setError("");
    try {
      setText(await invoke<string>("scan_page", await file.arrayBuffer()));
    } catch (e) {
      setError(sarvamError(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <details className="page-scan">
      <summary>Scan a page or margin note</summary>
      <p>
        Choose a JPEG or PNG up to 6 MB. Sarvam Vision v1 receives the photo
        when you press Scan.
      </p>
      <input
        type="file"
        aria-label="Page photo"
        accept="image/png,image/jpeg"
        disabled={busy || disabled}
        onChange={(e) => {
          setFile(e.target.files?.[0]);
          setError("");
          setText(null);
        }}
      />
      <button
        className="button-secondary"
        disabled={!file || busy || disabled}
        onClick={() => void scan()}
      >
        {busy ? "Reading photo…" : "Scan with Sarvam"}
      </button>
      {error && <p role="alert">{error}</p>}
      {text !== null && (
        <>
          <p>Review the text. Keep just the lines you want to remember.</p>
          <textarea
            rows={6}
            aria-label="Scanned text"
            value={text}
            onChange={(e) => setText(e.target.value)}
          />
          {text.length > 4000 && (
            <p>
              Shorten the text to 4,000 characters to save it as a single note.
            </p>
          )}
          <div className="annotation-actions">
            <button
              className="button-secondary"
              disabled={busy || disabled || !text.trim() || text.length > 4000}
              onClick={() => save(text.trim())}
            >
              Save as note
            </button>
            <button
              className="button-secondary"
              disabled={busy || disabled || !text.trim()}
              onClick={() => use(text.trim())}
            >
              Practise recall
            </button>
          </div>
        </>
      )}
    </details>
  );
}
