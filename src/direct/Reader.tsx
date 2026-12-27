import { useCallback, useEffect, useRef, useState } from "react";
import {
  notes as loadNotes,
  save,
  remove,
  position,
  type Anchor,
  type Source,
  type Note,
} from "./library";
import { SourcePage } from "./SourcePage";
import { Editor, Notes, Search, type Draft } from "./Tools";

type Panel = "Find" | "Notes";

export function Reader({
  source,
  close,
}: {
  source: Source;
  close: () => void;
}) {
  const { id, pageCount, title } = source;
  const [page, setPage] = useState(source.page);
  const [zoom, setZoom] = useState(760);
  const [panel, setPanel] = useState<Panel | null>(null);
  const [target, setTarget] = useState<Anchor>();
  const [selection, setSelection] = useState<Anchor | null>(null);
  const [draft, setDraft] = useState<Draft>();
  const [notes, setNotes] = useState<Note[]>([]);
  const [error, setError] = useState("");
  const [processing, setProcessing] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const initial = useRef(source.offset);
  const pending = useRef<Promise<void>>(Promise.resolve());
  const revision = useRef(0);

  const refresh = useCallback(async () => {
    try {
      setNotes(await loadNotes(id));
    } catch (error) {
      setError(String(error));
    }
  }, [id]);
  useEffect(() => {
    void refresh();
  }, [refresh]);

  // Serialize position writes. When scrolling outpaces disk, skip intermediate
  // offsets but always flush the last one before returning to the desk.
  const remember = useCallback(
    (offset: number) => {
      const current = ++revision.current;
      pending.current = pending.current
        .then(async () => {
          if (current === revision.current) await position(id, page, offset);
        })
        .catch((error) => setError(String(error)));
    },
    [id, page],
  );

  const go = useCallback(
    (next: number, anchor?: Anchor) => {
      if (
        processing ||
        leaving ||
        draft ||
        !Number.isInteger(next) ||
        next < 1 ||
        next > pageCount
      )
        return;
      initial.current = 0;
      setSelection(null);
      setTarget(anchor ? { ...anchor } : undefined);
      setPage(next);
    },
    [processing, leaving, draft, pageCount],
  );

  useEffect(() => {
    const keyboard = (event: KeyboardEvent) => {
      if (draft || processing || leaving || event.defaultPrevented) return;
      if (event.ctrlKey && event.key === "f") {
        event.preventDefault();
        setPanel("Find");
        document.querySelector<HTMLInputElement>(".find input")?.select();
        return;
      }
      if (event.key === "Escape") {
        setSelection(null);
        setPanel(null);
        setTarget(undefined);
      }
      if (
        event.target instanceof HTMLInputElement ||
        event.altKey ||
        event.ctrlKey ||
        event.metaKey
      )
        return;
      if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
        event.preventDefault();
        go(page + (event.key === "ArrowRight" ? 1 : -1));
      }
    };
    window.addEventListener("keydown", keyboard);
    return () => window.removeEventListener("keydown", keyboard);
  }, [page, go, draft, processing, leaving]);

  const jump = (anchor: Anchor) => go(anchor.page, anchor);
  const annotate = (anchor: Anchor) => {
    jump(anchor);
    setDraft({ anchor });
  };

  async function commit(text: string | null) {
    if (!draft) return;
    if (text === null && draft.note) await remove(id, draft.note.id);
    else if (text !== null)
      await save(id, draft.note?.id ?? null, draft.anchor, text);
    await refresh();
    setDraft(undefined);
    setSelection(null);
    setTarget(undefined);
    window.getSelection()?.removeAllRanges();
    setPanel("Notes");
  }

  return (
    <main
      className="reader"
      onDragOver={(e) => e.preventDefault()}
      onDrop={(e) => e.preventDefault()}
    >
      <header className="reader-head">
        <button
          disabled={processing || leaving}
          onClick={async () => {
            setLeaving(true);
            await pending.current;
            close();
          }}
        >
          ← Desk
        </button>
        <h1 title={title}>{title}</h1>
        <nav aria-label="Reading tools">
          <button
            disabled={processing}
            aria-pressed={panel === "Find"}
            onClick={() => {
              setPanel(panel === "Find" ? null : "Find");
              setTarget(undefined);
            }}
          >
            Find
          </button>
          <button
            disabled={processing}
            aria-pressed={panel === "Notes"}
            onClick={() => {
              setPanel(panel === "Notes" ? null : "Notes");
              setTarget(undefined);
            }}
          >
            Notes{notes.length ? " · " + notes.length : ""}
          </button>
          <button
            className={selection ? "solid" : ""}
            disabled={processing}
            onClick={() => annotate(selection ?? { page, range: null })}
          >
            {selection ? "Annotate" : "Add note"}
          </button>
        </nav>
        <span
          className="progress"
          style={{ width: (100 * page) / pageCount + "%" }}
        />
      </header>
      <div className="reading">
        <div className="stage">
          <SourcePage
            key={page}
            id={id}
            page={page}
            offset={initial.current}
            zoom={zoom}
            target={target}
            notes={notes}
            select={setSelection}
            remember={remember}
            processing={setProcessing}
          />
          <div
            className="glass pager"
            role="group"
            aria-label="Page navigation"
          >
            <button
              aria-label="Previous page"
              disabled={page === 1 || processing}
              onClick={() => go(page - 1)}
            >
              ←
            </button>
            <form
              key={page}
              onSubmit={(event) => {
                event.preventDefault();
                const input = event.currentTarget.querySelector("input")!;
                go(input.valueAsNumber);
                input.blur();
              }}
            >
              <input
                type="number"
                min={1}
                max={pageCount}
                defaultValue={page}
                required
                aria-label="Page number"
                disabled={processing}
                onFocus={(e) => e.currentTarget.select()}
                onBlur={(e) => {
                  e.currentTarget.value = String(page);
                }}
              />
              <span> / {pageCount}</span>
            </form>
            <button
              aria-label="Next page"
              disabled={page === pageCount || processing}
              onClick={() => go(page + 1)}
            >
              →
            </button>
            <span className="divider" />
            <button
              aria-label="Zoom out"
              disabled={zoom <= 460}
              onClick={() => setZoom(zoom - 100)}
            >
              −
            </button>
            <button aria-label="Reset zoom" onClick={() => setZoom(760)}>
              {Math.round(zoom / 7.6)}%
            </button>
            <button
              aria-label="Zoom in"
              disabled={zoom >= 1660}
              onClick={() => setZoom(zoom + 100)}
            >
              ＋
            </button>
          </div>
        </div>
        {panel && (
          <aside aria-label={panel} inert={processing}>
            <div className="tools-head">
              <h2>{panel}</h2>
              <button
                aria-label="Close panel"
                onClick={() => {
                  setPanel(null);
                  setTarget(undefined);
                }}
              >
                ×
              </button>
            </div>
            {panel === "Find" ? (
              <Search id={id} jump={jump} annotate={annotate} />
            ) : (
              <Notes
                notes={notes}
                jump={jump}
                edit={(note) => setDraft({ anchor: note.anchor, note })}
              />
            )}
          </aside>
        )}
      </div>
      {error && (
        <div className="notice" role="alert">
          {error}
          <button onClick={() => setError("")}>Dismiss</button>
        </div>
      )}
      {draft && (
        <Editor
          draft={draft}
          commit={commit}
          cancel={() => setDraft(undefined)}
        />
      )}
    </main>
  );
}
