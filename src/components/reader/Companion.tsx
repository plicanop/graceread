import Recall from "./Recall";
import { useEffect, useRef, useState } from "react";
import type { Rendition } from "epubjs";
import type {
  ConversationRecord,
  SarvamPreferences,
  ChatMessage,
} from "../../types";
import { extractBookTextUpTo } from "../../services/epub";
import { languages, summarise } from "../../services/companion";
import { sendChat, sarvamError } from "../../services/sarvam";
import type { Source, Tool } from "../../services/readingSource";
import { useSpeech } from "../../hooks/useSpeech";
import { DictationStatus, Microphone, ReadAloud } from "../SpeechControls";
import ReactMarkdown from "react-markdown";
import Translation from "./Translation";
import "./Companion.css";

export interface CompanionProps {
  connected: boolean;
  settings: SarvamPreferences;
  update: (settings: SarvamPreferences) => void;
  saveConversation: (conversation: ConversationRecord) => void;
}

export default function Companion({
  source,
  saveScan,
  rendition,
  initial,
  close,
  connected,
  settings,
  update,
  saveConversation,
}: CompanionProps & {
  source: Source;
  saveScan: (s: string) => boolean;
  rendition: Rendition;
  initial: Tool;
  close: () => void;
}) {
  const { context, book } = source;
  const [tool, setTool] = useState(initial);
  const [scope, setScope] = useState(
    context.selectedText ? "Selection" : "Chapter",
  );
  const [draft, setDraft] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState("");
  const [summary, setSummary] = useState("");
  const [history, setHistory] = useState<ChatMessage[]>([]);
  const [id] = useState(() => crypto.randomUUID());
  const request = useRef<AbortController | null>(null);
  const speech = useSpeech(settings, setDraft, setError);
  useEffect(() => () => request.current?.abort(), []);
  const locked = !!busy || !!speech.mic;
  async function run(work: (signal: AbortSignal) => Promise<void>) {
    if (locked) return;
    const controller = new AbortController();
    request.current = controller;
    setBusy("Waiting for Grace…");
    setError("");
    speech.stop();
    try {
      await work(controller.signal);
    } catch (e) {
      if (!controller.signal.aborted)
        setError(e instanceof Error ? e.message : sarvamError(e));
    } finally {
      if (!controller.signal.aborted) setBusy("");
    }
  }
  function ask(question: string) {
    if (!question.trim()) return;
    void run(async (signal) => {
      const messages: ChatMessage[] = [
        ...history,
        { id: crypto.randomUUID(), role: "user", content: question },
      ];
      const answer = await sendChat(messages, settings, context);
      if (signal.aborted) return;
      messages.push({
        id: crypto.randomUUID(),
        role: "assistant",
        content: answer,
      });
      setHistory(messages);
      saveConversation({
        id,
        bookId: book.id,
        bookTitle: book.title,
        title: messages[0].content.slice(0, 60),
        messages,
        updatedAt: Date.now(),
      });
      setDraft("");
    });
  }
  function generate() {
    void run(async (signal) => {
      const text =
        scope === "Selection"
          ? context.selectedText
          : scope === "Chapter"
            ? source.chapter
            : source.prefix === null
              ? ""
              : await extractBookTextUpTo(
                  rendition.book,
                  source.index,
                  source.prefix,
                );
      const answer = await summarise(text, settings, signal, setBusy);
      if (!signal.aborted) setSummary(answer);
    });
  }
  return (
    <aside className="reader-panel companion">
      <header className="reader-panel-header">
        <strong>Reading companion</strong>
        <button
          className="panel-close"
          aria-label="Close companion"
          onClick={close}
        >
          ×
        </button>
      </header>
      <div className="companion-body">
        <div className="comfort">
          {(["Ask", "Summary", "Translate", "Recall"] as const).map((t) => (
            <button
              key={t}
              className="toolbar-button"
              aria-pressed={t === tool}
              disabled={locked}
              onClick={() => {
                speech.stop();
                setError("");
                setTool(t);
              }}
            >
              {t}
            </button>
          ))}
        </div>
        <strong>{context.chapterTitle}</strong>
        {!connected ? (
          <p>Connect Sarvam AI in Settings to use these tools.</p>
        ) : (
          <>
            <p className="hint-text">
              Actions send the chosen text to Sarvam. Close and reopen to use a
              different passage.
            </p>
            {tool !== "Translate" && (
              <>
                {context.selectedText && (
                  <blockquote>{context.selectedText}</blockquote>
                )}
                <label>
                  Reply language
                  <select
                    disabled={locked}
                    value={settings.summaryLanguage}
                    onChange={(e) => {
                      setSummary("");
                      update({ ...settings, summaryLanguage: e.target.value });
                    }}
                  >
                    {[...Object.values(languages), "Hinglish"].map((name) => (
                      <option key={name}>{name}</option>
                    ))}
                  </select>
                </label>
              </>
            )}
            {tool === "Ask" && (
              <>
                <div className="annotation-actions">
                  <button
                    className="button-secondary"
                    disabled={locked}
                    onClick={() =>
                      ask(
                        "Explain this passage like a friend in " +
                          settings.summaryLanguage +
                          ". Give a simple analogy.",
                      )
                    }
                  >
                    Explain like a friend
                  </button>
                  <button
                    className="button-secondary"
                    disabled={locked}
                    onClick={() =>
                      ask(
                        "Explain the difficult vocabulary in this passage in " +
                          settings.summaryLanguage +
                          ".",
                      )
                    }
                  >
                    Vocabulary
                  </button>
                </div>
                {history.map((m) => (
                  <div key={m.id} className="companion-result">
                    <strong>{m.role === "assistant" ? "Grace" : "You"}</strong>
                    {m.role === "assistant" && (
                      <ReadAloud
                        speech={speech}
                        messageId={m.id}
                        getText={() => m.content}
                        disabled={!!busy}
                      />
                    )}
                    <ReactMarkdown
                      disallowedElements={["img", "a"]}
                      unwrapDisallowed
                    >
                      {m.content}
                    </ReactMarkdown>
                  </div>
                ))}
                <DictationStatus mic={speech.mic} />
                <textarea
                  aria-label="Ask about the book"
                  placeholder="Ask about this passage or chapter…"
                  rows={3}
                  disabled={!!busy}
                  value={draft}
                  onChange={(e) => setDraft(e.target.value)}
                />
                <div className="inline-control-group">
                  <Microphone speech={speech} disabled={!!busy} />
                  <button
                    className="button-primary"
                    disabled={locked || !draft.trim()}
                    onClick={() =>
                      ask(
                        draft.trim() +
                          "\nReply in " +
                          settings.summaryLanguage +
                          ".",
                      )
                    }
                  >
                    Send
                  </button>
                </div>
              </>
            )}
            {tool === "Summary" && (
              <>
                <label>
                  Summarise
                  <select
                    value={scope}
                    disabled={locked}
                    onChange={(e) => {
                      setSummary("");
                      speech.stop();
                      setScope(e.target.value);
                    }}
                  >
                    {context.selectedText && <option>Selection</option>}
                    <option>Chapter</option>
                    <option disabled={source.prefix === null}>
                      Book through this page
                    </option>
                  </select>
                </label>
                {scope.startsWith("Book") && (
                  <p className="hint-text">
                    Earlier sections are summarised in batches. Longer books can
                    use more credits.
                  </p>
                )}
                <button
                  className="button-primary"
                  disabled={locked}
                  onClick={generate}
                >
                  Generate summary
                </button>
                {summary && (
                  <section className="companion-result">
                    <strong>AI summary · {scope}</strong>
                    <ReadAloud
                      speech={speech}
                      messageId="summary"
                      getText={() => summary}
                      disabled={!!busy}
                    />
                    <ReactMarkdown
                      disallowedElements={["img", "a"]}
                      unwrapDisallowed
                    >
                      {summary}
                    </ReactMarkdown>
                  </section>
                )}
              </>
            )}
            {tool === "Translate" && (
              <Translation
                settings={settings}
                update={update}
                language={book.language}
                text={context.selectedText || source.view}
              />
            )}
            {busy && <span role="status">{busy}</span>}
            {error && <p role="alert">{error}</p>}
          </>
        )}
        {tool === "Recall" && (
          <Recall
            saveScan={saveScan}
            source={source}
            settings={settings}
            connected={connected}
            go={(cfi) => {
              close();
              void rendition.display(cfi);
            }}
          />
        )}
      </div>
    </aside>
  );
}
