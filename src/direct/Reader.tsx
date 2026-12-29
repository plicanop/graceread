import { Activity, active, useActivity } from "./Activity";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  localError, extensions,
  notes as loadNotes,
  save,
  remove,
  position,
  type Anchor,
  type Source,
  type Note,
} from "./library";
import { captureZoom, SourcePage } from "./SourcePage";
import { pages } from "./scope";
import { Editor, Notes, Search, type Draft } from "./Tools";

type Panel = "Outline" | "External activity" | "Find" | "Notes";

export function Reader({
  source,
  close,
}: {
  source: Source;
  close: (input?: File[] | string) => void;
}) {
  const { id, pageCount, title } = source;
  const chapters = source.eligibility?.chapters.filter(item =>
    item.title.trim() && Number.isInteger(item.first_page) && item.first_page >= 1 &&
    Number.isInteger(item.page_count) && item.page_count > 0 &&
    item.first_page + item.page_count - 1 <= pageCount) ?? [];
  const pageOutline = !chapters.length && source.format === "pdf" && pageCount > 1;
  const [page, setPage] = useState(source.page);
  const [zoom, setZoom] = useState(760);
  const stage = useRef<HTMLDivElement>(null);
  const [restoreZoom, setRestoreZoom] = useState<() => void>();
  function scale(next: number) {
    if (next === zoom) return;
    const view = stage.current?.querySelector<HTMLElement>(".viewport");
    const restore = view && captureZoom(view);
    setRestoreZoom(() => restore);
    setZoom(next);
  }
  const [panel, setPanel] = useState<Panel | null>(null);
  const [target, setTarget] = useState<Anchor>();
  const [selection, setSelection] = useState<Anchor | null>(null);
  const [draft, setDraft] = useState<Draft>();
  const [notes, setNotes] = useState<Note[]>([]);
  const [error, setError] = useState("");
  const {jobs, warning} = useActivity();
  const running = jobs.filter(active).length;
  const recovery = !!warning || jobs.some(job =>
    ["uncertain", "failed", "submitted", "fetching"].includes(job.state));
  const [exit, setExit] = useState<{ input?: File[] | string; failed: boolean }>();
  const leaving = !!exit;
  const [saveFailed, setSaveFailed] = useState(false);
  const chooser = useRef<HTMLInputElement>(null);
  const [dragging, setDragging] = useState(false);
  const initial = useRef(source.offset);
  const pending = useRef(Promise.resolve(true));
  const latest = useRef({ page: source.page, offset: source.offset });

  const refresh = useCallback(async () => {
    try {
      setNotes(await loadNotes(id));
    } catch (error) {
      setError(localError(error));
    }
  }, [id]);
  useEffect(() => {
    void refresh();
  }, [refresh]);

  // Keep the queue usable after a rejection, but preserve the result for leave().
  const enqueue = useCallback((page: number, offset: number) => {
    const point = { page, offset };
    latest.current = point;
    pending.current = pending.current.then(async () => {
      if (point !== latest.current) return true;
      try {
        await position(id, page, offset);
        if (point === latest.current) setSaveFailed(false);
        return true;
      } catch {
        if (point === latest.current) setSaveFailed(true);
        return false;
      }
    });
  }, [id]);

  const remember = useCallback(
    (offset: number) => enqueue(page, offset),
    [enqueue, page],
  );

  const go = useCallback(
    (next: number, anchor?: Anchor) => {
      if (
        leaving ||
        draft ||
        !Number.isInteger(next) ||
        next < 1 ||
        next > pageCount
      )
        return;
      initial.current = 0;
      setRestoreZoom(undefined);
      setSelection(null);
      setTarget(anchor ? { ...anchor } : undefined);
      setPage(next);
    },
    [leaving, draft, pageCount],
  );

  async function flushAndClose(input?: File[] | string) {
    // A final scroll or page load may enqueue a newer point during the write.
    while (true) {
      const write = pending.current;
      const saved = await write;
      if (write !== pending.current) continue;
      if (saved) close(input);
      else setExit({ input, failed: true });
      return;
    }
  }

  async function leave(input?: File[] | string) {
    if (draft || leaving) return;
    setExit({ input, failed: false });
    await flushAndClose(input);
  }

  function retry() {
    setSaveFailed(false);
    enqueue(latest.current.page, latest.current.offset);
    if (exit) {
      setExit({ ...exit, failed: false });
      void flushAndClose(exit.input);
    }
  }

  function closePanel() {
    document.querySelector<HTMLButtonElement>(".reader-head [aria-pressed=true]")?.focus();
    setPanel(null);
    setTarget(undefined);
  }

  function jumpFromOutline(first: number) {
    go(first);
    if (page === first) stage.current?.querySelector(".viewport")?.scrollTo(0, 0);
    closePanel();
  }

  useEffect(() => {
    if (panel !== "Outline") return;
    function outside(event: PointerEvent) {
      if (event.target instanceof Element && !event.target.closest("#reader-outline, .reader-head nav")) {
        setPanel(null);
      }
    }
    window.addEventListener("pointerdown", outside);
    return () => window.removeEventListener("pointerdown", outside);
  }, [panel]);

  useEffect(() => {
    const keyboard = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.key.toLowerCase() === "o") {
        event.preventDefault();
        if (!draft && !leaving) chooser.current?.click();
        return;
      }
      if (draft || leaving || event.defaultPrevented) return;
      if (event.ctrlKey && event.key === "f") {
        event.preventDefault();
        setPanel("Find");
        document.querySelector<HTMLInputElement>(".find input")?.select();
        return;
      }
      if (event.key === "Escape") {
        setSelection(null);
        closePanel();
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
  }, [page, go, draft, leaving]);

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
      onDragOver={event => {
        event.preventDefault();
        if (!draft && event.dataTransfer.types.includes("Files")) setDragging(true);
      }}
      onDragLeave={() => setDragging(false)}
      onDrop={event => {
        event.preventDefault();
        setDragging(false);
        if (draft) return;
        const files = event.dataTransfer.files;
        if (files.length) void leave(Array.from(files));
      }}
      onPaste={event => {
        if (draft || event.target instanceof HTMLInputElement) return;
        const url = event.clipboardData.getData("text/plain").trim();
        if (/^https?:\/\//i.test(url)) {
          event.preventDefault();
          void leave(url);
        }
      }}
    >
      {dragging && <div className="drop"><span>Drop to open or compose</span></div>}
      <input hidden multiple type="file" ref={chooser} accept={extensions} disabled={!!draft || leaving}
        onChange={event => {
          const files = event.currentTarget.files;
          if (files?.length) void leave(Array.from(files));
          event.currentTarget.value = "";
        }} />
      <header className="reader-head" inert={leaving}>
        <button
          disabled={!!draft || leaving}
          onClick={() => void leave()}
        >
          ← Desk
        </button>
        <h1 title={title}>{title}</h1>
        <nav className="glass" aria-label="Reading tools">
          <button
            aria-pressed={panel === "Find"}
            onClick={() => {
              setPanel(panel === "Find" ? null : "Find");
              setTarget(undefined);
            }}
          >
            Find
          </button>
          <button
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
            onClick={() => annotate(selection ?? { page, range: null })}
          >
            {selection ? "Annotate" : "Add note"}
          </button>
          {(jobs.length > 0 || warning) && <button aria-pressed={panel === "External activity"}
            onClick={() => setPanel(panel === "External activity" ? null : "External activity")}>
            Activity {running > 0 || recovery ? <span role="status">{running ? running + " active" : "Review"}</span> : null}
          </button>}
          {(chapters.length > 0 || pageOutline) && <button aria-pressed={panel === "Outline"}
            aria-expanded={panel === "Outline"} aria-controls={panel === "Outline" ? "reader-outline" : undefined}
            onClick={() => {
              setTarget(undefined);
              setPanel(panel === "Outline" ? null : "Outline");
            }}>Outline</button>}
        </nav>
        <span
          className="progress"
          style={{ width: (100 * page) / pageCount + "%" }}
        />
      </header>
      <div className="reading" inert={leaving}>
        <div ref={stage} className="stage">
          <SourcePage
            key={page}
            source={source}
            page={page}
            offset={initial.current}
            zoom={zoom}
            restoreZoom={restoreZoom}
            target={target}
            notes={notes}
            select={setSelection}
            remember={remember}
          />
          <div className="glass pager">
            <div role="group" aria-label="Page navigation">
              <button
                aria-label="Previous page"
                disabled={page === 1}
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
                  onFocus={(e) => e.currentTarget.select()}
                  onBlur={(e) => {
                    e.currentTarget.value = String(page);
                  }}
                />
                <span> / {pageCount}</span>
              </form>
              <button
                aria-label="Next page"
                disabled={page === pageCount}
                onClick={() => go(page + 1)}
              >
                →
              </button>
            </div>
            <span className="divider" />
            <div role="group" aria-label="Zoom">
              <button
                aria-label="Zoom out"
                disabled={zoom <= 460}
                onClick={() => scale(zoom - 100)}
              >
                −
              </button>
              <button aria-label="Reset zoom" title="Reset zoom to 100%" onClick={() => scale(760)}>
                {Math.round(zoom / 7.6)}%
              </button>
              <button
                aria-label="Zoom in"
                disabled={zoom >= 1660}
                onClick={() => scale(zoom + 100)}
              >
                ＋
              </button>
            </div>
          </div>
        </div>
        {panel && (
          <aside className="glass" aria-label={panel} id={panel === "Outline" ? "reader-outline" : undefined}>
            <div className="tools-head">
              <h2>{panel}</h2>
              <button
                aria-label="Close panel"
                onClick={closePanel}
              >
                ×
              </button>
            </div>
            {panel === "Outline" ? (
              pageOutline ? <nav className="results page-index" aria-label="Pages">
                <small>Page {page} of {pageCount}</small>
                {Array.from({length: pageCount}, (_, i) =>
                  <button key={i} autoFocus={i + 1 === page} aria-label={"Page " + (i + 1)}
                    aria-current={i + 1 === page ? "page" : undefined}
                    onClick={() => jumpFromOutline(i + 1)}>{i + 1}</button>)}
              </nav> : <nav className="results outline" aria-label="Chapters">
                {chapters.map(({title, first_page, page_count}, i) => {
                  const current = page >= first_page && page < first_page + page_count;
                  return <button key={i} autoFocus={current || i === 0}
                    aria-current={current ? "location" : undefined}
                    onClick={() => jumpFromOutline(first_page)}>
                    <small>{current && "Current · "}{pages(first_page, page_count)}</small>
                    {title}
                  </button>;
                })}
              </nav>
            ) : panel === "External activity" ? <Activity expanded /> : panel === "Find" ? (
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
      {(exit ? exit.failed : saveFailed) ? (
        <div className="notice" role="alert">
          Could not save your reading position. Check free space and folder permissions.
          <button onClick={retry}>Retry</button>
          {exit && <button onClick={() => close(exit.input)}>Leave without saving</button>}
        </div>
      ) : error && (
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
