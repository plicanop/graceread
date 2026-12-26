import PageScan from "./PageScan";
import { useEffect, useRef, useState } from "react";
import ReactMarkdown from "react-markdown";
import { useSpeech } from "../../hooks/useSpeech";
import { Microphone, DictationStatus } from "../SpeechControls";
import { loadCards, saveCards } from "../../services/memory";
import { sendChat, sarvamError } from "../../services/sarvam";
import type { Source } from "../../services/readingSource";
import type { SarvamPreferences } from "../../types";

export default function Recall({
  source,
  connected,
  settings,
  go,
  saveScan,
}: {
  source: Source;
  connected: boolean;
  settings: SarvamPreferences;
  saveScan: (s: string) => boolean;
  go: (cfi: string) => void;
}) {
  const { context, book, position } = source;
  const [cards, setCards] = useState(() => loadCards(book.id));
  const [scanned, setScanned] = useState("");
  const [draft, setDraft] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const speech = useSpeech(settings, setDraft, setError);
  const active = useRef(false);
  useEffect(
    () => () => {
      active.current = false;
    },
    [],
  );
  async function remember() {
    if (!draft.trim() || active.current || speech.mic) return;
    active.current = true;
    setBusy(true);
    setError("");
    try {
      const recall = draft.trim();
      const feedback = await sendChat(
        [
          {
            role: "user",
            id: crypto.randomUUID(),
            content:
              "I am practising recall. Give encouraging feedback in " +
              settings.summaryLanguage +
              " in two short sentences. Identify one idea I got right and one key point I missed, only if supported by this excerpt. My explanation follows.\n" +
              recall,
          },
        ],
        settings,
        scanned
          ? { ...context, chapterText: "", selectedText: scanned }
          : context,
      );
      if (!active.current) return;
      const updated = [
        {
          id: crypto.randomUUID(),
          bookId: book.id,
          cfi: scanned ? position : source.passageCfi,
          chapterTitle: context.chapterTitle,
          recall,
          feedback,
          createdAt: Date.now(),
        },
        ...cards,
      ];
      saveCards(book.id, updated);
      setCards(updated);
      setDraft("");
      setScanned("");
    } catch (e) {
      if (active.current)
        setError(e instanceof Error ? e.message : sarvamError(e));
    } finally {
      if (active.current) setBusy(false);
      active.current = false;
    }
  }

  return (
    <>
      {connected && (
        <>
          <PageScan
            save={saveScan}
            use={setScanned}
            disabled={busy || !!speech.mic}
          />
          {scanned && (
            <>
              <blockquote>{scanned}</blockquote>
              <button className="text-button" onClick={() => setScanned("")}>
                Use book instead
              </button>
            </>
          )}
          <p>
            Without looking back, how would you explain{" "}
            {scanned
              ? "your scanned text"
              : context.selectedText
                ? "the passage"
                : "this part of the chapter"}{" "}
            to a friend?
          </p>
          <DictationStatus mic={speech.mic} />
          <textarea
            aria-label="Your explanation"
            rows={4}
            value={draft}
            disabled={busy}
            placeholder="Tell it in your own words…"
            onChange={(e) => setDraft(e.target.value)}
          />
          <div className="inline-control-group">
            <Microphone speech={speech} disabled={busy} />
            <button
              className="button-primary"
              onClick={() => void remember()}
              disabled={busy || !!speech.mic || !draft.trim()}
            >
              {busy ? "Checking recall…" : "Save memory card"}
            </button>
          </div>
          <p className="hint-text">
            Sarvam compares your explanation with the passage and nearby text.
            Cards stay on this device.
          </p>
        </>
      )}
      {error && <p role="alert">{error}</p>}
      {cards.length > 0 && <strong>Memory cards · {cards.length}</strong>}
      {cards.map((card) => (
        <section key={card.id} className="companion-result memory-card">
          <button className="text-button" onClick={() => go(card.cfi)}>
            {card.chapterTitle} ↗
          </button>
          <blockquote>{card.recall}</blockquote>
          <strong>Grace’s feedback</strong>
          <ReactMarkdown disallowedElements={["a", "img"]} unwrapDisallowed>
            {card.feedback}
          </ReactMarkdown>
          <button
            className="text-button"
            disabled={busy}
            onClick={() => {
              try {
                const next = cards.filter((c) => c.id !== card.id);
                saveCards(book.id, next);
                setCards(next);
              } catch {
                setError("Could not delete this card.");
              }
            }}
          >
            Delete card
          </button>
        </section>
      ))}
    </>
  );
}
