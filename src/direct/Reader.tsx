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
import { PageBrowser } from "./PageBrowser";
import { useInk } from "./Ink";
import { Compose } from "./Compose";
import { Editor, Notes, Search, type Draft } from "./Tools";

type Panel = "Navigate" | "Compose Edition" | "External activity" | "Find" | "Notes";

export function Reader({
  source,
  close,
}: {
  source: Source;
  close: (input?: File[] | string) => void;
}) {
  const { id, pageCount, title } = source;
  const bookmarkKey = "graceread.bookmarks.v1:" + id;
  const [bookmarks, setBookmarks] = useState<number[] | null>(() => {
    try {
      const saved: number[] = JSON.parse(localStorage.getItem(bookmarkKey) ?? "[]");
      return Array.isArray(saved) ? saved.filter(n => Number.isInteger(n) && n > 0 && n <= pageCount) : null;
    } catch { return null; }
  });
  const toggleBookmark = useCallback((n: number) => {
    if (!bookmarks) return setError("Could not read your local bookmarks.");
    const next = bookmarks.includes(n) ? bookmarks.filter(x => x !== n) : [...bookmarks, n].sort((a,b) => a-b);
    try {
      localStorage.setItem(bookmarkKey, JSON.stringify(next));
      setBookmarks(next);
    } catch { setError("Could not save your bookmark on this device."); }
  }, [bookmarks, bookmarkKey]);
  const [intention, setIntention] = useState("");
  const [pinned, setPinned] = useState<number>();
  const [ruler, setRuler] = useState(false);
  const band = useRef<HTMLDivElement>(null);
  function moveBand(y: number) {
    if (band.current && stage.current) band.current.style.top =
      Math.max(0, Math.min(stage.current.clientHeight - 32, y)) + "px";
  }
  type Point = {page: number; offset: number};
  const [history, setHistory] = useState<{back: Point[]; forward: Point[]}>({back: [], forward: []});
  const [page, setPage] = useState(source.page);
  const ink = useInk(id, page);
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
    (next: number, anchor?: Anchor, travel?: "back" | "forward") => {
      if (
        leaving ||
        draft ||
        !Number.isInteger(next) ||
        next < 1 ||
        next > pageCount
      )
        return;
      const point = latest.current;
      const offset = travel ? history[travel][0].offset : 0;
      if (travel) {
        const opposite = travel === "back" ? "forward" : "back";
        setHistory({...history, [travel]: history[travel].slice(1), [opposite]: [point, ...history[opposite]]});
      } else if (Math.abs(next - page) > 1) {
        setHistory({back: [point, ...history.back], forward: []});
      }
      if (next !== page) {
        initial.current = offset;
        enqueue(next, offset);
      } else if (travel) {
        const view = stage.current?.querySelector(".viewport");
        if (view) view.scrollTop = offset * (view.scrollHeight - view.clientHeight);
      }
      setRestoreZoom(undefined);
      setSelection(null);
      setTarget(anchor ? { ...anchor } : undefined);
      setPage(next);
    },
    [leaving, draft, pageCount, page, history, enqueue],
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
    document.querySelector<HTMLButtonElement>(".reader-head [aria-expanded=true]")?.focus();
    setPanel(null);
    setTarget(undefined);
  }

  function jumpFromOutline(first: number) {
    go(first);
    if (page === first) stage.current?.querySelector(".viewport")?.scrollTo(0, 0);
    closePanel();
  }

  useEffect(() => {
    if (panel !== "Navigate") return;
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
      if (event.altKey && (event.key === "ArrowLeft" || event.key === "ArrowRight")) {
        event.preventDefault();
        const direction = event.key === "ArrowLeft" ? "back" : "forward";
        if (history[direction].length) go(history[direction][0].page, undefined, direction);
        return;
      }
      if (event.target instanceof HTMLTextAreaElement || event.target instanceof HTMLSelectElement) return;
      if (event.ctrlKey && event.key.toLowerCase() === "b") {
        event.preventDefault();
        if (!event.repeat) toggleBookmark(page);
        return;
      }
      if (event.ctrlKey && event.key === "f") {
        event.preventDefault();
        setPanel("Find");
        document.querySelector<HTMLInputElement>(".find input")?.select();
        return;
      }
      if (event.key === "Escape") {
        setSelection(null);
        if (panel) closePanel();
        else if (ink.drawing) ink.setDrawing(false);
        else if (pinned) setPinned(undefined);
        else setRuler(false);
      }
      if (
        event.target instanceof HTMLInputElement ||
        event.altKey ||
        event.ctrlKey ||
        event.metaKey
      )
        return;
      if (event.key.toLowerCase() === "r" && !event.repeat) setRuler(value => !value);
      if (ruler && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
        event.preventDefault();
        moveBand((band.current?.offsetTop ?? 0) + (event.key === "ArrowDown" ? 26 : -26));
      }
      if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
        event.preventDefault();
        go(page + (event.key === "ArrowRight" ? 1 : -1));
      }
    };
    window.addEventListener("keydown", keyboard);
    return () => window.removeEventListener("keydown", keyboard);
  }, [page, go, draft, leaving, history, ruler, toggleBookmark, panel, ink.drawing, ink.setDrawing, pinned]);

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
        <div className="glass reader-title">
          <button disabled={!!draft || leaving} onClick={() => void leave()}>← Desk</button>
          <h1 title={title}>{title}</h1>
          {(["back", "forward"] as const).map(dir =>
            <button key={dir} disabled={!history[dir].length} aria-label={"Jump " + dir}
              title={dir === "back" ? "Back · Alt+←" : "Forward · Alt+→"}
              onClick={() => go(history[dir][0].page, undefined, dir)}>{dir === "back" ? "↶" : "↷"}</button>)}
        </div>
        <nav className="glass" aria-label="Reading tools">
          <button aria-label="Pages, Outline and Bookmarks" aria-expanded={panel === "Navigate"}
            aria-pressed={panel === "Navigate"} onClick={() => setPanel(panel === "Navigate" ? null : "Navigate")}>
            {source.format === "pdf" ? "Pages" : "Outline"}
          </button>
          <button title="Bookmark · Ctrl+B" aria-pressed={!!bookmarks?.includes(page)}
            onClick={() => toggleBookmark(page)}>Bookmark</button>
          <button aria-pressed={ink.drawing} onClick={() => { setPanel(null); ink.setDrawing(!ink.drawing); }}>Instant Draw</button>
          <button aria-pressed={pinned === page} onClick={() => setPinned(pinned === page ? undefined : page)}>Pin Page</button>
          <button aria-pressed={ruler} title="Reading ruler · R" onClick={() => setRuler(!ruler)}>Ruler</button>
          {(["Find", "Notes"] as const).map(name => <button key={name} aria-expanded={panel === name}
            aria-pressed={panel === name} onClick={() => {
              setPanel(panel === name ? null : name);
              setTarget(undefined);
            }}>{name}{name === "Notes" && notes.length ? " · " + notes.length : ""}</button>)}
          <button
            className={selection ? "solid" : ""}
            onClick={() => annotate(selection ?? { page, range: null })}
          >
            {selection ? "Annotate" : "Add note"}
          </button>
          <button aria-expanded={panel === "External activity"} aria-pressed={panel === "External activity"}
            onClick={() => setPanel(panel === "External activity" ? null : "External activity")}>
            Activity {running > 0 || recovery ? <span role="status">{running ? running + " active" : "Review"}</span> : null}
          </button>
          <button className="solid" aria-expanded={panel === "Compose Edition"}
            onClick={() => setPanel(panel === "Compose Edition" ? null : "Compose Edition")}>Compose Edition</button>
        </nav>
      </header>
      <div className="reading" inert={leaving}>
        <div ref={stage} className="stage" onPointerMove={e => {
          if (ruler) moveBand(e.clientY - e.currentTarget.getBoundingClientRect().top - 16);
        }}>
          <SourcePage
            key={page}
            source={source}
            page={page}
            offset={initial.current}
            zoom={zoom}
            restoreZoom={restoreZoom}
            target={target}
            notes={notes}
            overlay={<>{ink.overlay}{bookmarks?.includes(page) && <span className="ribbon" aria-label="Bookmarked" />}</>}
            select={setSelection}
            remember={remember}
          />
          {ruler && <div ref={band} className="reading-band" />}
          {pinned && <section className="glass-frame reference" aria-label="Reference Peek">
            <div className="row">
              <button onClick={() => go(pinned)}>Reference Peek · p. {pinned}</button>
              <button aria-label="Unpin page" onClick={() => setPinned(undefined)}>×</button>
            </div>
            <div className="peek-body">
              <SourcePage key={pinned} peek source={source} page={pinned} notes={notes} offset={0} zoom={640} />
            </div>
          </section>}
          {ink.error && <div role="alert" className="ink-error glass-frame">{ink.error}</div>}
          {ink.dock(delta => go(page + delta), pageCount)}
          <div className="glass pager" hidden={ink.drawing}>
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
                Page <input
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
                disabled={zoom <= 260}
                onClick={() => scale(Math.max(260, zoom - 100))}
              >
                −
              </button>
              <button aria-label="Reset zoom" title="Reset zoom to 100%" onClick={() => scale(760)}>
                {Math.round(zoom / 7.6)}%
              </button>
              <button
                aria-label="Zoom in"
                disabled={zoom >= 1660}
                onClick={() => scale(Math.min(1660, zoom + 100))}
              >
                ＋
              </button>
              <button className="fit" title="Fit width" onClick={() =>
                scale(source.format === "pdf" ? Math.min(1660, Math.max(260, (stage.current?.clientWidth ?? 810) - 52)) : 760)}>Fit</button>
            </div>
          </div>
        </div>
        {panel && (
          <aside className="glass" aria-label={panel} id={panel === "Navigate" ? "reader-outline" : undefined}>
            <div className="tools-head">
              <h2>{panel}</h2>
              <button
                aria-label="Close panel"
                onClick={closePanel}
              >
                ×
              </button>
            </div>
            {panel === "Navigate" ? (
              <PageBrowser source={source} page={page} bookmarks={bookmarks ?? []} jump={jumpFromOutline} toggle={toggleBookmark} />
            ) : panel === "Compose Edition" ? (
              <Compose doc={source} intention={intention} setIntention={setIntention} open={closePanel} started={closePanel} />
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
