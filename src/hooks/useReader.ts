import { useEffect, useRef, useState } from "react";
import ePub from "epubjs";
import type { Book, Contents, Location, Rendition } from "epubjs";

import {
  applyReaderPreferences,
  extractCurrentChapterText,
  findFirstReadableHref,
  styleChapter,
  prepareChapter,
  getContentsList,
} from "../services/epub";
import {
  chapterAt,
  keepViewerFocus,
  needsHostFocus,
  pageKey,
  progressAt,
  visiblePageCfi,
  readingOrder,
  type PageDirection,
} from "../services/readerNavigation";
import { readBookFile } from "../services/library";
import type {
  BookMeta,
  BookProgress,
  ReaderPreferences,
  ReadingContext,
  TocEntry,
} from "../types";

export interface Passage {
  text: string;
  cfi: string;
  chapterTitle: string;
}

export function useReader(
  book: BookMeta,
  preferences: ReaderPreferences,
  onContextChange: (context: ReadingContext) => void,
  onProgress: (id: string, progress: BookProgress) => void,
) {
  const viewerRef = useRef<HTMLDivElement>(null);
  const renditionRef = useRef<Rendition | null>(null);
  const preferencesRef = useRef(preferences);
  const onContextChangeRef = useRef(onContextChange);
  const onProgressRef = useRef(onProgress);
  const locationRef = useRef(book.location);
  const [rendition, setRendition] = useState<Rendition | null>(null);
  const [selection, setSelection] = useState<Passage | null>(null);
  const [position, setPosition] = useState("");
  const scrolling = preferences.mode === "continuous";
  preferencesRef.current = preferences;
  onContextChangeRef.current = onContextChange;
  onProgressRef.current = onProgress;

  const [toc, setToc] = useState<TocEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [reloadToken, setReloadToken] = useState(0);
  const [progressLabel, setProgressLabel] = useState("");
  const [atStart, setAtStart] = useState(true);
  const [atEnd, setAtEnd] = useState(false);

  const [chapter, setChapter] = useState<ReturnType<typeof chapterAt>>();

  function clearSelection() {
    const current = renditionRef.current;
    if (current)
      for (const content of getContentsList(current)) {
        content.window?.getSelection()?.removeAllRanges();
      }
    setSelection(null);
  }

  useEffect(() => {
    if (!rendition || !chapter || !position) return;
    onContextChangeRef.current({
      bookId: book.id,
      bookTitle: book.title,
      chapterTitle: chapter.title,
      chapterText: extractCurrentChapterText(rendition),
      currentCfi: position,
      spineIndex: rendition.location?.start.index,
      selectedText: selection?.text.slice(0, 3000) ?? "",
      selectedCfi: selection?.cfi,
    });
  }, [rendition, chapter, position, selection, book.id, book.title]);

  // WebKit suppresses selection events from script-free EPUB frames. Read
  // only the active rendition's selection and leave the book sandbox intact.
  useEffect(() => {
    if (!rendition) return;
    let lastCfi = selection?.cfi ?? "";
    const timer = window.setInterval(() => {
      if (document.hidden || !rendition.book) return;
      for (const content of getContentsList(rendition)) {
        const selected = content.window?.getSelection();
        if (!selected?.rangeCount || selected.isCollapsed) continue;
        const text = selected.toString().trim();
        if (!text) continue;
        const cfi = content.cfiFromRange(selected.getRangeAt(0));
        if (lastCfi !== cfi) {
          lastCfi = cfi;
          const heading = toc.find(
            (item) =>
              rendition.book.spine.get(item.href)?.index ===
              content.sectionIndex,
          );
          setSelection({
            text,
            cfi,
            chapterTitle:
              content.sectionIndex === rendition.location?.start.index
                ? (chapter?.title ?? "")
                : (heading?.label ?? ""),
          });
        }
        return;
      }
      if (lastCfi) {
        lastCfi = "";
        setSelection(null);
      }
    }, 180);
    return () => window.clearInterval(timer);
  }, [rendition, toc, chapter?.title]);

  async function navigate(target: PageDirection | { href: string }) {
    const rendition = renditionRef.current;
    if (!rendition) return;
    if (typeof target === "string" || target.href !== locationRef.current)
      clearSelection();
    if (target === "next" && rendition.location?.atEnd) return;
    if (target === "prev" && rendition.location?.atStart) return;

    try {
      if (typeof target === "string") {
        await rendition[target]();
      } else {
        await rendition.display(target.href);
      }
    } catch {
      if (renditionRef.current === rendition) {
        setError("Could not navigate to this part of the book.");
      }
    }
  }

  useEffect(() => {
    const currentBook = book;
    let cancelled = false;
    let activeBook: Book | undefined;
    let indexing: "pending" | "ready" | "failed" = "pending";
    let releaseFocus: (() => void) | undefined;
    let lastProgress: BookProgress | undefined;

    setLoading(true);
    setError("");
    setToc([]);
    setRendition(null);
    setSelection(null);
    setPosition("");
    setChapter(undefined);
    setProgressLabel("");
    setAtStart(true);
    setAtEnd(false);
    function onKey(event: KeyboardEvent) {
      const direction = pageKey(event);
      if (!direction || cancelled || !renditionRef.current?.location?.start)
        return;
      event.preventDefault();
      void navigate(direction);
    }

    async function open() {
      const data = await readBookFile(currentBook.id);
      if (cancelled) return;
      const epubBook = ePub(data);
      activeBook = epubBook;
      await epubBook.ready;
      if (cancelled) return;

      const entries = readingOrder(epubBook);
      setToc(entries);
      const container = viewerRef.current;
      if (!container) throw new Error("The reader view is not available.");

      epubBook.spine.hooks.content.register((doc: Document) =>
        prepareChapter(doc, preferencesRef.current),
      );
      const rendition = epubBook.renderTo(container, {
        width: container.clientWidth,
        height: container.clientHeight,
        flow: scrolling ? "scrolled" : "paginated",
        manager: scrolling ? "continuous" : "default",
        spread: "auto",
        minSpreadWidth: 900,
        allowScriptedContent: false,
      });
      renditionRef.current = rendition;
      rendition.on("displayerror", () => {
        if (!cancelled) {
          setLoading(false);
          setError("Could not load this section of the book.");
        }
      });
      rendition.hooks.content.register((contents: Contents) => {
        if (cancelled) return;
        styleChapter(contents, preferencesRef.current);
        if (needsHostFocus(contents)) {
          releaseFocus ??= keepViewerFocus(container);
        } else {
          contents.document.addEventListener("keydown", onKey);
        }
      });

      rendition.on("relocated", (location: Location) => {
        if (cancelled) return;
        const chapter = chapterAt(entries, rendition, location);
        setChapter(chapter);
        const scroller = container.querySelector(".epub-container");
        if (scrolling && scroller) {
          // In scroll mode epub.js rounds up to whole pages, including the last partial page.
          location.atStart =
            location.start.index === epubBook.spine.first().index &&
            scroller.scrollTop <= 1;
          location.atEnd =
            location.end.index === epubBook.spine.last().index &&
            scroller.scrollTop + scroller.clientHeight >=
              scroller.scrollHeight - 2;
        }
        setAtStart(Boolean(location.atStart));
        setAtEnd(Boolean(location.atEnd));

        const cfi = scrolling
          ? location.start.cfi
          : visiblePageCfi(rendition, location, container);
        if (cfi) {
          // epub.js uses this anchor again on container resizes.
          location.start.cfi = cfi;
          locationRef.current = cfi;
          setPosition(cfi);
        }
        const { page, total } = location.start.displayed;
        const end = location.end.displayed.page;
        const pages = page === end ? String(page) : `${page}–${end}`;
        const pct =
          indexing === "pending" && !location.atEnd
            ? null
            : progressAt(epubBook, location, indexing === "ready");
        const sectionLabel = `${pages} / ${total}`;
        setProgressLabel(
          scrolling
            ? pct === null
              ? "…"
              : `${pct}%`
            : pct === null
              ? sectionLabel
              : `${sectionLabel} · ${pct}%`,
        );
        // Persist immediately so navigating back to Library cannot cancel a pending save.
        const percentage = pct ?? currentBook.progress ?? 0;
        if (
          cfi &&
          (cfi !== lastProgress?.location ||
            percentage !== lastProgress.percentage)
        ) {
          lastProgress = { location: cfi, percentage };
          onProgressRef.current(currentBook.id, lastProgress);
        }
      });

      let restored = false;
      if (locationRef.current) {
        try {
          await rendition.display(locationRef.current);
          restored = true;
        } catch {
          // The saved section may no longer exist in a re-imported edition.
        }
      }
      if (!restored && !cancelled) {
        const start = await findFirstReadableHref(epubBook);
        if (cancelled) return;
        await rendition.display(start);
      }
      if (cancelled) return;
      setLoading(false);
      setRendition(rendition);
      document.addEventListener("keydown", onKey);

      // Avoid reporting a spine-based percentage while the text index is incomplete.
      try {
        await epubBook.locations.generate(1600);
        indexing = "ready";
      } catch {
        indexing = "failed";
      }
      if (!cancelled) await rendition.reportLocation();
    }

    void open().catch((openError) => {
      if (cancelled) return;
      setError(
        openError instanceof Error
          ? openError.message
          : "Could not open this EPUB file.",
      );
      setLoading(false);
    });

    return () => {
      cancelled = true;
      document.removeEventListener("keydown", onKey);
      releaseFocus?.();
      renditionRef.current = null;
      // Book.destroy also disposes of its rendition.
      activeBook?.destroy();
    };
  }, [book.id, reloadToken, scrolling]);

  useEffect(() => {
    const rendition = renditionRef.current;
    if (!rendition) return;
    const cfi = locationRef.current;
    applyReaderPreferences(rendition, preferences);
    if (cfi) void navigate({ href: cfi });
  }, [preferences]);

  useEffect(() => {
    const container = viewerRef.current;
    if (!container || !book) return;

    const observer = new ResizeObserver(() => {
      const rendition = renditionRef.current;
      const rect = container.getBoundingClientRect();
      if (rendition?.location && rect.width > 0 && rect.height > 0) {
        rendition.resize(rect.width, rect.height);
      }
    });

    observer.observe(container);
    return () => observer.disconnect();
  }, [book.id, reloadToken, scrolling]);

  return {
    viewerRef,
    rendition,
    toc,
    chapter,
    position,
    selection,
    clearSelection,
    navigate,
    loading,
    error,
    progressLabel,
    atStart,
    atEnd,
    retry: () => setReloadToken((value) => value + 1),
  };
}
