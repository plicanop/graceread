import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Rendition } from "epubjs";
import type { Annotation, BookMeta, ReaderPreferences } from "../types";
import {
  createAnnotation,
  annotationExport,
  loadAnnotations,
  saveAnnotations,
} from "../services/annotations";
import type { Passage } from "./useReader";

export function useAnnotations(
  book: BookMeta,
  rendition: Rendition | null,
  preferences: ReaderPreferences,
  searchHit: string | null,
  notify: (message: string) => void,
) {
  const [annotations, setAnnotations] = useState(() =>
    loadAnnotations(book.id),
  );
  const [activeId, setActiveId] = useState<string | null>(null);

  useEffect(() => {
    if (!rendition?.book) return;
    // epub.js keys overlays by range. A note and a highlight may share one range.
    const ranges = new Set(
      annotations
        // Scanned notes point to a page, without an EPUB text range.
        .filter((item) => item.type !== "bookmark" && item.cfi.includes(","))
        .map((item) => item.cfi),
    );
    if (searchHit) ranges.add(searchHit);
    for (const cfi of ranges) {
      try {
        const hit = cfi === searchHit;
        rendition.annotations.highlight(
          cfi,
          {},
          undefined,
          hit ? "search-hit" : "passage-mark",
          {
            fill: hit ? "#53b4cd" : "#e5b947",
            "fill-opacity": "0.36",
            "mix-blend-mode": "normal",
          },
        );
      } catch {
        notify("A saved passage could not be displayed in this edition.");
      }
    }
    return () => {
      if (!rendition.book) return;
      for (const cfi of ranges) rendition.annotations.remove(cfi, "highlight");
    };
  }, [annotations, preferences, rendition, searchHit, notify]);

  function commit(items: Annotation[], message: string) {
    if (!saveAnnotations(book.id, items)) {
      notify("Could not save changes. Check local storage space.");
      return false;
    }
    setAnnotations(items);
    notify(message);
    return true;
  }
  function add(type: Annotation["type"], passage: Passage, note = "") {
    const existing = annotations.find(
      (item) =>
        item.type === type &&
        item.cfi === passage.cfi &&
        item.note === note.trim(),
    );
    if (existing) {
      setActiveId(existing.id);
      notify("Already saved in annotations.");
      return true;
    }
    const item = createAnnotation(
      book.id,
      type,
      passage.cfi,
      passage.text,
      passage.chapterTitle,
      note,
    );
    const message = {
      highlight: "Passage highlighted",
      note: "Note saved",
      bookmark: "Bookmark added",
    }[type];
    if (!commit([...annotations, item], message)) return false;
    setActiveId(item.id);
    return true;
  }
  function update(id: string, note: string) {
    return commit(
      annotations.map((item) =>
        item.id === id
          ? { ...item, note: note.trim(), updatedAt: Date.now() }
          : item,
      ),
      "Note updated",
    );
  }
  function remove(id: string) {
    return commit(
      annotations.filter((item) => item.id !== id),
      "Annotation removed",
    );
  }
  async function exportFile() {
    try {
      const data = annotationExport(book.title, book.author, annotations);
      const name = await invoke<string>("export_annotations", { data });
      notify("Saved to Downloads · " + name);
    } catch (error) {
      notify(
        typeof error === "string" ? error : "Could not export annotations.",
      );
    }
  }
  return {
    annotations,
    activeId,
    setActiveId,
    add,
    remove,
    update,
    exportFile,
  };
}
