import { useEffect, useRef, useState } from "react";
import ePub from "epubjs";
import { useSpeech } from "../hooks/useSpeech";
import { readBookFile } from "../services/library";
import { openingLines } from "../services/epub";
import type { SarvamPreferences } from "../types";

export default function AudioHook({
  selected,
  choose,
  id,
  settings,
  report,
}: {
  selected: boolean;
  choose: () => void;
  id: string;
  settings: SarvamPreferences;
  report: (error: string) => void;
}) {
  const [loading, setLoading] = useState(false);
  const token = useRef(0);
  const { speak, stop, playback } = useSpeech(settings, () => {}, report);
  useEffect(() => {
    if (!selected) {
      token.current++;
      setLoading(false);
      stop();
    }
  }, [selected]);
  useEffect(
    () => () => {
      token.current++;
    },
    [],
  );
  useEffect(() => {
    if (playback?.phase !== "playing") return;
    const timeout = setTimeout(stop, 10000);
    return () => clearTimeout(timeout);
  }, [playback]);
  async function play() {
    const turn = ++token.current;
    if (loading || playback) {
      setLoading(false);
      stop();
      return;
    }
    choose();
    setLoading(true);
    try {
      const book = ePub(await readBookFile(id));
      try {
        const text = await openingLines(book);
        if (turn === token.current) speak(id, text);
      } finally {
        book.destroy();
      }
    } catch {
      if (turn === token.current)
        report("Could not find an opening passage for this book.");
    } finally {
      if (turn === token.current) setLoading(false);
    }
  }
  return (
    <button
      className="audio-hook button-secondary button-small"
      aria-pressed={loading || !!playback}
      title="Send the opening lines to Sarvam and listen for up to ten seconds"
      onClick={() => void play()}
    >
      {loading || playback ? "Stop preview" : "10s audio hook"}
    </button>
  );
}
