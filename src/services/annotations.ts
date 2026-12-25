import type {
  Annotation,
  AnnotationType,
} from "../types";

const KEY_PREFIX = "graceread:annotations:v1:";

function storageKey(bookId: string): string {
  return `${KEY_PREFIX}${bookId}`;
}

function isAnnotation(value: unknown, bookId: string): value is Annotation {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Partial<Annotation>;
  const types: AnnotationType[] = ["highlight", "note", "bookmark"];
  return (
    typeof candidate.id === "string" &&
    candidate.bookId === bookId &&
    typeof candidate.type === "string" &&
    types.includes(candidate.type as AnnotationType) &&
    typeof candidate.cfi === "string" &&
    typeof candidate.text === "string" &&
    typeof candidate.note === "string" &&
    typeof candidate.chapterTitle === "string" &&
    typeof candidate.createdAt === "number" &&
    typeof candidate.updatedAt === "number"
  );
}

export function loadAnnotations(bookId: string): Annotation[] {
  try {
    const raw = localStorage.getItem(storageKey(bookId));
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter((item): item is Annotation => isAnnotation(item, bookId))
      .sort((a, b) => a.createdAt - b.createdAt);
  } catch {
    return [];
  }
}

export function saveAnnotations(
  bookId: string,
  annotations: Annotation[],
): void {
  try {
    localStorage.setItem(storageKey(bookId), JSON.stringify(annotations));
  } catch {
    // Annotations remain available in memory if storage is unavailable.
  }
}

export function createAnnotation(
  bookId: string,
  type: AnnotationType,
  cfi: string,
  text: string,
  chapterTitle: string,
  note = "",
): Annotation {
  const now = Date.now();
  return {
    id: `${now.toString(36)}-${Math.random().toString(36).slice(2, 9)}`,
    bookId,
    type,
    cfi,
    text: text.replace(/\s+/g, " ").trim().slice(0, 2000),
    note: note.trim().slice(0, 4000),
    chapterTitle: chapterTitle || "Unknown chapter",
    createdAt: now,
    updatedAt: now,
  };
}

export function exportAnnotationsJson(
  bookTitle: string,
  author: string,
  annotations: Annotation[],
): string {
  return JSON.stringify(
    {
      book: bookTitle,
      author,
      exportedAt: new Date().toISOString(),
      annotations,
    },
    null,
    2,
  );
}
