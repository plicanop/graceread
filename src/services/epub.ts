import { EpubCFI } from "epubjs";
import type { Book, Contents, NavItem, Rendition } from "epubjs";

import type {
  ReaderPreferences,
  ReaderTheme,
  SearchResult,
  TocEntry,
} from "../types";

export const MAX_CHAPTER_CONTEXT_CHARS = 6000;
const MAX_BOOK_SUMMARY_CHARS = 600_000;

interface SpineSectionLike {
  index: number;
  href: string;
  linear?: boolean;
  idref?: string;
  properties?: string[];
  document?: Document;
  contents?: Element;
  load: (request?: unknown) => Promise<unknown>;
  unload: () => void;
  find?: (query: string) => Array<{ cfi: string; excerpt: string }>;
  search?: (query: string) => Array<{ cfi: string; excerpt: string }>;
}

interface SpineLike {
  spineItems?: SpineSectionLike[];
  first?: () => SpineSectionLike;
}

interface BookInternals {
  spine?: SpineLike;
  load?: (path: string) => Promise<Document>;
}

function getSpineSections(book: Book): SpineSectionLike[] {
  const internals = book as unknown as BookInternals;
  return internals.spine?.spineItems ?? [];
}

export function flattenToc(
  items: NavItem[],
  depth = 0,
  result: TocEntry[] = [],
): TocEntry[] {
  for (const item of items) {
    if (item.href) {
      result.push({
        href: item.href,
        label: item.label?.trim() || "Untitled section",
        depth,
      });
    }
    if (item.subitems?.length) {
      flattenToc(item.subitems, depth + 1, result);
    }
  }
  return result;
}

function normalizeHref(href: string): string {
  return decodeURIComponent(href.split("#")[0]).replace(/^\.\//, "");
}

export function findTocIndex(toc: TocEntry[], href: string): number {
  const target = normalizeHref(href);
  if (!target) return -1;

  return toc.findIndex((entry) => {
    const candidate = normalizeHref(entry.href);
    return (
      candidate === target ||
      candidate.endsWith(`/${target}`) ||
      target.endsWith(`/${candidate}`)
    );
  });
}

function chapterTitleForHref(href: string, toc: TocEntry[]): string {
  const index = findTocIndex(toc, href);
  if (index >= 0) return toc[index].label;
  const file = decodeURIComponent(href.split("#")[0].split("/").pop() ?? "");
  return file || "Unknown chapter";
}

function normalizeExtractedText(value: string): string {
  return value
    .replace(/\r\n?/g, "\n")
    .replace(/[ \t]+\n/g, "\n")
    .replace(/[ \t]{2,}/g, " ")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

export function getContentsList(rendition: Rendition): Contents[] {
  const raw = rendition.getContents() as unknown;
  return Array.isArray(raw)
    ? (raw as Contents[])
    : raw
      ? [raw as Contents]
      : [];
}

export function extractCurrentChapterText(
  rendition: Rendition,
  maxChars = MAX_CHAPTER_CONTEXT_CHARS,
): string {
  const text = normalizeExtractedText(
    getContentsList(rendition)
      .filter(
        (content) => content.sectionIndex === rendition.location?.start.index,
      )
      .map((content) => {
        const body = content.document?.body;
        return body?.innerText || body?.textContent || "";
      })
      .join("\n\n"),
  );
  return maxChars > 0 ? text.slice(0, maxChars) : text;
}

export function extractCurrentChapterFullText(rendition: Rendition): string {
  return extractCurrentChapterText(rendition, 0);
}

function documentText(document: Document | undefined): string {
  const body = document?.body;
  if (!body) return "";
  const blocks = Array.from(
    body.querySelectorAll("p, h1, h2, h3, h4, h5, h6, li, blockquote, pre"),
  );
  const blockText = blocks
    .map((element) => element.textContent?.replace(/\s+/g, " ").trim() ?? "")
    .filter(Boolean);
  if (blockText.length > 0) {
    return normalizeExtractedText(blockText.join("\n\n"));
  }
  return normalizeExtractedText(body.textContent ?? "");
}

export async function findFirstReadableHref(
  book: Book,
): Promise<string | undefined> {
  const body = book.navigation.landmarks?.find(
    (item) => item.type === "bodymatter",
  );
  if (body?.href && book.spine.get(body.href)?.linear) return body.href;

  const sections = getSpineSections(book).filter(
    (section) => section.linear !== false,
  );
  const loader = book.load.bind(book);
  let fallback: string | undefined;
  // Limit probing on image-only books and leave all earlier sections reachable.
  for (const section of sections.slice(0, 24)) {
    const label = [
      section.href,
      section.idref,
      ...(section.properties ?? []),
    ].join(" ");
    if (
      /(?:^|[\s/_.-])(?:cover(?:page)?|title-?page|copyright|toc|nav)(?:[\s/_.-]|$)/i.test(
        label,
      )
    )
      continue;
    try {
      await section.load(loader);
      const doc = section.document;
      if (!doc?.body) continue;
      const text = documentText(doc);
      if (!text) continue;
      fallback ??= section.href;
      const prose = Array.from(
        doc.body.querySelectorAll("p, blockquote, pre"),
      ).some((block) => (block.textContent?.trim().length ?? 0) >= 100);
      if (
        prose ||
        (text.length >= 200 &&
          !doc.body.querySelector("nav, table, [role=doc-toc]"))
      ) {
        return section.href;
      }
    } catch {
      // A damaged front-matter file should not prevent opening the book.
    } finally {
      section.unload();
    }
  }
  return fallback ?? sections[0]?.href;
}

export async function searchBook(
  book: Book,
  query: string,
  toc: TocEntry[],
  options: { currentSpineIndex?: number; maxResults?: number } = {},
): Promise<SearchResult[]> {
  const needle = query.trim();
  if (!needle) return [];
  const maxResults = options.maxResults ?? 80;
  const internals = book as unknown as BookInternals;
  const loader = internals.load?.bind(book);
  if (!loader) return [];
  const results: SearchResult[] = [];
  const seen = new Set<string>();

  for (let index = 0; index < getSpineSections(book).length; index += 1) {
    if (results.length >= maxResults) break;
    const section = getSpineSections(book)[index];
    if (!section || section.linear === false) continue;
    try {
      await section.load(loader);
      const matches: Array<{ cfi: string; excerpt: string }> = [];
      try {
        if (section.find) matches.push(...section.find(needle));
      } catch {
        // Fall through to the multi-node search below.
      }
      try {
        if (section.search) matches.push(...section.search(needle));
      } catch {
        // Ignore individual section search failures.
      }
      const chapterTitle = chapterTitleForHref(section.href ?? "", toc);
      for (const match of matches) {
        if (!match.cfi || seen.has(match.cfi)) continue;
        // Section.find also visits the document head, including reader styles.
        const doc = section.document;
        if (
          !doc?.body ||
          !doc.body.contains(
            new EpubCFI(match.cfi).toRange(doc)?.startContainer,
          )
        )
          continue;
        seen.add(match.cfi);
        results.push({
          cfi: match.cfi,
          excerpt: normalizeExtractedText(match.excerpt ?? "").slice(0, 240),
          chapterTitle,
          spineIndex: section.index ?? index,
        });
        if (results.length >= maxResults) break;
      }
      if (section.index !== options.currentSpineIndex) {
        section.unload();
      }
    } catch {
      if (section.index !== options.currentSpineIndex) {
        section.unload();
      }
    }
  }
  return results;
}

export async function extractBookTextUpTo(
  book: Book,
  currentIndex: number,
  currentSectionText = "",
): Promise<string> {
  const internals = book as unknown as BookInternals;
  const loader = internals.load?.bind(book);
  const sections = getSpineSections(book);
  if (!loader || sections.length === 0) return currentSectionText.trim();

  const limit = Math.min(
    currentIndex >= 0 ? currentIndex : sections.length - 1,
    sections.length - 1,
  );
  const parts: string[] = [];
  let total = 0;

  for (let index = 0; index <= limit; index += 1) {
    const section = sections[index];
    if (!section || section.linear === false) continue;
    let text = "";
    if (index === limit && currentSectionText.trim()) {
      text = normalizeExtractedText(currentSectionText);
    } else {
      try {
        await section.load(loader);
        text = documentText(section.document);
        if (index !== currentIndex) section.unload();
      } catch {
        if (index !== currentIndex) section.unload();
      }
    }
    if (!text) continue;
    parts.push(text);
    total += text.length;
    if (total >= MAX_BOOK_SUMMARY_CHARS) break;
  }
  return parts.join("\n\n").slice(0, MAX_BOOK_SUMMARY_CHARS);
}

const THEME_PALETTES: Record<
  ReaderTheme,
  {
    background: string;
    text: string;
    link: string;
    selection: string;
    selectionText: string;
  }
> = {
  light: {
    background: "#ffffff",
    text: "#20201d",
    link: "#33413a",
    selection: "#d6d6d0",
    selectionText: "#111111",
  },
  sepia: {
    background: "#f4ecd8",
    text: "#3a3024",
    link: "#6a4d2e",
    selection: "#d9c6a0",
    selectionText: "#2b2218",
  },
  dark: {
    background: "#181818",
    text: "#d3d3ce",
    link: "#b8c5b8",
    selection: "#4a4a45",
    selectionText: "#f4f4ef",
  },
};

function buildReaderCss(preferences: ReaderPreferences): string {
  const palette = THEME_PALETTES[preferences.theme];
  const paragraphSpacing = `${preferences.paragraphSpacing}em`;

  return `
    html, body {
      background-color: ${palette.background} !important;
      color: ${palette.text} !important;
    }
    body {
      font-family: ${preferences.fontFamily} !important;
      font-size: ${preferences.fontSize}px !important;
      line-height: ${preferences.lineHeight} !important;
      margin: 0 !important;
      max-width: none !important;
    }
    p, li, blockquote, dd, dt {
      line-height: ${preferences.lineHeight} !important;
    }
    p {
      margin: 0 0 ${paragraphSpacing} !important;
    }
    h1, h2, h3, h4, h5, h6 {
      color: ${palette.text} !important;
      line-height: 1.25 !important;
    }
    a, a * {
      color: ${palette.link} !important;
    }
    img, svg, image {
      max-width: 100% !important;
      height: auto;
    }
    ::selection {
      background: ${palette.selection} !important;
      color: ${palette.selectionText} !important;
    }
  `;
}

// The first layout is also where epub.js translates a saved CFI into a
// column offset. Apply typography before that measurement, even on reopen.
export function prepareChapter(doc: Document, preferences: ReaderPreferences) {
  if (!doc.head) return;
  const style = doc.createElementNS("http://www.w3.org/1999/xhtml", "style");
  style.id = "epubjs-inserted-css-graceread";
  style.textContent = buildReaderCss(preferences);
  doc.head.appendChild(style);
}

export function applyReaderPreferences(
  rendition: Rendition,
  preferences: ReaderPreferences,
): void {
  for (const content of getContentsList(rendition)) {
    styleChapter(content, preferences);
  }
}

export function styleChapter(
  content: Contents,
  preferences: ReaderPreferences,
) {
  content.addStylesheetCss(buildReaderCss(preferences), "graceread");
  // WebKit does not report a change in column count as a document resize.
  content.emit("expand");
}
