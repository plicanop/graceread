import { useEffect, useRef, useState } from "react";
import ePub from "epubjs";
import type { Book, Contents, Location, Rendition } from "epubjs";

import {
  applyReaderPreferences,
  extractCurrentChapterText,
  findTocIndex,
  flattenToc,
  registerReaderThemes,
} from "../services/epub";
import { readBookFile } from "../services/library";
import type {
  BookMeta,
  BookProgress,
  ReaderPreferences,
  ReaderTheme,
  ReadingContext,
  TocEntry,
} from "../types";

interface ReaderProps {
  book: BookMeta | null;
  preferences: ReaderPreferences;
  onPreferencesChange: (preferences: ReaderPreferences) => void;
  onOpenLibrary: () => void;
  onContextChange: (context: ReadingContext | null) => void;
  onProgress: (bookId: string, progress: BookProgress) => void;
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

function resolveChapterTitle(href: string, toc: TocEntry[]): string {
  const index = findTocIndex(toc, href);
  if (index >= 0) return toc[index].label;

  const file = decodeURIComponent(href.split("#")[0].split("/").pop() ?? "");
  return file || "Unknown chapter";
}

export default function Reader({
  book,
  preferences,
  onPreferencesChange,
  onOpenLibrary,
  onContextChange,
  onProgress,
}: ReaderProps) {
  const viewerRef = useRef<HTMLDivElement>(null);
  const renditionRef = useRef<Rendition | null>(null);
  const tocRef = useRef<TocEntry[]>([]);
  const preferencesRef = useRef(preferences);
  const onContextChangeRef = useRef(onContextChange);
  const onProgressRef = useRef(onProgress);
  const chapterTitleRef = useRef("");
  const chapterTextRef = useRef("");
  const selectedTextRef = useRef("");
  const saveTimerRef = useRef<number | null>(null);

  preferencesRef.current = preferences;
  onContextChangeRef.current = onContextChange;
  onProgressRef.current = onProgress;

  const [toc, setToc] = useState<TocEntry[]>([]);
  const [tocOpen, setTocOpen] = useState(false);
  const [appearanceOpen, setAppearanceOpen] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [reloadToken, setReloadToken] = useState(0);
  const [chapterTitle, setChapterTitle] = useState("");
  const [currentTocIndex, setCurrentTocIndex] = useState(-1);
  const [percentage, setPercentage] = useState(
    Math.round(Math.max(0, Math.min(100, book?.progress ?? 0))),
  );
  const [atStart, setAtStart] = useState(true);
  const [atEnd, setAtEnd] = useState(false);
  const [selectedText, setSelectedText] = useState("");

  useEffect(() => {
    if (!book) {
      onContextChangeRef.current(null);
      return;
    }

    const currentBook = book;
    let cancelled = false;
    let activeBook: Book | null = null;
    let activeRendition: Rendition | null = null;

    setLoading(true);
    setError("");
    setToc([]);
    setTocOpen(false);
    setSelectedText("");
    setChapterTitle("");
    setCurrentTocIndex(-1);
    setPercentage(
      Math.round(Math.max(0, Math.min(100, currentBook.progress ?? 0))),
    );
    setAtStart(true);
    setAtEnd(false);
    tocRef.current = [];
    chapterTitleRef.current = "";
    chapterTextRef.current = "";
    selectedTextRef.current = "";

    function pushContext() {
      onContextChangeRef.current({
        bookId: currentBook.id,
        bookTitle: currentBook.title,
        chapterTitle: chapterTitleRef.current || "Unknown chapter",
        chapterText: chapterTextRef.current,
        selectedText: selectedTextRef.current,
      });
    }

    void (async () => {
      try {
        const data = await readBookFile(currentBook.id);
        if (cancelled) return;

        const epubBook = ePub(data);
        activeBook = epubBook;
        await epubBook.ready;
        if (cancelled) return;

        const navigation = await epubBook.loaded.navigation;
        if (cancelled) return;

        try {
          await epubBook.locations.generate(1600);
        } catch (locationsError) {
          console.warn(
            "Could not generate EPUB locations; using chapter progress:",
            locationsError,
          );
        }
        if (cancelled) return;

        const flatToc = flattenToc(navigation.toc ?? []);
        tocRef.current = flatToc;
        setToc(flatToc);

        const container = viewerRef.current;
        if (!container) {
          throw new Error("The reader view is not available.");
        }

        const rect = container.getBoundingClientRect();
        const rendition = epubBook.renderTo(container, {
          width: Math.max(1, rect.width),
          height: Math.max(1, rect.height),
          flow: "paginated",
          spread: "auto",
          minSpreadWidth: 900,
          allowScriptedContent: false,
        });

        activeRendition = rendition;
        renditionRef.current = rendition;
        registerReaderThemes(rendition);
        applyReaderPreferences(rendition, preferencesRef.current);

        rendition.hooks.content.register((contents: Contents) => {
          contents.document.addEventListener("keydown", (event: KeyboardEvent) => {
            if (
              event.defaultPrevented ||
              event.altKey ||
              event.ctrlKey ||
              event.metaKey
            ) {
              return;
            }

            const target = event.target as HTMLElement | null;
            if (
              target &&
              (target.tagName === "INPUT" ||
                target.tagName === "TEXTAREA" ||
                target.isContentEditable)
            ) {
              return;
            }

            const selection = contents.window.getSelection();
            if (selection && !selection.isCollapsed) return;

            if (event.key === "ArrowRight" || event.key === "PageDown") {
              event.preventDefault();
              void rendition.next();
            } else if (
              event.key === "ArrowLeft" ||
              event.key === "PageUp"
            ) {
              event.preventDefault();
              void rendition.prev();
            }
          });
        });

        rendition.on("relocated", (location: Location) => {
          if (cancelled) return;

          if (selectedTextRef.current) {
            const rawContents = rendition.getContents() as unknown;
            const contentsList = Array.isArray(rawContents)
              ? rawContents
              : rawContents
                ? [rawContents]
                : [];
            const stillSelected = contentsList.some(
              (content) =>
                (content.window.getSelection()?.toString().trim() ?? "")
                  .length > 0,
            );
            if (!stillSelected) {
              selectedTextRef.current = "";
              setSelectedText("");
            }
          }

          const href = location.start?.href ?? "";
          const title = resolveChapterTitle(href, flatToc);
          chapterTitleRef.current = title;
          chapterTextRef.current = extractCurrentChapterText(rendition);

          setChapterTitle(title);
          setCurrentTocIndex(findTocIndex(flatToc, href));
          setAtStart(Boolean(location.atStart));
          setAtEnd(Boolean(location.atEnd));

          const cfi = location.start?.cfi ?? "";
          const locationPercentage = cfi
            ? epubBook.locations.percentageFromCfi(cfi)
            : null;
          const spineLength =
            (epubBook.spine as unknown as { length?: number }).length ?? 0;
          const spineIndex = location.start?.index ?? -1;
          const displayed = location.start?.displayed;
          const fallbackProgress =
            spineLength > 0 && spineIndex >= 0
              ? ((spineIndex +
                  (displayed && displayed.total > 0
                    ? (displayed.page - 1) / displayed.total
                    : 0)) /
                  spineLength) *
                100
              : (currentBook.progress ?? 0);
          const pct = Math.round(
            Math.min(
              100,
              Math.max(
                0,
                typeof locationPercentage === "number" &&
                  Number.isFinite(locationPercentage)
                  ? locationPercentage * 100
                  : fallbackProgress,
              ),
            ),
          );
          setPercentage(pct);
          pushContext();

          if (saveTimerRef.current !== null) {
            window.clearTimeout(saveTimerRef.current);
          }

          if (cfi) {
            saveTimerRef.current = window.setTimeout(() => {
              if (!cancelled) {
                onProgressRef.current(currentBook.id, {
                  location: cfi,
                  percentage: pct,
                });
              }
            }, 350);
          }
        });

        rendition.on(
          "selected",
          (_cfiRange: string, contents: Contents) => {
            if (cancelled) return;

            const selection =
              contents.window.getSelection()?.toString().trim() ?? "";
            if (!selection) return;

            selectedTextRef.current = selection.slice(0, 3000);
            setSelectedText(selectedTextRef.current);
            pushContext();
          },
        );

        triedSavedLocation: {
          if (currentBook.location) {
            try {
              await rendition.display(currentBook.location);
              break triedSavedLocation;
            } catch (locationError) {
              console.warn(
                "Could not restore saved reading location:",
                locationError,
              );
            }
          }
          await rendition.display();
        }

        if (cancelled) return;
        setLoading(false);
      } catch (openError) {
        if (cancelled) return;
        console.error("EPUB open error:", openError);
        setError(
          openError instanceof Error
            ? openError.message
            : "Could not open this EPUB file.",
        );
        setLoading(false);
      }
    })();

    return () => {
      cancelled = true;
      if (saveTimerRef.current !== null) {
        window.clearTimeout(saveTimerRef.current);
        saveTimerRef.current = null;
      }

      if (renditionRef.current === activeRendition) {
        renditionRef.current = null;
      }
      activeRendition?.destroy();
      activeBook?.destroy();
    };
  }, [book?.id, reloadToken]);

  useEffect(() => {
    const rendition = renditionRef.current;
    if (!rendition) return;
    applyReaderPreferences(rendition, preferences);
  }, [preferences]);

  useEffect(() => {
    const container = viewerRef.current;
    if (!container || !book) return;

    const observer = new ResizeObserver(() => {
      const rendition = renditionRef.current;
      const rect = container.getBoundingClientRect();
      if (rendition && rect.width > 0 && rect.height > 0) {
        rendition.resize(rect.width, rect.height);
      }
    });

    observer.observe(container);
    return () => observer.disconnect();
  }, [book?.id, reloadToken]);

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
          <button type="button" className="button-primary" onClick={onOpenLibrary}>
            Open Library
          </button>
        </div>
      </div>
    );
  }

  function goToTocEntry(index: number) {
    const entry = tocRef.current[index];
    const rendition = renditionRef.current;
    if (!entry || !rendition) return;
    void rendition.display(entry.href);
  }

  function goPrevChapter() {
    if (currentTocIndex > 0) goToTocEntry(currentTocIndex - 1);
  }

  function goNextChapter() {
    if (tocRef.current.length === 0) return;
    if (currentTocIndex < 0) {
      goToTocEntry(0);
    } else if (currentTocIndex < tocRef.current.length - 1) {
      goToTocEntry(currentTocIndex + 1);
    }
  }

  function clearSelection() {
    selectedTextRef.current = "";
    setSelectedText("");
    if (book) {
      onContextChange({
        bookId: book.id,
        bookTitle: book.title,
        chapterTitle: chapterTitleRef.current || "Unknown chapter",
        chapterText: chapterTextRef.current,
        selectedText: "",
      });
    }
  }

  const canPrevChapter = currentTocIndex > 0;
  const canNextChapter =
    toc.length > 0 && currentTocIndex < toc.length - 1;

  return (
    <div className="reader-page">
      <header className="reader-toolbar">
        <div className="reader-toolbar-group">
          <button
            type="button"
            className={`toolbar-button${tocOpen ? " active" : ""}`}
            onClick={() => setTocOpen((open) => !open)}
            aria-expanded={tocOpen}
          >
            Contents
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
            onClick={goPrevChapter}
            disabled={!canPrevChapter}
            title="Previous chapter"
          >
            Prev chapter
          </button>
          <span className="reader-progress" aria-label="Reading progress">
            {percentage}%
          </span>
          <button
            type="button"
            className="toolbar-button"
            onClick={goNextChapter}
            disabled={!canNextChapter}
            title="Next chapter"
          >
            Next chapter
          </button>
          <span className="toolbar-divider" />
          <button
            type="button"
            className={`toolbar-button${appearanceOpen ? " active" : ""}`}
            onClick={() => setAppearanceOpen((open) => !open)}
            aria-expanded={appearanceOpen}
          >
            Appearance
          </button>
        </div>
      </header>

      <div className="reader-workspace">
        {tocOpen && (
          <aside className="reader-panel toc-panel" aria-label="Table of contents">
            <div className="reader-panel-header">
              <span className="section-label">Contents</span>
              <button
                type="button"
                className="panel-close"
                aria-label="Close table of contents"
                onClick={() => setTocOpen(false)}
              >
                ×
              </button>
            </div>
            {toc.length === 0 ? (
              <p className="panel-empty">This EPUB has no table of contents.</p>
            ) : (
              <nav className="toc-list">
                {toc.map((entry, index) => (
                  <button
                    key={`${entry.href}-${index}`}
                    type="button"
                    className={`toc-item${index === currentTocIndex ? " active" : ""}`}
                    style={{ paddingLeft: 12 + entry.depth * 12 }}
                    onClick={() => goToTocEntry(index)}
                  >
                    {entry.label}
                  </button>
                ))}
              </nav>
            )}
          </aside>
        )}

        <div className={`reader-stage reader-theme-${preferences.theme}`}>
          <div className="reader-viewer" ref={viewerRef} />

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
                onClick={() => setReloadToken((token) => token + 1)}
              >
                Try again
              </button>
            </div>
          )}

          {!loading && !error && (
            <>
              <button
                type="button"
                className="page-turn page-turn-prev"
                aria-label="Previous page"
                title="Previous page"
                disabled={atStart}
                onClick={() => void renditionRef.current?.prev()}
              >
                ‹
              </button>
              <button
                type="button"
                className="page-turn page-turn-next"
                aria-label="Next page"
                title="Next page"
                disabled={atEnd}
                onClick={() => void renditionRef.current?.next()}
              >
                ›
              </button>
            </>
          )}

          {selectedText && !loading && !error && (
            <div className="reader-selection-bar">
              <span>Passage selected — included in chat context</span>
              <button
                type="button"
                className="text-button"
                onClick={clearSelection}
              >
                Clear
              </button>
            </div>
          )}
        </div>

        {appearanceOpen && (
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
                onClick={() => setAppearanceOpen(false)}
              >
                ×
              </button>
            </div>

            <div className="appearance-controls">
              <div className="control-field">
                <span className="control-label">Theme</span>
                <div className="theme-options">
                  {THEME_OPTIONS.map((theme) => (
                    <button
                      key={theme.id}
                      type="button"
                      className={`theme-option${preferences.theme === theme.id ? " active" : ""}`}
                      aria-pressed={preferences.theme === theme.id}
                      onClick={() =>
                        onPreferencesChange({
                          ...preferences,
                          theme: theme.id,
                        })
                      }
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
                    onPreferencesChange({
                      ...preferences,
                      fontFamily: event.target.value,
                    })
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
                    onPreferencesChange({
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
                    onPreferencesChange({
                      ...preferences,
                      lineHeight: Number(event.target.value),
                    })
                  }
                />
              </div>
            </div>
          </aside>
        )}
      </div>
    </div>
  );
}
