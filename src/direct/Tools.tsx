import { useEffect, useRef, useState } from "react";
import { localError, search, type Anchor, type Matches, type Note } from "./library";

type Jump = (anchor: Anchor) => void;

export function Search({
  id,
  jump,
  annotate,
}: {
  id: string;
  jump: Jump;
  annotate: Jump;
}) {
  const [query, setQuery] = useState("");
  const [matches, setMatches] = useState<Matches>();
  const [error, setError] = useState("");
  const [selected, setSelected] = useState(-1);
  const [pending, setPending] = useState(false);
  const request = useRef(0);
  useEffect(
    () => () => {
      request.current++;
    },
    [],
  );

  function visit(i: number) {
    if (!matches?.hits.length) return;
    const index = (matches.hits.length + i) % matches.hits.length;
    setSelected(index);
    jump(matches.hits[index].anchor);
    document
      .querySelectorAll(".results button")
      [index]?.scrollIntoView({ block: "nearest" });
  }

  async function find() {
    if (matches) return visit(selected + 1);
    if (!query.trim() || pending) return;
    const token = ++request.current;
    setPending(true);
    setError("");
    try {
      const result = await search(id, query);
      if (request.current !== token) return;
      setMatches(result);
      if (result.hits.length) {
        setSelected(0);
        jump(result.hits[0].anchor);
      }
    } catch (error) {
      if (request.current === token) setError(localError(error));
    } finally {
      if (request.current === token) setPending(false);
    }
  }

  const current = matches?.hits[selected];
  return (
    <>
      <form
        className="find"
        onSubmit={(event) => {
          event.preventDefault();
          void find();
        }}
      >
        <input
          type="search"
          autoFocus
          required
          maxLength={240}
          aria-label="Find text"
          placeholder="Find in document"
          value={query}
          onChange={(event) => {
            request.current++;
            setPending(false);
            setMatches(undefined);
            setSelected(-1);
            setQuery(event.target.value);
          }}
        />
        {!current && <button type="submit" className="solid" disabled={pending || !query.trim()}>Find</button>}
      </form>
      {error && <p role="alert">{error}</p>}
      {pending && <p role="status">Searching locally…</p>}
      {matches && (
        <>
          <div className="result-count" role="status">
            {current
              ? selected +
                1 +
                " of " +
                matches.hits.length +
                (matches.truncated ? "+" : "")
              : "No results in searchable text"}
            {current && (
              <>
                <button aria-label="Previous match" onClick={() => visit(selected - 1)}>Prev</button>
                <button aria-label="Next match" onClick={() => visit(selected + 1)}>Next</button>
                <button onClick={() => annotate(current.anchor)}>
                  Annotate
                </button>
              </>
            )}
          </div>
          <div className="results">
            {matches.hits.map(({ anchor, snippet }, i) => (
              <button
                key={i}
                onClick={() => visit(i)}
                aria-current={i === selected}
              >
                <small>
                  Page {anchor.page}
                  {!anchor.range && " · Transcription"}
                </small>
                {snippet}
              </button>
            ))}
          </div>
        </>
      )}
    </>
  );
}

export function Notes({
  notes,
  jump,
  edit,
}: {
  notes: Note[];
  jump: Jump;
  edit: (n: Note) => void;
}) {
  return (
    <>
      {!notes.length && (
        <p>
          Select words on the page and choose Annotate, or add a note to the
          whole page.
        </p>
      )}
      <div className="results">
        {notes.map((note) => (
          <div key={note.id} className="note">
            <button onClick={() => jump(note.anchor)}>
              <small>Page {note.anchor.page}
                {note.updatedAt && Number.isFinite(Date.parse(note.updatedAt)) && <time dateTime={note.updatedAt}>
                  {" · "}{new Date(note.updatedAt).toLocaleString(undefined, {dateStyle: "medium", timeStyle: "short"})}
                </time>}
              </small>
              {note.quote && <q>{note.quote}</q>}
              {note.body}
            </button>
            <button className="edit" onClick={() => edit(note)}>
              Edit
            </button>
          </div>
        ))}
      </div>
    </>
  );
}

export type Draft = { anchor: Anchor; note?: Note };

export function Editor({
  draft,
  commit,
  cancel,
}: {
  draft: Draft;
  commit: (text: string | null) => Promise<void>;
  cancel: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [body, setBody] = useState(draft.note?.body ?? "");
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    const el = dialog.current!;
    el.showModal();
    el.querySelector("textarea")?.focus();
    return () => el.close();
  }, []);
  async function submit(value: string | null) {
    setBusy(true);
    try {
      await commit(value);
    } catch (error) {
      setError(localError(error));
      setBusy(false);
    }
  }
  return (
    <dialog
      ref={dialog}
      className="note-editor" aria-label="Annotation"
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) cancel();
      }}
    >
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void submit(body);
        }}
      >
        <label>
          <span>{draft.note ? "Edit note" : "Add note"}</span>
          <small>Page {draft.anchor.page}{draft.anchor.range ? " · Selected passage" : ""}</small>
          <textarea
            maxLength={8000}
            value={body}
            disabled={busy}
            placeholder={
              draft.anchor.range
                ? "Add a thought or save just the highlight"
                : "Add a page note"
            }
            onChange={(event) => {
              setBody(event.target.value);
              setConfirm(false);
            }}
          />
        </label>
        {error && <p role="alert">{error}</p>}
        <div className="actions">
          {draft.note && (
            <button
              type="button"
              disabled={busy}
              onClick={() => (confirm ? void submit(null) : setConfirm(true))}
            >
              {confirm ? "Confirm delete" : "Delete"}
            </button>
          )}
          <button type="button" onClick={cancel} disabled={busy}>
            Cancel
          </button>
          <button
            className="solid"
            type="submit"
            disabled={busy || (!draft.anchor.range && !body.trim())}
          >
            {busy ? "Saving…" : "Save note"}
          </button>
        </div>
      </form>
    </dialog>
  );
}
