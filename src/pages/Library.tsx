import { useRef, useState } from "react";
import type { ChangeEvent } from "react";

import ProgressBar from "../components/ProgressBar";
import type { BookMeta } from "../types";

interface LibraryProps {
  books: BookMeta[];
  loading: boolean;
  loadError?: string;
  activeBookId: string | null;
  onImportFile: (file: File) => Promise<void>;
  onOpenBook: (bookId: string) => void;
  onDeleteBook: (bookId: string) => Promise<void>;
}

function formatFileSize(bytes: number): string {
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function formatDate(timestamp: number): string {
  return new Date(timestamp).toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

export default function Library({
  books,
  loading,
  loadError,
  activeBookId,
  onImportFile,
  onOpenBook,
  onDeleteBook,
}: LibraryProps) {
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
        `Remove "${book.title}" from your local GraceRead library?`,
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
        <div className="library-list" role="list">
          {books.map((book) => (
            <article
              className={`library-row${book.id === activeBookId ? " library-row-active" : ""}`}
              key={book.id}
              role="listitem"
            >
              <div className="library-main">
                <button
                  type="button"
                  className="book-title-button"
                  onClick={() => onOpenBook(book.id)}
                >
                  {book.title}
                </button>
                <span className="book-author">{book.author}</span>
                <span className="book-file">
                  {book.fileName} · {formatFileSize(book.size)} · Added{" "}
                  {formatDate(book.addedAt)}
                </span>
              </div>

              <div className="library-progress">
                <div className="library-progress-label">
                  <span>
                    {book.progress > 0
                      ? `${Math.round(book.progress)}% read`
                      : book.location ? "Opened" : "Not started"}
                  </span>
                  {book.lastOpenedAt && (
                    <span>Opened {formatDate(book.lastOpenedAt)}</span>
                  )}
                </div>
                <ProgressBar value={book.progress} />
              </div>

              <div className="library-actions">
                <button
                  type="button"
                  className="button-primary"
                  onClick={() => onOpenBook(book.id)}
                >
                  {book.location || book.progress > 0 ? "Continue" : "Read"}
                </button>
                <button
                  type="button"
                  className="button-ghost"
                  onClick={() => void handleDelete(book)}
                >
                  Remove
                </button>
              </div>
            </article>
          ))}
        </div>
      )}
    </div>
  );
}
