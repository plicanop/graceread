import Memories, { collection } from "../components/Memories";
import { useMemo } from "react";
import type { SarvamPreferences } from "../types";
import { useRef, useState } from "react";
import type { ChangeEvent } from "react";

import Shelf, { ShelfDetails } from "../components/Shelf";
import type { BookMeta } from "../types";

interface LibraryProps {
  connected: boolean;
  settings: SarvamPreferences;
  books: BookMeta[];
  loading: boolean;
  loadError?: string;
  activeBookId: string | null;
  onImportFile: (file: File) => Promise<void>;
  onOpenBook: (bookId: string) => void;
  onDeleteBook: (bookId: string) => Promise<void>;
}

export default function Library({
  books,
  connected,
  settings,
  loading,
  loadError,
  activeBookId,
  onImportFile,
  onOpenBook,
  onDeleteBook,
}: LibraryProps) {
  const [brain, setBrain] = useState(false);
  const items = useMemo(() => collection(books), [books]);
  const inputRef = useRef<HTMLInputElement>(null);
  const [importing, setImporting] = useState(false);
  const [error, setError] = useState("");

  async function handleFileChange(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;

    setImporting(true);
    setError("");

    try {
      await onImportFile(file);
    } catch (importError) {
      setError(
        importError instanceof Error
          ? importError.message
          : "Could not import the EPUB file.",
      );
    } finally {
      setImporting(false);
    }
  }

  async function handleDelete(book: BookMeta) {
    if (
      !window.confirm(
        `Remove "${book.title}" and its memory cards from your local GraceRead library?`,
      )
    ) {
      return;
    }

    setError("");
    try {
      await onDeleteBook(book.id);
    } catch (deleteError) {
      setError(
        deleteError instanceof Error
          ? deleteError.message
          : "Could not remove the book.",
      );
    }
  }

  function openFilePicker() {
    inputRef.current?.click();
  }

  return (
    <div className="page library-page">
      <header className="page-header">
        <div>
          <h1 className="page-title">Library</h1>
          <p className="page-description">
            {loading
              ? "Loading your local library…"
              : `${books.length} ${books.length === 1 ? "book" : "books"} stored locally`}
          </p>
        </div>

        <div className="page-header-actions">
          <ShelfDetails />
          <input
            ref={inputRef}
            className="visually-hidden-input"
            type="file"
            accept=".epub,application/epub+zip"
            onChange={(event) => void handleFileChange(event)}
          />
          <button
            type="button"
            className="button-primary"
            onClick={openFilePicker}
            disabled={importing}
          >
            {importing ? "Importing…" : "Open EPUB"}
          </button>
        </div>
      </header>

      {loadError && !error && (
        <div className="notice notice-error" role="alert">
          <span>{loadError}</span>
        </div>
      )}

      {error && (
        <div className="notice notice-error" role="alert">
          <span>{error}</span>
          <button
            type="button"
            className="text-button"
            onClick={() => setError("")}
          >
            Dismiss
          </button>
        </div>
      )}

      {loading ? (
        <div className="empty-panel">Loading library…</div>
      ) : books.length === 0 ? (
        <div className="empty-panel library-empty">
          <h2>Your library is empty</h2>
          <p>
            Open an EPUB file from your computer to begin reading. Imported EPUB
            files are stored locally on this device.
          </p>
          <button
            type="button"
            className="button-primary"
            onClick={openFilePicker}
            disabled={importing}
          >
            Open EPUB
          </button>
        </div>
      ) : (
        <>
          <Memories
            items={items}
            brain={brain}
            toggle={() => setBrain(!brain)}
            open={onOpenBook}
            connected={connected}
          />
          {!brain && (
            <Shelf
              settings={settings}
              connected={connected}
              report={setError}
              counts={items.counts}
              books={books}
              activeBookId={activeBookId}
              onOpenBook={onOpenBook}
              remove={(book) => void handleDelete(book)}
            />
          )}
        </>
      )}
    </div>
  );
}
