import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { sarvamError } from "../services/sarvam";
import { loadAnnotations } from "../services/annotations";
import { loadCards } from "../services/memory";
import type { BookMeta } from "../types";

export function collection(books: BookMeta[]) {
  const counts = new Map<string, number>();
  const entries = books.flatMap((book) => {
    const notes = loadAnnotations(book.id)
      .filter((a) => a.type !== "bookmark")
      .map((a) => ({
        book,
        chapter: a.chapterTitle,
        text: a.text,
        comment: a.note,
        type: a.type,
      }));
    const cards = loadCards(book.id).map((c) => ({
      book,
      chapter: c.chapterTitle,
      text: c.recall,
      comment: c.feedback,
      type: "Recall",
    }));
    counts.set(book.id, cards.length + notes.length);
    return [...cards, ...notes];
  });
  return { counts, entries };
}

type Props = {
  items: ReturnType<typeof collection>;
  brain: boolean;
  toggle: () => void;
  open: (id: string) => void;
  connected: boolean;
};
export default function Memories({
  items,
  brain,
  toggle,
  open,
  connected,
}: Props) {
  const now = new Date();
  const today =
    Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) / 86400000;
  const [dismissed, setDismissed] = useState(() =>
    Number(localStorage.getItem("graceread:espresso")),
  );
  const [reveal, setReveal] = useState(false);
  const cards = items.entries.filter((item) => item.type === "Recall");
  const daily = cards[today % cards.length];
  return (
    <>
      <div className="memory-strip">
        {daily && today !== dismissed ? (
          <>
            <span title={daily.book.title}>
              <strong>Daily Espresso</strong> · What do you remember about{" "}
              {daily.chapter} in {daily.book.title}?
            </span>
            <button className="text-button" onClick={() => setReveal(!reveal)}>
              {reveal ? "Hide card" : "Reveal card"}
            </button>
            <button
              className="button-ghost button-small"
              aria-label="Dismiss for today"
              onClick={() => {
                setDismissed(today);
                localStorage.setItem("graceread:espresso", String(today));
              }}
            >
              ×
            </button>
            {reveal && (
              <section>
                <strong>Your words</strong>
                <p>{daily.text}</p>
                <strong>Grace’s feedback</strong>
                <p>{daily.comment}</p>
              </section>
            )}
          </>
        ) : (
          <span>{items.entries.length} saved across your library</span>
        )}
        <button
          className="button-secondary button-small"
          aria-pressed={brain}
          onClick={toggle}
        >
          {brain ? "Shelf view" : "Brain view"}
        </button>
      </div>
      {brain && (
        <Constellation items={items} open={open} connected={connected} />
      )}
    </>
  );
}

function Constellation({
  items: { entries },
  open,
  connected,
}: Pick<Props, "items" | "open" | "connected">) {
  const [selected, setSelected] = useState(0);
  const [links, setLinks] = useState<number[]>([]);
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);
  if (!entries.length)
    return (
      <p>
        Save a highlight, note or memory card in a book to start your
        constellation.
      </p>
    );
  const current = entries[selected];
  // Place each book’s entries on adjacent spokes and group them at one inner node.
  const point = (i: number, r: number) => ({
    x: 200 + r * Math.sin((i * 2 * Math.PI) / entries.length),
    y: 200 - r * Math.cos((i * 2 * Math.PI) / entries.length),
  });
  const groups = new Map<string, { first: number; last: number }>();
  entries.forEach(({ book }, i) =>
    groups.set(book.id, { first: groups.get(book.id)?.first ?? i, last: i }),
  );
  const center = (id: string) => {
    const group = groups.get(id)!;
    return point((group.first + group.last) / 2, groups.size === 1 ? 0 : 76);
  };
  async function connect() {
    setBusy(true);
    setStatus("");
    try {
      const matches = await invoke<number[]>("memory_links", {
        entries: entries.map((e) => ({
          book: e.book.id,
          text: Array.from(e.text + " " + e.comment)
            .slice(0, 1400)
            .join(""),
        })),
      });
      setLinks(matches);
      setStatus(
        "Showing the closest text match from another book for each entry.",
      );
    } catch (e) {
      setStatus(sarvamError(e));
    } finally {
      setBusy(false);
    }
  }
  const related = entries[links[selected]];
  return (
    <div className="memory-view">
      <svg viewBox="0 0 400 400" aria-label="Books and saved passages">
        {entries.map(({ book }, i) => {
          const p = point(i, 158),
            c = center(book.id);
          return (
            <line
              key={i}
              x1={p.x}
              y1={p.y}
              x2={c.x}
              y2={c.y}
              stroke={selected === i ? "#57664d" : "#d1cbc1"}
            />
          );
        })}
        {related && (
          <line
            x1={point(selected, 158).x}
            y1={point(selected, 158).y}
            x2={point(links[selected], 158).x}
            y2={point(links[selected], 158).y}
            stroke="#a85e40"
            strokeDasharray="4 4"
          />
        )}
        {Array.from(groups, ([id, { first }]) => {
          const p = center(id);
          return (
            <g key={id}>
              <title>{entries[first].book.title}</title>
              <circle cx={p.x} cy={p.y} r="12" fill="#475240" />
              <text
                x={p.x}
                y={p.y + 4}
                textAnchor="middle"
                fill="white"
                fontSize="12"
              >
                {entries[first].book.title.slice(0, 1)}
              </text>
            </g>
          );
        })}
        {entries.map((e, i) => {
          const p = point(i, 158);
          return (
            <g
              key={i}
              role="button"
              tabIndex={0}
              aria-label={e.book.title + " · " + e.type + " " + (i + 1)}
              onClick={() => setSelected(i)}
              onKeyDown={(ev) => {
                if (["Enter", " "].includes(ev.key)) {
                  ev.preventDefault();
                  setSelected(i);
                }
              }}
            >
              <title>{e.chapter}</title>
              <circle
                cx={p.x}
                cy={p.y}
                r={selected === i ? 10 : 6}
                fill={
                  selected === i
                    ? "#995c3c"
                    : e.type === "Recall"
                      ? "#738665"
                      : "#b09c81"
                }
              />
            </g>
          );
        })}
      </svg>
      <div className="memory-detail">
        <select
          aria-label="Saved passage"
          value={selected}
          style={{ maxWidth: "100%" }}
          onChange={(e) => setSelected(Number(e.target.value))}
        >
          {entries.map((e, i) => (
            <option key={i} value={i}>
              {i + 1} · {e.book.title} · {e.type}
            </option>
          ))}
        </select>
        <h3>{current.chapter}</h3>
        <blockquote>{current.text}</blockquote>
        <p>{current.comment}</p>
        <button className="text-button" onClick={() => open(current.book.id)}>
          Continue {current.book.title} ↗
        </button>
        {related && (
          <p>
            <button
              className="text-button"
              onClick={() => setSelected(links[selected])}
            >
              Closest match in {related.book.title} ↗
            </button>
          </p>
        )}
        {groups.size > 1 && connected && !links.length && (
          <>
            <p>
              Compare saved text across books with Sarvam. This sends up to
              1,400 characters from each entry and uses API credits.
            </p>
            <button
              className="button-secondary"
              disabled={busy}
              onClick={() => void connect()}
            >
              {busy ? "Comparing…" : "Send and compare"}
            </button>
          </>
        )}
        <p role="status">{status}</p>
      </div>
    </div>
  );
}
