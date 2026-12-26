import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { EpubCFI } from "epubjs";
import { sarvamError } from "../../services/sarvam";

export default function ReadingHint({
  position,
  words,
  ask,
  notify,
  enabled,
}: {
  enabled: boolean;
  position: string;
  words: number;
  ask: () => void;
  notify: (msg: string) => void;
}) {
  const previous = useRef("");
  const back = useRef(0);
  const lastRequest = useRef(0);
  const [show, setShow] = useState(false);
  useEffect(() => {
    setShow(false);
    if (!position || !enabled) {
      back.current = 0;
      previous.current = "";
      return;
    }
    if (previous.current && previous.current !== position) {
      const backwards = new EpubCFI().compare(previous.current, position) > 0;
      back.current = backwards ? back.current + 1 : 0;
    }
    previous.current = position;
    let cancelled = false;
    const start = Date.now();
    const timer = setTimeout(
      async () => {
        if (
          document.hidden ||
          !document.hasFocus() ||
          Date.now() - lastRequest.current < 300000 ||
          words < 10
        )
          return;
        lastRequest.current = Date.now();
        try {
          const decision = await invoke<string>("reading_hint", {
            seconds: Math.round((Date.now() - start) / 1000),
            revisits: back.current,
            words,
          });
          if (!cancelled) setShow(decision !== "FLOW");
        } catch (e) {
          if (!cancelled) notify(sarvamError(e));
        }
      },
      back.current >= 2 ? 2000 : 90000,
    );
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [enabled, position, words, notify]);
  if (!enabled || !show) return null;
  return (
    <div className="reader-toast reading-hint">
      <button className="text-button" onClick={ask}>
        Need an analogy? Ask Grace
      </button>
      <button
        className="button-ghost button-small"
        aria-label="Dismiss suggestion"
        onClick={() => setShow(false)}
      >
        ×
      </button>
    </div>
  );
}
