import AudioHook from "./AudioHook";
import { minutesKey } from "../services/memory";
import type { SarvamPreferences } from "../types";
import { useState, useEffect } from "react";
import type { BookMeta } from "../types";
import ProgressBar from "./ProgressBar";
import {
  extractCoverFromEpubData,
  readBookFile,
  updateBookCover,
} from "../services/library";
import "./Shelf.css";

export function ShelfDetails() {
  const [time, setTime] = useState(() => new Date());
  useEffect(() => {
    const timer = setInterval(() => setTime(new Date()), 30000);
    return () => clearInterval(timer);
  }, []);
  return (
    <div className="shelf-details" aria-hidden="true">
      <svg
        width="35"
        height="35"
        viewBox="0 0 40 40"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.4"
      >
        <circle cx="20" cy="20" r="17" />
        {[0, 90, 180, 270].map((angle) => (
          <path key={angle} d="M20 5v3" transform={`rotate(${angle} 20 20)`} />
        ))}
        <path
          d="M20 20V10"
          transform={`rotate(${time.getMinutes() * 6} 20 20)`}
        />
        <path
          strokeWidth="2"
          d="M20 20V13"
          transform={`rotate(${time.getHours() * 30 + time.getMinutes() / 2} 20 20)`}
        />
      </svg>
      <svg width="38" height="62" viewBox="0 0 40 64">
        <path
          d="M21 48Q23 31 12 12 M20 36Q30 32 31 19"
          fill="none"
          stroke="#65705b"
          strokeWidth="1.5"
        />
        <path
          fill="#738168"
          d="M19 35Q4 32 3 22Q15 22 19 35M25 32Q30 21 39 26Q36 32 25 32"
        />
        {[0, 72, 144, 216, 288].map((angle) => (
          <ellipse
            key={angle}
            cx="12"
            cy="6"
            rx="3.6"
            ry="5"
            transform={`rotate(${angle} 12 11)`}
            fill="#b46f57"
          />
        ))}
        <circle cx="12" cy="11" r="3" fill="#e7cda0" />
        <path fill="#c4b399" d="M14 39h14c-3 10 9 10 0 23H14c-9-13 3-13 0-23" />
      </svg>
    </div>
  );
}

function Cover({ book }: { book: BookMeta }) {
  const [cover, setCover] = useState(book.cover);
  useEffect(() => {
    if (book.cover) return;
    let closed = false;
    void readBookFile(book.id)
      .then(extractCoverFromEpubData)
      .then(async (url) => {
        if (url && !closed) {
          setCover(url);
          await updateBookCover(book.id, url);
        }
      })
      .catch(() => {});
    return () => {
      closed = true;
    };
  }, [book.id, book.cover]);
  return cover ? (
    <img
      className="shelf-cover"
      alt=""
      src={cover}
      onError={() => setCover(undefined)}
    />
  ) : (
    <span className="shelf-cover cloth-cover">{book.title}</span>
  );
}

const filters = [
  "All",
  "In progress",
  "Quick 3-min",
  "Unread",
  "Finished",
] as const;
export interface ShelfProps {
  settings: SarvamPreferences;
  connected: boolean;
  report: (message: string) => void;
  counts: Map<string, number>;

  books: BookMeta[];
  activeBookId: string | null;
  onOpenBook: (id: string) => void;
  remove: (book: BookMeta) => void;
}
export default function Shelf({
  books,
  activeBookId,
  onOpenBook,
  remove,
  settings,
  connected,
  report,
  counts,
}: ShelfProps) {
  const [preview, setPreview] = useState<string | null>(null);
  const [filter, setFilter] = useState<(typeof filters)[number]>("All");
  return (
    <>
      <div className="shelf-filters" aria-label="Highlight books">
        {filters.map((f) => (
          <button
            key={f}
            className="button-ghost button-small"
            aria-pressed={filter === f}
            title={
              f === "Quick 3-min"
                ? "Sections with up to three minutes left at the last visit"
                : f
            }
            onClick={() => setFilter(f)}
          >
            {f}
          </button>
        ))}
      </div>
      <div className="shelf" role="list">
        {books.map((book) => {
          const opened = !!book.location || book.progress > 0;
          const state =
            book.progress === 100
              ? "Finished"
              : opened
                ? "In progress"
                : "Unread";
          const minutes = Number(localStorage.getItem(minutesKey(book.id)));
          const matches =
            filter === "All" ||
            filter === state ||
            (filter === "Quick 3-min" &&
              state === "In progress" &&
              minutes > 0 &&
              minutes <= 3);
          const count = counts.get(book.id);
          return (
            <article
              data-state={state}
              data-dim={!matches}
              key={book.id}
              role="listitem"
              className="shelf-item"
              data-current={book.id === activeBookId}
            >
              <button
                className="book-face"
                onClick={() => onOpenBook(book.id)}
                title={book.title + " · " + book.author}
              >
                <span className="shelf-space">
                  <Cover book={book} />
                </span>
                <span className="shelf-title">{book.title}</span>
                <span className="shelf-author">{book.author}</span>
              </button>
              {connected && (
                <AudioHook
                  selected={preview === book.id}
                  choose={() => setPreview(book.id)}
                  id={book.id}
                  settings={settings}
                  report={report}
                />
              )}
              <div className="book-progress">
                {!!count && (
                  <span title="Notes, highlights and memory cards">
                    {count} saved
                  </span>
                )}
                <ProgressBar value={book.progress} />
                <span>
                  {book.progress === 100
                    ? "Finished"
                    : opened
                      ? book.progress + "%"
                      : "Unread"}
                </span>
              </div>
              <div className="shelf-actions">
                <button
                  className="button-secondary button-small"
                  onClick={() => onOpenBook(book.id)}
                >
                  {opened ? "Continue" : "Read"}
                </button>
                <button
                  className="button-ghost button-small"
                  title={"Remove " + book.title}
                  onClick={() => remove(book)}
                >
                  Remove
                </button>
              </div>
            </article>
          );
        })}
      </div>
    </>
  );
}
