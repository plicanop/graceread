import type { Scope } from "./jobs";
import type { CompositionScope } from "./editions";
import { localError, type Source } from "./library";

export function composition(scope: Scope): scope is CompositionScope {
  return scope.kind === "composeFull" || scope.kind === "composeChapter";
}

export function pages(first: number, count: number) {
  return count === 1 ? "Page " + first : "Pages " + first + "–" + (first + count - 1);
}

export function scopeLabel(scope: CompositionScope, doc?: Source) {
  if (scope.kind === "composeFull") return "Full document";
  const chapter = doc?.eligibility?.chapters[scope.chapterIndex];
  return (chapter?.title || "Chapter " + (scope.chapterIndex + 1)) + " · " +
    pages(scope.firstPage, scope.pageCount);
}

export function unavailable(doc: Source) {
  const info = doc.eligibility;
  if (info?.triage === "full" || (info?.triage === "chapters" && info.chapters.length)) return "";
  return info?.observations.map(localError).join(" ") || "No eligible work or independent chapter found.";
}

export function inScope(scope: CompositionScope, doc: Source, page: number) {
  return scope.documentId === doc.id && Number.isInteger(page) && page >= 1 && page <= doc.pageCount &&
    (scope.kind === "composeFull" || (scope.kind === "composeChapter" &&
      page >= scope.firstPage && page < scope.firstPage + scope.pageCount));
}
