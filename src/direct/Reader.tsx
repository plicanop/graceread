import { Activity, active, useActivity } from "./Activity";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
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
import { PageStream, usePageView, ViewControls } from "./PageStream";
import { PagePin } from "./PagePin";
import { PageBrowser } from "./PageBrowser";
import { useInk } from "./Ink";
import { Compose } from "./Compose";
import { Editor, Notes, Search, type Draft } from "./Tools";
import { isWebDemoMode } from "./webDemo";
import { DemoImportNotice, DemoSavedNotice } from "./demo/DemoMenu";
import { DemoGuide } from "./demo/DemoGuide";
import { completeStep, setNextDeskView } from "./demo/demoState";

type Panel = "Navigate" | "Compose Edition" | "External activity" | "Find" | "Notes";

export function Reader({
  source,
  close,
}: {
  source: Source;
  close: (input?: File[] | string) => void;
}) {
  const { id, pageCount, title } = source;
  const demo = isWebDemoMode();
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
  const [pins, setPins] = useState<number[]>([]);
  const [pinBar, setPinBar] = useState(demo);
  const [hint, setHint] = useState("");
  const pinHintShown = useRef(false);
  useEffect(() => {
    if (!hint) return;
    const timer = window.setTimeout(() => setHint(""), 4800);
    return () => window.clearTimeout(timer);
  }, [hint]);
  const [nearTop, setNearTop] = useState(false);
  const header = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const bar = header.current!;
    const observer = new ResizeObserver(() => {
      bar.parentElement?.style.setProperty("--tools-top", bar.offsetHeight + "px");
    });
    observer.observe(bar);
    return () => observer.disconnect();
  }, []);
  function unpin(n: number) { setPins(values => values.filter(value => value !== n)); }
  const [ruler, setRuler] = useState(false);
  const band = useRef<HTMLDivElement>(null);
  function moveBand(y: number) {
    if (band.current && stage.current) band.current.style.top =
      Math.max(0, Math.min(stage.current.clientHeight - 32, y)) + "px";
  }
  type Point = {page: number; offset: number};
  const [history, setHistory] = useState<{back: Point[]; forward: Point[]}>({back: [], forward: []});
  const [page, setPage] = useState(source.page);
  const ink = useInk(id, page, demo ? setHint : undefined);
  const view = usePageView(source, page);
  useEffect(() => {
    if (demo && (view.overview || pins.length || ink.drawing)) completeStep("reader");
  }, [demo, view.overview, pins.length, ink.drawing]);
  function togglePin() {
    if (pins.includes(page)) {
      unpin(page);
      return;
    }
    setPins([...pins, page]);
    if (demo && !pinHintShown.current) {
      pinHintShown.current = true;
      setHint("Navigate to another page and pin it too to compare side-by-side.");
    }
  }
  const stage = useRef<HTMLDivElement>(null);
  const previousPage = view.double ? view.first - 2 : page - 1;
  const nextPage = view.double ? view.first + 2 : page + 1;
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
  const pending = useRef(Promise.resolve(true));
  const latest = useRef({ page: source.page, offset: source.offset });

  const refresh = useCallback(async (change?: {before: Note[]; edited?: number}) => {
    try {
      setNotes(await loadNotes(id, change));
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

  const remember = useCallback((next: number, offset: number) => {
    if (leaving || draft) return;
    if (next !== latest.current.page) {
      setPage(next);
      setSelection(null);
    }
    if (next !== latest.current.page || Math.abs(offset - latest.current.offset) > .0001)
      enqueue(next, offset);
  }, [enqueue, leaving, draft]);

  const go = useCallback(
    (next: number, anchor?: Anchor, travel?: "back" | "forward", focus = true) => {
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
      view.navigate(next, offset, focus);
      enqueue(next, offset);
      setSelection(null);
      setTarget(anchor ? { ...anchor } : undefined);
      setPage(next);
    },
    [leaving, draft, pageCount, page, history, enqueue, view.navigate],
  );

  const afterLeave = useRef<(() => void) | undefined>(undefined);
  function finishClose(input?: File[] | string) {
    if (demo) afterLeave.current?.();
    close(input);
  }

  async function flushAndClose(input?: File[] | string) {
    // A final scroll or page load may enqueue a newer point during the write.
    while (true) {
      const write = pending.current;
      const saved = await write;
      if (write !== pending.current) continue;
      if (saved) finishClose(input);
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
    if (document.activeElement?.matches(":focus-visible"))
      header.current?.querySelector<HTMLButtonElement>("[aria-expanded=true]")?.focus();
    else view.viewport.current?.focus({preventScroll: true});
    setPanel(null);
    setTarget(undefined);
  }

  function jumpFromOutline(first: number) {
    go(first);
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
        if (!demo && !draft && !leaving) chooser.current?.click();
        return;
      }
      if (draft || leaving || event.defaultPrevented) return;
      if (event.altKey && (event.key === "ArrowLeft" || event.key === "ArrowRight")) {
        event.preventDefault();
        const direction = event.key === "ArrowLeft" ? "back" : "forward";
        if (history[direction].length) go(history[direction][0].page, undefined, direction);
        return;
      }
      if (event.key !== "Escape" && (event.target instanceof HTMLTextAreaElement || event.target instanceof HTMLSelectElement)) return;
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
        else if (pins.length) setPins(values => values.slice(0, -1));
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
        go(event.key === "ArrowRight" ? nextPage : previousPage);
      }
    };
    window.addEventListener("keydown", keyboard);
    return () => window.removeEventListener("keydown", keyboard);
  }, [page, go, draft, leaving, history, ruler, toggleBookmark, panel, ink.drawing, ink.setDrawing, pins, nextPage, previousPage]);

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
    await refresh(text === null ? undefined : {before: notes, edited: draft.note?.id});
    setDraft(undefined);
    setSelection(null);
    setTarget(undefined);
    window.getSelection()?.removeAllRanges();
    setPanel("Notes");
  }

  return (
    <main
      className="reader" data-toolbar-pinned={pinBar} data-web-demo={demo || undefined}
      onPointerMove={e => {
        if (e.buttons === 0) setNearTop(e.clientY <= 56);
      }}
      onPointerLeave={() => setNearTop(false)}
      onDragOver={demo ? undefined : event => {
        event.preventDefault();
        if (!draft && event.dataTransfer.types.includes("Files")) setDragging(true);
      }}
      onDragLeave={() => setDragging(false)}
      onDrop={demo ? undefined : event => {
        event.preventDefault();
        setDragging(false);
        if (draft) return;
        const files = event.dataTransfer.files;
        if (files.length) void leave(Array.from(files));
      }}
      onPaste={demo ? undefined : event => {
        if (draft || event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement) return;
        const url = event.clipboardData.getData("text/plain").trim();
        if (/^https?:\/\//i.test(url)) {
          event.preventDefault();
          void leave(url);
        }
      }}
    >
      {demo && <><DemoImportNotice /><DemoSavedNotice /></>}
      {!demo && dragging && <div className="drop"><span>Drop to open or compose</span></div>}
      {!demo && <input hidden multiple type="file" ref={chooser} accept={extensions} disabled={!!draft || leaving}
        onChange={event => {
          const files = event.currentTarget.files;
          if (files?.length) void leave(Array.from(files));
          event.currentTarget.value = "";
        }} />}
      <header ref={header} className="reader-head" inert={leaving} data-visible={nearTop || pinBar || !!panel || !!draft}
        onPointerLeave={event => {
          if (event.currentTarget.contains(document.activeElement)
            && document.activeElement instanceof HTMLButtonElement && !document.activeElement.matches(":focus-visible"))
            document.activeElement.blur();
        }}>
        <div className="glass reader-title">
          <button disabled={!!draft || leaving} onClick={() => void leave()}>← Desk</button>
          <button title="Keep toolbar visible" aria-label="Pin toolbar" aria-pressed={pinBar}
            onClick={e => { setPinBar(!pinBar); e.currentTarget.blur(); }}>
            <svg width="15" height="15" viewBox="0 0 16 16" fill={pinBar ? "currentColor" : "none"} stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
              <path d="M5 2h6l-1 5 3 3H3l3-3zM8 10v5"/>
            </svg>
          </button>
          <h1 title={title}>{demo && "Sample · "}{title}</h1>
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
          <button aria-pressed={ink.drawing} onClick={() => { setPanel(null); setHint(""); ink.setDrawing(!ink.drawing); }}>Instant Draw</button>
          <button aria-pressed={pins.includes(page)} onClick={togglePin}>
            Pin Page{demo && pins.length > 0 && " (" + pins.length + ")"}
          </button>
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
          {!demo && <>
            <button aria-expanded={panel === "External activity"} aria-pressed={panel === "External activity"}
              onClick={() => setPanel(panel === "External activity" ? null : "External activity")}>
              Activity {running > 0 || recovery ? <span role="status">{running ? running + " active" : "Review"}</span> : null}
            </button>
            <button className="compose-cta" aria-expanded={panel === "Compose Edition"}
              onClick={() => setPanel(panel === "Compose Edition" ? null : "Compose Edition")}>Compose Interactive Edition</button>
          </>}
        </nav>
      </header>
      <div className="reading" inert={leaving}>
        <div ref={stage} className="stage" onPointerMove={e => {
          if (ruler) moveBand(e.clientY - e.currentTarget.getBoundingClientRect().top - 16);
        }}>
          <PageStream view={view} source={source} bookmarks={bookmarks} notes={notes} target={target}
            select={setSelection} remember={remember} go={go} drawing={ink.drawing} />
          {ruler && <div ref={band} className="reading-band" />}
          <div className="pins" hidden={ink.drawing}>
            {[...pins].sort((a,b) => a-b).map(n => <PagePin key={n} source={source} page={n} index={pins.indexOf(n)} notes={notes}
              jump={() => go(n)} remove={() => unpin(n)}
              raise={() => {
                if (n !== pins[pins.length - 1]) setPins(values => [...values.filter(value => value !== n), n]);
              }} />)}
          </div>
          {ink.overlay}
          {ink.error && <div role="alert" className="ink-error glass-frame">{ink.error}</div>}
          {ink.dock(delta => go(page + delta, undefined, undefined, false), pageCount)}
          <div className="glass pager" hidden={ink.drawing}>
            {demo && (hint || view.overview) && <div className="demo-reader-hint" role="status">
              {view.overview && <strong>Overview · {Math.min(pageCount, view.columns)} {pageCount === 1 ? "column" : "columns"}</strong>}
              {hint || "Click to select · Double-click or Enter to read"}
            </div>}
            <div role="group" aria-label="Page navigation">
              <button
                aria-label="Previous page"
                disabled={previousPage < 1}
                onClick={() => go(previousPage)}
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
                disabled={nextPage > pageCount}
                onClick={() => go(nextPage)}
              >
                →
              </button>
            </div>
            <span className="divider" />
            <ViewControls view={view} />
          </div>
        </div>
        {panel && (
          <aside className="glass" aria-label={panel} id={panel === "Navigate" ? "reader-outline" : undefined}>
            <div className="tools-head">
              <h2>{panel === "Compose Edition" ? "Compose Interactive Edition" : panel}</h2>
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
              <Compose doc={source} intention={intention} setIntention={setIntention} open={closePanel} started={() => setPanel("External activity")} />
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
          {exit && <button onClick={() => finishClose(exit.input)}>Leave without saving</button>}
        </div>
      ) : error && (
        <div className="notice" role="alert">
          {error}
          <button onClick={() => setError("")}>Dismiss</button>
        </div>
      )}
      {demo && <DemoGuide surface="Reader" blocked={!!draft || ink.drawing || leaving || !!panel}
        navigate={(target, arrived) => {
          if (target === "Reader") return;
          afterLeave.current = () => {
            setNextDeskView(target);
            arrived();
          };
          void leave();
        }} />}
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
