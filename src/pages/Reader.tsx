import ReadingHint from "../components/reader/ReadingHint";
import { invoke } from "@tauri-apps/api/core";
import { Spotlight, PassageAudio } from "../components/reader/ReadingAids";
import { minutesKey } from "../services/memory";
import Companion, { type CompanionProps } from "../components/reader/Companion";
import { snapshot, type Tool, type Source } from "../services/readingSource";
import { useCallback, useEffect, useRef, useState } from "react";
import ReaderAppearancePanel from "../components/reader/ReaderAppearancePanel";
import ReaderLeftPanel, {
  type LeftPanel,
} from "../components/reader/ReaderLeftPanel";
import SelectionTools from "../components/reader/SelectionTools";
import { useReader } from "../hooks/useReader";
import { useReaderFullscreen } from "../hooks/useReaderFullscreen";
import { useAnnotations } from "../hooks/useAnnotations";
import { searchBook } from "../services/epub";
import type {
  BookMeta,
  BookProgress,
  ReaderPreferences,
  ReadingContext,
} from "../types";
import "./Reader.css";

interface ReaderProps {
  companion: CompanionProps;
  book: BookMeta | null;
  preferences: ReaderPreferences;
  onPreferencesChange: (preferences: ReaderPreferences) => void;
  onOpenLibrary: () => void;
  onContextChange: (context: ReadingContext | null) => void;
  onProgress: (bookId: string, progress: BookProgress) => void;
}

export default function Reader(props: ReaderProps) {
  const { book, onOpenLibrary } = props;
  if (!book) {
    return (
      <div className="reader-empty">
        <div className="reader-empty-content">
          <span className="section-label">Reader</span>
          <h1>Nothing open yet</h1>
          <p>
            Import an EPUB file in your library and open it here to start
            reading.
          </p>
          <button
            type="button"
            className="button-primary"
            onClick={onOpenLibrary}
          >
            Open Library
          </button>
        </div>
      </div>
    );
  }

  return <OpenBook key={book.id} {...props} book={book} />;
}

function OpenBook({
  companion,
  book,
  preferences,
  onPreferencesChange,
  onProgress,
  onContextChange,
}: ReaderProps & { book: BookMeta }) {
  const [dock, setDock] = useState<{ tool: Tool; source: Source } | null>(null);
  const [panel, setPanel] = useState<LeftPanel | "appearance" | null>(null);
  const [hit, setHit] = useState<string | null>(null);
  const [message, setMessage] = useState("");
  const timer = useRef<number | undefined>(undefined);
  const notify = useCallback((text: string) => {
    setMessage(text);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setMessage(""), 3800);
  }, []);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  const {
    viewerRef,
    rendition,
    chapter,
    toc,
    selection,
    clearSelection,
    navigate,
    position,
    loading,
    error,
    retry,
    atStart,
    atEnd,
    progressLabel,
  } = useReader(book, preferences, onContextChange, onProgress);
  const { fullscreen, toggle } = useReaderFullscreen(notify);
  const notes = useAnnotations(book, rendition, preferences, hit, notify);
  const chapterTitle = chapter?.title;
  const [ambient, setAmbient] = useState(false);
  const [words, setWords] = useState(0);
  const [minutes, setMinutes] = useState(0);
  useEffect(
    () => () => {
      void invoke("ambient", { enabled: false }).catch(() => {});
    },
    [],
  );
  useEffect(() => {
    if (!rendition || !position || !chapter) return;
    try {
      const info = snapshot(
        book,
        rendition,
        toc,
        chapter.active,
        chapter.title,
        position,
        null,
      );
      setWords(info.view.match(/\S+/g)?.length ?? 0);
      setMinutes(info.minutes);
      localStorage.setItem(minutesKey(book.id), String(info.minutes));
    } catch {
      setMinutes(0);
    }
  }, [book.id, rendition, toc, chapter, position]);
  const bookmark = notes.annotations.find(
    (item) => item.type === "bookmark" && item.cfi === position,
  );

  function openTool(tool: Tool) {
    if (!rendition || !position) return;
    try {
      const source = snapshot(
        book,
        rendition,
        toc,
        chapter?.active ?? -1,
        chapterTitle ?? book.title,
        position,
        selection,
      );
      setDock({ tool, source });
      setPanel(null);
      clearSelection();
    } catch {
      notify("Wait for this page to finish loading.");
    }
  }
  function changePanel(next: typeof panel) {
    setDock(null);
    setPanel((current) => (current === next ? null : next));
    setHit(null);
  }
  useEffect(() => {
    function shortcuts(event: KeyboardEvent) {
      if (event.defaultPrevented) return;
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
        event.preventDefault();
        setDock(null);
        setPanel("search");
        document
          .querySelector<HTMLInputElement>(".panel-search-form input")
          ?.focus();
      } else if (event.key === "Escape" && (panel || dock)) {
        event.preventDefault();
        changePanel(null);
      }
    }
    document.addEventListener("keydown", shortcuts);
    return () => document.removeEventListener("keydown", shortcuts);
  }, [panel, dock]);
  const scrolling = preferences.mode === "continuous";
  return (
    <div
      className={`reader-page${fullscreen ? " is-fullscreen" : ""}`}
      data-theme={preferences.theme}
    >
      <header className="reader-toolbar">
        <div className="reader-toolbar-group">
          <button
            className={"toolbar-button" + (panel === "toc" ? " active" : "")}
            onClick={() => changePanel("toc")}
            aria-expanded={panel === "toc"}
          >
            Contents
          </button>
          <button
            className="toolbar-button reader-icon"
            title="Search in book (Ctrl+F)"
            aria-label="Search in book"
            aria-expanded={panel === "search"}
            onClick={() => changePanel("search")}
          >
            <svg viewBox="0 0 24 24">
              <circle cx="10" cy="10" r="6.7" />
              <path d="m15 15 6 6" />
            </svg>
          </button>
          <button
            className="toolbar-button reader-icon"
            title="Annotations"
            aria-label="Annotations"
            aria-expanded={panel === "annotations"}
            onClick={() => changePanel("annotations")}
          >
            <svg viewBox="0 0 24 24">
              <path d="M4 3h16v13l-5 5H4z M15 21v-5h5 M8 8h8 M8 12h6" />
            </svg>
          </button>
          <span className="toolbar-divider" />
          <div className="reader-titles">
            <span className="reader-book-title" title={book.title}>
              {book.title}
            </span>
            {chapterTitle && (
              <span className="reader-chapter-title" title={chapterTitle}>
                {chapterTitle}
              </span>
            )}
          </div>
        </div>

        <div className="reader-toolbar-group">
          <button
            type="button"
            className="toolbar-button"
            onClick={() =>
              chapter?.previous && void navigate({ href: chapter.previous })
            }
            disabled={!chapter?.previous}
            aria-label="Previous chapter"
            title="Previous chapter"
          >
            <span className="chapter-step">Prev chapter</span>
          </button>
          <div className="time-progress">
            <span
              className="reader-progress"
              title="Pages in section and book progress"
            >
              {progressLabel}
            </span>
            {minutes > 0 && (
              <small title="Estimated at 220 words per minute">
                ~{minutes} min left in section
              </small>
            )}
          </div>
          <button
            type="button"
            className="toolbar-button"
            onClick={() =>
              chapter?.next && void navigate({ href: chapter.next })
            }
            disabled={!chapter?.next}
            aria-label="Next chapter"
            title="Next chapter"
          >
            <span className="chapter-step">Next chapter</span>
          </button>
          <span className="toolbar-divider" />

          {companion.connected && rendition && position && !dock && (
            <PassageAudio
              key={position}
              rendition={rendition}
              settings={companion.settings}
              notify={notify}
            />
          )}
          <button
            className="toolbar-button"
            disabled={!position}
            title="Discuss this passage, dictate a question or translate"
            onClick={() => openTool("Ask")}
          >
            Ask Grace
          </button>
          <button
            className="toolbar-button"
            disabled={!position}
            onClick={() => openTool("Summary")}
          >
            Summary
          </button>
          <button
            className="toolbar-button reader-icon"
            disabled={!position || loading}
            aria-label={bookmark ? "Remove bookmark" : "Add bookmark"}
            title={bookmark ? "Remove bookmark" : "Add bookmark"}
            aria-pressed={!!bookmark}
            onClick={() =>
              bookmark
                ? notes.remove(bookmark.id)
                : notes.add("bookmark", {
                    cfi: position,
                    text: "",
                    chapterTitle: chapterTitle ?? "",
                  })
            }
          >
            <svg viewBox="0 0 24 24">
              <path
                fill={bookmark ? "currentColor" : "none"}
                d="M6 3h12v18l-6-4-6 4z"
              />
            </svg>
          </button>
          <button
            className="toolbar-button"
            aria-expanded={panel === "appearance"}
            onClick={() => changePanel("appearance")}
          >
            Appearance
          </button>
          <button
            className="toolbar-button reader-icon"
            aria-pressed={fullscreen}
            title={fullscreen ? "Exit fullscreen (Esc)" : "Fullscreen (F11)"}
            aria-label={fullscreen ? "Exit fullscreen" : "Fullscreen"}
            onClick={() => void toggle()}
          >
            <svg viewBox="0 0 24 24">
              <path
                d={
                  fullscreen
                    ? "M9 3v6H3m18 0h-6V3M3 15h6v6m6 0v-6h6"
                    : "M9 3H3v6m12-6h6v6M3 15v6h6m6 0h6v-6"
                }
              />
            </svg>
          </button>
        </div>
      </header>
      <div className="reader-workspace">
        {panel && panel !== "appearance" && (
          <ReaderLeftPanel
            panel={panel}
            toc={toc}
            currentTocIndex={chapter?.active ?? -1}
            annotations={notes.annotations}
            activeAnnotationId={notes.activeId}
            onClose={() => changePanel(null)}
            onSelectToc={(index) => void navigate({ href: toc[index].href })}
            onSearch={async (query) => {
              if (!rendition) throw new Error("Wait for the book to open.");
              setHit(null);
              return searchBook(rendition.book, query, toc, {
                currentSpineIndex: rendition.location?.start.index,
              });
            }}
            onGotoCfi={(cfi, id) => {
              if (id) notes.setActiveId(id);
              else setHit(cfi);
              void navigate({ href: cfi });
            }}
            onUpdateAnnotation={notes.update}
            onDeleteAnnotation={notes.remove}
            onExportAnnotations={() => void notes.exportFile()}
          />
        )}
        <div
          className={`reader-stage reader-theme-${preferences.theme}`}
          style={
            {
              "--reader-margin": `${preferences.margins}px`,
            } as React.CSSProperties
          }
        >
          <div
            className="reader-viewer"
            style={{ insetInline: `min(${preferences.margins}px, 22%)` }}
            ref={viewerRef}
            tabIndex={-1}
          />

          {preferences.spotlight && rendition && position && (
            <Spotlight
              position={position}
              rendition={rendition}
              height={preferences.fontSize * preferences.lineHeight * 3}
            />
          )}
          {loading && (
            <div className="reader-overlay">
              <span>Opening {book.title}…</span>
            </div>
          )}

          {error && !loading && (
            <div className="reader-overlay reader-overlay-error" role="alert">
              <strong>Could not open this book</strong>
              <span>{error}</span>
              <button
                type="button"
                className="button-secondary"
                onClick={retry}
              >
                Try again
              </button>
            </div>
          )}

          {!scrolling && !loading && !error && (
            <>
              <button
                type="button"
                className="page-turn page-turn-prev"
                aria-label="Previous page"
                title="Previous page"
                disabled={atStart}
                onClick={() => void navigate("prev")}
              >
                ‹
              </button>
              <button
                type="button"
                className="page-turn page-turn-next"
                aria-label="Next page"
                title="Next page"
                disabled={atEnd}
                onClick={() => void navigate("next")}
              >
                ›
              </button>
            </>
          )}

          {!loading && !error && (
            <SelectionTools
              open={openTool}
              selection={selection}
              clear={clearSelection}
              save={notes.add}
            />
          )}
          <ReadingHint
            enabled={
              !!preferences.adaptive &&
              companion.connected &&
              !panel &&
              !dock &&
              !selection &&
              !message &&
              !loading &&
              !error
            }
            position={position}
            words={words}
            ask={() => openTool("Ask")}
            notify={notify}
          />
          {message && (
            <div className="reader-toast" role="status">
              {message}
            </div>
          )}
        </div>
        {dock && rendition && (
          <Companion
            key={
              dock.tool +
              dock.source.position +
              dock.source.context.selectedText
            }
            {...companion}
            saveScan={(text) =>
              notes.add(
                "note",
                {
                  cfi: dock.source.position,
                  chapterTitle: dock.source.context.chapterTitle,
                  text: "Scanned page",
                },
                text,
              )
            }
            source={dock.source}
            initial={dock.tool}
            rendition={rendition}
            close={() => setDock(null)}
          />
        )}
        {panel === "appearance" && (
          <ReaderAppearancePanel
            ambient={ambient}
            toggleAmbient={() =>
              void invoke("ambient", { enabled: !ambient })
                .then(() => setAmbient(!ambient))
                .catch(() => notify("Could not open the audio output."))
            }
            preferences={preferences}
            onChange={onPreferencesChange}
            onClose={() => changePanel(null)}
          />
        )}
      </div>
    </div>
  );
}
