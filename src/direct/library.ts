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
export type Note = { id: number; anchor: Anchor; quote: string; body: string };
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
export async function render(id: string, page: number) {
  const data = await invoke<ArrayBuffer>("render_page", { id, page });
  return new Blob([data], { type: "image/png" });
}
export const position = (id: string, page: number, offset: number) =>
  invoke<void>("save_position", { id, page, offset });
export const search = (id: string, query: string) =>
  invoke<Matches>("search_document", { id, query });
export const notes = (id: string) => invoke<Note[]>("list_notes", { id });
export const save = (
  id: string,
  noteId: number | null,
  anchor: Anchor,
  body: string,
) => invoke<void>("save_note", { id, noteId, anchor, body });
export const remove = (id: string, noteId: number) =>
  invoke<void>("delete_note", { id, noteId });

// These commands are reachable only from an explicit extraction request.
export const connected = () => invoke<boolean>("sarvam_status");
export const connect = () => invoke<boolean>("sarvam_connect");
export const extract = (id: string, page: number) =>
  invoke<string>("extract_page", { id, page });
