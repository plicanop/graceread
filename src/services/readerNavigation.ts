import type { Book, Contents, Location, Rendition } from "epubjs";
import type { TocEntry } from "../types";
import { findTocIndex, flattenToc, getContentsList } from "./epub";

export function readingOrder(book: Book): TocEntry[] {
  const entries = flattenToc(book.navigation.toc ?? []);
  const usable = entries.filter((entry) => book.spine.get(entry.href));
  if (usable.length) return usable;

  const sections: TocEntry[] = [];
  // Use the spine as a fallback for books with no usable navigation document.
  book.spine.each((section: ReturnType<Book["spine"]["get"]>) => {
    if (section.linear) {
      sections.push({
        href: section.href,
        label: `Section ${sections.length + 1}`,
        depth: 0,
      });
    }
  });
  return sections;
}

export function chapterAt(
  toc: TocEntry[],
  rendition: Rendition,
  location: Location,
) {
  const { index, href } = location.start;
  const section = rendition.book.spine.get(index);
  const first = findTocIndex(toc, href);
  let active = first;
  let firstOnPage: number | undefined;

  // Several chapter headings can share one XHTML file. Compare their anchors
  // with the end of the visible page instead of matching the filename alone.
  if (
    first >= 0 &&
    toc[first + 1] &&
    rendition.book.spine.get(toc[first + 1].href)?.index === index
  ) {
    const contents = getContentsList(rendition);
    const current = contents.find((content) => content.sectionIndex === index);
    for (let i = first; current && i < toc.length; i++) {
      if (rendition.book.spine.get(toc[i].href)?.index !== index) break;
      const fragment = toc[i].href.split("#")[1];
      if (!fragment) continue;
      const anchor = current.document.getElementById(
        decodeURIComponent(fragment),
      );
      if (!anchor) continue;
      // Several headings can also fit on the same page. A previous-chapter
      // click should not repeatedly navigate to that very same page.
      const bounds = current.window.frameElement
        ?.closest(".reader-viewer")
        ?.getBoundingClientRect();
      const frame = current.window.frameElement?.getBoundingClientRect();
      if (frame && bounds) {
        const rect = anchor.getBoundingClientRect();
        const x = rect.left + frame.left;
        const y = rect.top + frame.top;
        if (
          x >= bounds.left &&
          x < bounds.right &&
          y >= bounds.top &&
          y < bounds.bottom
        )
          firstOnPage ??= i;
      }
      const cfi = current.cfiFromNode(anchor);
      if (rendition.epubcfi.compare(cfi, location.end.cfi) > 0) break;
      active = i;
    }
  }

  return {
    active,
    title: toc[active]?.label || href.split("/").pop() || "Untitled section",
    previous: toc[(firstOnPage ?? active) - 1]?.href ?? section?.prev()?.href,
    next:
      (active >= 0 ? toc[active + 1]?.href : undefined) ??
      section?.next()?.href,
  };
}

// A split paragraph can start on the preceding spread. epub.js sometimes
// maps its leading space instead of the first visible word (notably in WebKit).
export function visiblePageCfi(
  rendition: Rendition,
  location: Location,
  viewer: HTMLElement,
) {
  const { cfi, index, displayed } = location.start;
  if (!cfi || displayed.page === 1) return cfi;
  const content = getContentsList(rendition).find(
    (item) => item.sectionIndex === index,
  );
  const frame = content?.window.frameElement;
  if (!content || !frame) return cfi;
  const range = content.range(cfi);
  const node = range?.startContainer;
  if (!node || node.nodeType !== Node.TEXT_NODE) return cfi;
  const bounds = viewer.getBoundingClientRect();
  const offset = frame.getBoundingClientRect().left;
  const walker = content.document.createTreeWalker(
    content.document.body,
    NodeFilter.SHOW_TEXT,
  );
  walker.currentNode = node;
  let start = range.startOffset;
  // Restrict correction to the nearby text around the mapped column break.
  let remaining = 128;
  do {
    const current = walker.currentNode;
    const text = current.textContent ?? "";
    const words = /\S+/g;
    words.lastIndex = start;
    let word;
    while ((word = words.exec(text))) {
      if (--remaining < 0) return cfi;
      range.setStart(current, word.index);
      range.setEnd(current, Math.min(word.index + 2, text.length));
      const rect = range.getBoundingClientRect();
      const x = offset + rect.left;
      if (rect.width && x >= bounds.left && x < bounds.right) {
        range.collapse(true);
        return content.cfiFromRange(range);
      }
    }
    start = 0;
  } while (walker.nextNode());
  return cfi;
}

export function progressAt(book: Book, location: Location, indexed: boolean) {
  if (location.atEnd) return 100;
  if (location.atStart) return 0;
  const { cfi, index, displayed } = location.start;
  const percentage =
    indexed && cfi ? book.locations.percentageFromCfi(cfi) : null;
  const size = book.spine.last().index + 1;
  const withinSection = (displayed.page - 1) / Math.max(1, displayed.total);
  const fraction = percentage ?? (index + withinSection) / size;
  return Math.min(99, Math.max(0, Math.round(fraction * 100)));
}

export type PageDirection = "prev" | "next";

export function pageKey(event: KeyboardEvent): PageDirection | undefined {
  if (
    event.defaultPrevented ||
    event.altKey ||
    event.ctrlKey ||
    event.metaKey ||
    event.shiftKey
  )
    return;
  const target = event.target as HTMLElement | null;
  if (
    target?.isContentEditable ||
    target?.closest?.("input, textarea, select, [role=slider]")
  )
    return;
  const doc = event.currentTarget as Document;
  if (doc.getSelection()?.toString()) return;
  if (event.key === "ArrowLeft" || event.key === "PageUp") return "prev";
  if (event.key === "ArrowRight" || event.key === "PageDown") return "next";
}

// WebKit blocks even parent-registered event handlers inside a script-free
// sandbox (WebKit 218086). Keep the sandbox intact and focus the outer viewer.
export function needsHostFocus(contents: Contents) {
  const doc = contents.document;
  let received = false;
  const receive = () => {
    received = true;
  };
  doc.addEventListener("reader-focus-probe", receive);
  doc.dispatchEvent(new Event("reader-focus-probe"));
  doc.removeEventListener("reader-focus-probe", receive);
  return !received;
}

export function keepViewerFocus(viewer: HTMLElement) {
  function onBlur() {
    requestAnimationFrame(() => {
      const target = document.activeElement;
      if (target instanceof HTMLIFrameElement && viewer.contains(target)) {
        viewer.focus({ preventScroll: true });
      }
    });
  }
  window.addEventListener("blur", onBlur);
  return () => window.removeEventListener("blur", onBlur);
}
