import type { Rendition } from "epubjs";
import type { BookMeta, TocEntry } from "../types";
import type { Passage } from "../hooks/useReader";
import { getContentsList } from "./epub";

export type Tool = "Ask" | "Summary" | "Translate" | "Recall";
export type Source = ReturnType<typeof snapshot>;

// Capture the page before opening the dock changes the pagination.
export function snapshot(
  book: BookMeta,
  rendition: Rendition,
  toc: TocEntry[],
  active: number,
  title: string,
  position: string,
  selection: Passage | null,
) {
  const { start, end } = rendition.location;
  const contents = getContentsList(rendition);
  const content = contents.find((c) => c.sectionIndex === start.index);
  if (!content) throw Error("Wait for the page to load.");
  const doc = content.document;
  const body = doc.body;
  const range = doc.createRange();
  range.selectNodeContents(body);
  const anchor = (entry?: TocEntry) => {
    if (!entry || rendition.book.spine.get(entry.href)?.index !== start.index)
      return null;
    const id = entry.href.split("#")[1];
    return id ? doc.getElementById(decodeURIComponent(id)) : null;
  };
  const first = anchor(toc[active]);
  const next = active >= 0 ? anchor(toc[active + 1]) : null;
  if (first) range.setStartBefore(first);
  if (next) range.setEndBefore(next);
  const chapter = range.toString().trim();
  const remaining = range.cloneRange();
  const current = content.range(position);
  if (
    current &&
    remaining.comparePoint(current.startContainer, current.startOffset) === 0
  )
    remaining.setStart(current.startContainer, current.startOffset);
  const minutes = Math.ceil(
    (remaining.toString().match(/\S+/g)?.length ?? 0) / 220,
  );
  const visible: string[] = [];
  let prefix: string | null = null;
  for (const part of contents) {
    if (part.sectionIndex < start.index || part.sectionIndex > end.index)
      continue;
    const page = part.document.createRange();
    page.selectNodeContents(part.document.body);
    if (part.sectionIndex === end.index) {
      const last = part.range(end.cfi);
      if (!last || !part.document.body.contains(last.endContainer)) continue;
      page.setEnd(last.endContainer, last.endOffset);
      prefix = page.toString();
    }
    if (part.sectionIndex === start.index) {
      const begin = part.range(position);
      if (!begin) continue;
      page.setStart(begin.startContainer, begin.startOffset);
    }
    visible.push(page.toString().trim());
  }
  const view = visible.join("\n\n").trim();
  const selectedText = selection?.text ?? "";
  const offset = Math.max(
    0,
    chapter.indexOf((selectedText || view).slice(0, 70)),
  );
  const near = chapter.slice(Math.max(0, offset - 3200), offset + 5200);
  return {
    book,
    index: end.index,
    minutes,
    prefix,
    position,
    passageCfi: selection?.cfi ?? position,
    chapter,
    view,
    context: {
      bookTitle: book.title,
      chapterTitle: selection?.chapterTitle || title,
      chapterText: near,
      selectedText,
    },
  };
}
