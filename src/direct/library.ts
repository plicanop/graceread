import { invoke } from "@tauri-apps/api/core";

export type Eligibility = {
  triage: "full" | "chapters" | "deferred";
  chapters: { title: string; first_page: number; page_count: number }[];
  observations: string[];
};

export type Source = {
  format: "pdf" | "epub" | "markdown" | "html";
  origin: string | null;
  revision: string | null;
  eligibility: Eligibility | null;
  id: string;
  title: string;
  pageCount: number;
  page: number;
  offset: number;
};

export type Word = { text: string; rect: [number, number, number, number] };
export type Page = {
  words: Word[];
  sparse: boolean;
  transcription: string | null;
};
export type Anchor = { page: number; range: [number, number] | null };
export type Note = { id: number; anchor: Anchor; quote: string; body: string; updatedAt?: string };
export type Matches = {
  hits: { anchor: Anchor; snippet: string }[];
  truncated: boolean;
};

export const list = () => invoke<Source[]>("list_documents");
export const extensions = ".pdf,.epub,.md,.markdown,.html,.htm";

export async function importDocument(file: File) {
  if (!file.size || file.size > 128 * 1024 * 1024)
    throw new Error("Choose a non-empty document up to 128 MiB.");
  const bytes = new TextEncoder().encode(file.name);
  if (bytes.length > 1536) throw new Error("Choose a shorter file name.");
  const name = btoa(String.fromCharCode(...bytes));
  return invoke<Source>("import_pdf", await file.arrayBuffer(), {
    headers: { "x-source-name": name },
  });
}
export const readPage = (id: string, page: number) =>
  invoke<Page>("read_page", { id, page });
export async function render(id: string, page: number, scale?: number) {
  const data = await invoke<ArrayBuffer>("render_page", { id, page, scale });
  return new Blob([data], { type: "image/png" });
}
export const position = (id: string, page: number, offset: number) =>
  invoke<void>("save_position", { id, page, offset });
export const search = (id: string, query: string) =>
  invoke<Matches>("search_document", { id, query });
// When list_notes omits edit times, retain only IDs and observed save times
// for this session. Never attribute a timestamp to an ambiguous new note.
const saveTimes = new Map<string, string>();
export async function notes(id: string, change?: {before: Note[]; edited?: number}) {
  const rows = await invoke<Note[]>("list_notes", { id });
  if (change) {
    const previous = new Set(change.before.map(note => note.id));
    const added = rows.filter(row => !previous.has(row.id));
    const saved = change.edited ?? (added.length === 1 ? added[0].id : undefined);
    if (saved !== undefined) saveTimes.set(id + ":" + saved, new Date().toISOString());
  }
  return rows.map(row => ({...row, updatedAt: row.updatedAt ?? saveTimes.get(id + ":" + row.id)}));
}
export const save = (
  id: string,
  noteId: number | null,
  anchor: Anchor,
  body: string,
) => invoke<void>("save_note", { id, noteId, anchor, body });
export const remove = (id: string, noteId: number) =>
  invoke<void>("delete_note", { id, noteId });

export const connected = () => invoke<boolean>("sarvam_status");
export const connect = () => invoke<boolean>("sarvam_connect");
export const disconnect = () => invoke<void>("sarvam_disconnect");

// Local adapter failures can include OS paths. Keep them out of notices.
export function localError(error: unknown) {
  const message = String(error);
  return /\/(home|Users)\/|[a-z]:[\\/]Users[\\/]/i.test(message)
    ? "Could not open or update local data. Check file access and free space."
    : message;
}
