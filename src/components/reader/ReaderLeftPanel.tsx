import { useState } from "react";
import type { FormEvent } from "react";

import type { Annotation, SearchResult, TocEntry } from "../../types";

export type LeftPanel = "toc" | "search" | "annotations";

interface ReaderLeftPanelProps {
  panel: LeftPanel;
  toc: TocEntry[];
  currentTocIndex: number;
  annotations: Annotation[];
  activeAnnotationId: string | null;
  onClose: () => void;
  onSelectToc: (index: number) => void;
  onSearch: (query: string) => Promise<SearchResult[]>;
  onGotoCfi: (cfi: string, id?: string) => void;
  onUpdateAnnotation: (id: string, note: string) => boolean;
  onDeleteAnnotation: (id: string) => void;
  onExportAnnotations: () => void;
}

function formatAnnotationTime(timestamp: number): string {
  return new Date(timestamp).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function annotationTypeLabel(type: Annotation["type"]): string {
  if (type === "bookmark") return "Bookmark";
  if (type === "note") return "Note";
  return "Highlight";
}

export default function ReaderLeftPanel({
  panel,
  toc,
  currentTocIndex,
  annotations,
  activeAnnotationId,
  onClose,
  onSelectToc,
  onSearch,
  onGotoCfi,
  onUpdateAnnotation,
  onDeleteAnnotation,
  onExportAnnotations,
}: ReaderLeftPanelProps) {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<SearchResult[]>([]);
  const [searching, setSearching] = useState(false);
  const [searched, setSearched] = useState(false);
  const [searchError, setSearchError] = useState("");
  const [editingId, setEditingId] = useState<string | null>(null);
  const [noteDraft, setNoteDraft] = useState("");

  async function runSearch(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = query.trim();
    if (!trimmed || searching) return;
    setSearching(true);
    setSearchError("");
    setSearched(false);
    try {
      const found = await onSearch(trimmed);
      setResults(found);
      setSearched(true);
    } catch (error) {
      setSearchError(error instanceof Error ? error.message : "Search failed.");
      setResults([]);
    } finally {
      setSearching(false);
    }
  }

  function startEditing(annotation: Annotation) {
    setEditingId(annotation.id);
    setNoteDraft(annotation.note);
  }

  function saveEditing(annotation: Annotation) {
    if (!onUpdateAnnotation(annotation.id, noteDraft)) return;
    setEditingId(null);
    setNoteDraft("");
  }

  const title =
    panel === "toc"
      ? "Contents"
      : panel === "search"
        ? "Search"
        : "Annotations";

  return (
    <aside className="reader-panel left-panel" aria-label={title}>
      <div className="reader-panel-header">
        <span className="section-label">{title}</span>
        <button
          type="button"
          className="panel-close"
          aria-label={`Close ${title.toLowerCase()}`}
          onClick={onClose}
        >
          ×
        </button>
      </div>

      {panel === "toc" && (
        <>
          {toc.length === 0 ? (
            <p className="panel-empty">This EPUB has no table of contents.</p>
          ) : (
            <nav className="toc-list" aria-label="Table of contents">
              {toc.map((entry, index) => (
                <button
                  key={`${entry.href}-${index}`}
                  type="button"
                  className={`toc-item${index === currentTocIndex ? " active" : ""}`}
                  style={{ paddingLeft: 12 + entry.depth * 12 }}
                  onClick={() => onSelectToc(index)}
                >
                  {entry.label}
                </button>
              ))}
            </nav>
          )}
        </>
      )}

      {panel === "search" && (
        <div className="panel-body">
          <form
            className="panel-search-form"
            onSubmit={(event) => void runSearch(event)}
          >
            <input
              type="search"
              value={query}
              disabled={searching}
              onChange={(event) => {
                setQuery(event.target.value);
                setSearched(false);
                setResults([]);
              }}
              placeholder="Search in this book"
              aria-label="Search in this book"
              autoFocus
            />
            <button
              type="submit"
              className="button-secondary button-small"
              disabled={!query.trim() || searching}
            >
              {searching ? "Searching…" : "Search"}
            </button>
          </form>

          {searchError && (
            <p className="panel-error" role="alert">
              {searchError}
            </p>
          )}

          {searching && <p className="panel-empty">Searching all chapters…</p>}

          {!searching && searched && results.length === 0 && !searchError && (
            <p className="panel-empty">No matches for “{query.trim()}”.</p>
          )}

          {results.length > 0 && (
            <div className="search-results">
              <span className="panel-count">
                {results.length}
                {results.length === 80 ? "+" : ""}{" "}
                {results.length === 1 ? "result" : "results"}
              </span>
              {results.map((result, index) => (
                <button
                  key={`${result.cfi}-${index}`}
                  type="button"
                  className="search-result"
                  onClick={() => onGotoCfi(result.cfi)}
                >
                  <span className="search-result-chapter">
                    {result.chapterTitle}
                  </span>
                  <span className="search-result-excerpt">
                    {result.excerpt}
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>
      )}

      {panel === "annotations" && (
        <div className="panel-body annotations-panel">
          <div className="annotations-toolbar">
            <span className="panel-count">
              {annotations.length}{" "}
              {annotations.length === 1 ? "annotation" : "annotations"}
            </span>
            <button
              type="button"
              className="text-button"
              onClick={onExportAnnotations}
              disabled={annotations.length === 0}
            >
              Export JSON
            </button>
          </div>

          {annotations.length === 0 ? (
            <p className="panel-empty">
              Select text in the book to add a highlight or note, or add a
              bookmark from the toolbar.
            </p>
          ) : (
            <div className="annotation-list">
              {annotations.map((annotation) => {
                const editing = editingId === annotation.id;
                return (
                  <article
                    key={annotation.id}
                    className={`annotation-item${annotation.id === activeAnnotationId ? " active" : ""}`}
                  >
                    <div className="annotation-meta">
                      <span className="annotation-type">
                        {annotationTypeLabel(annotation.type)}
                      </span>
                      <span>{formatAnnotationTime(annotation.updatedAt)}</span>
                    </div>
                    <div className="annotation-chapter">
                      {annotation.chapterTitle}
                    </div>
                    {annotation.text && (
                      <blockquote className="annotation-quote">
                        {annotation.text}
                      </blockquote>
                    )}
                    {editing ? (
                      <div className="annotation-editor">
                        <textarea
                          value={noteDraft}
                          onChange={(event) => setNoteDraft(event.target.value)}
                          rows={3}
                          maxLength={4000}
                          placeholder="Write a note about this passage"
                          aria-label="Edit note"
                        />
                        <div className="annotation-actions">
                          <button
                            type="button"
                            className="button-primary button-small"
                            onClick={() => saveEditing(annotation)}
                          >
                            Save note
                          </button>
                          <button
                            type="button"
                            className="button-ghost button-small"
                            onClick={() => setEditingId(null)}
                          >
                            Cancel
                          </button>
                        </div>
                      </div>
                    ) : (
                      annotation.note && (
                        <p className="annotation-note">{annotation.note}</p>
                      )
                    )}
                    <div className="annotation-actions">
                      <button
                        type="button"
                        className="button-secondary button-small"
                        onClick={() => onGotoCfi(annotation.cfi, annotation.id)}
                      >
                        Go to
                      </button>
                      {!editing && (
                        <button
                          type="button"
                          className="button-ghost button-small"
                          onClick={() => startEditing(annotation)}
                        >
                          {annotation.note ? "Edit note" : "Add note"}
                        </button>
                      )}
                      <button
                        type="button"
                        className="button-ghost button-small"
                        onClick={() => onDeleteAnnotation(annotation.id)}
                      >
                        Delete
                      </button>
                    </div>
                  </article>
                );
              })}
            </div>
          )}
        </div>
      )}
    </aside>
  );
}
