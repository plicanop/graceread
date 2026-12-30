import { Activity, ActivityPill, Credentials, active, useActivity } from "./Activity";
import { getVersion } from "@tauri-apps/api/app";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState } from "react";
import { extensions, type Source } from "./library";
import { composition } from "./scope";
import { Compose } from "./Compose";
import type { Opening } from "./readingState";
import { Plate } from "./Plates";
import { Staging, useStaging } from "./Staging";
import { CategoryEditor, useCategories } from "./Categories";
import { isWebDemoMode } from "./webDemo";
import { DemoEntry, loadBitcoin } from "./demo/DemoEntry";
import { DemoGuide } from "./demo/DemoGuide";
import { DemoBoundary, DemoMenu, DemoSavedNotice } from "./demo/DemoMenu";
import { advance, carouselCaption, completeStep, DEMO_DOCUMENT, demoStatus, dismissEntry, endGuide, focusStep,
  isDocumentPaste, nextDeskView, setNextDeskView, showEntryOnVisit, startGuide, type Navigate } from "./demo/demoState";
import "./desk.css";

const KeptCanvas = lazy(() => import("./KeptCanvas"));

type Props = {
  incoming?: File[] | string;
  documents: Source[];
  open: (source: Source, edition?: Opening) => void;
  upload: (file: File) => Promise<Source>;
  busy: string;
  message: string;
  retry: () => void;
  resumeId: string;
  reduce: boolean;
  setReduce: (value: boolean) => void;
  opaque: boolean;
  setOpaque: (value: boolean) => void;
};

type UpdateState =
  | { status: "idle" }
  | { status: "checking" }
  | { status: "current"; version: string }
  | { status: "available"; update: Update }
  | { status: "downloading" }
  | { status: "error"; message: string };

function progressLabel(downloaded: number, total?: number) {
  if (total && total > 0) return `Downloading… ${Math.min(100, Math.round((downloaded / total) * 100))}%`;
  if (downloaded > 0) return `Downloading… ${(downloaded / (1024 * 1024)).toFixed(1)} MB`;
  return "Downloading…";
}

function SoftwareUpdates() {
  const [currentVersion, setCurrentVersion] = useState("");
  const [state, setState] = useState<UpdateState>({ status: "idle" });
  const [progress, setProgress] = useState<{ downloaded: number; total?: number }>();

  useEffect(() => {
    let active = true;
    void getVersion().then(version => { if (active) setCurrentVersion(version); }, () => {});
    return () => { active = false; };
  }, []);

  async function checkForUpdates() {
    setState({ status: "checking" });
    setProgress(undefined);
    try {
      const update = await check();
      if (update) {
        setCurrentVersion(update.currentVersion);
        setState({ status: "available", update });
      } else {
        const version = currentVersion || await getVersion();
        setCurrentVersion(version);
        setState({ status: "current", version });
      }
    } catch {
      setState({ status: "error", message: "Could not check for updates. Check your connection and try again." });
    }
  }

  async function downloadAndRestart(update: Update) {
    setState({ status: "downloading" });
    let downloaded = 0;
    let total: number | undefined;
    setProgress({ downloaded: 0 });
    try {
      await update.downloadAndInstall(event => {
        if (event.event === "Started") {
          total = event.data.contentLength;
          setProgress({ downloaded, total });
        } else if (event.event === "Progress") {
          downloaded += event.data.chunkLength;
          setProgress({ downloaded, total });
        } else {
          setProgress({ downloaded: total ?? downloaded, total });
        }
      });
      await relaunch();
    } catch {
      setProgress(undefined);
      setState({ status: "error", message: "Could not download or install the update. Check your connection and try again." });
    }
  }

  return <div className="software-updates" style={{ display: "grid", gap: 8 }}>
    <div className="row">
      <strong>Software Updates</strong>
      {currentVersion && <small>Version v{currentVersion}</small>}
    </div>
    {state.status === "current" && <p role="status">Up to date (v{state.version})</p>}
    {state.status === "available" && <p role="status">Update available (v{state.update.version})</p>}
    {state.status === "downloading" && <p role="status">{progress ? progressLabel(progress.downloaded, progress.total) : "Starting download…"}</p>}
    {state.status === "error" && <p role="alert">{state.message}</p>}
    {state.status === "available" ? <button onClick={() => void downloadAndRestart(state.update)}>Download & Restart</button>
      : state.status === "downloading" ? <button disabled>Downloading…</button>
      : <button disabled={state.status === "checking"} onClick={() => void checkForUpdates()}>
          {state.status === "checking" ? "Checking..." : "Check for Updates"}
        </button>}
  </div>;
}

type View = "Desk" | "Library" | "Kept";
type Panel = "Add" | "Settings" | "Demo";

function Mark() {
  return (
    <svg width="28" height="28" viewBox="0 0 28 28" aria-hidden="true">
      <path d="M2 6h10l2 3 2-3h10v16H16l-2 2-2-2H2Z M14 9v15" />
      <path d="M5 2h7l2 2 2-2h7" />
    </svg>
  );
}

export function Desk({ incoming, documents, open, upload, busy, message, retry, resumeId, reduce, setReduce, opaque, setOpaque }: Props) {
  const demo = isWebDemoMode();
  const [intro, setIntro] = useState(() => demo && showEntryOnVisit());
  const demoButton = useRef<HTMLButtonElement>(null);
  const [destination] = useState<ReturnType<typeof nextDeskView>>(() => demo ? nextDeskView() : "Desk");
  const reopenEdition = useRef(destination === "Publication");
  const [view, setView] = useState<View>(destination === "Publication" ? "Desk" : destination);
  useLayoutEffect(() => { if (demo) setNextDeskView("Desk"); }, [demo]);
  const [launching, setLaunching] = useState(false);
  const [launchError, setLaunchError] = useState(false);
  const [panel, setPanel] = useState<Panel | undefined>(incoming ? "Add" : undefined);
  const [closing, setClosing] = useState<Panel>();
  const displayedPanel = panel ?? closing;
  const beforeLeave = useRef<(() => Promise<boolean>) | null>(null);
  const queue = useStaging(incoming);
  const locked = !!busy || queue.busy || launching;
  const [chosen, setChosen] = useState(resumeId);
  const [query, setQuery] = useState("");
  const [format, setFormat] = useState("");
  const [scale, setScale] = useState(212);
  const [target, setTarget] = useState<Source>();
  const trigger = useRef<HTMLButtonElement | null>(null);
  const [dragging, setDragging] = useState(false);
  const [intention, setIntention] = useState("");
  const chooser = useRef<HTMLInputElement>(null);
  const add = useRef<HTMLButtonElement>(null);
  const settings = useRef<HTMLButtonElement>(null);
  const capsule = useRef<HTMLDivElement>(null);
  const {jobs} = useActivity();
  const composing = new Set<string>();
  for (const job of jobs) {
    if (composition(job.scope) && (active(job) || job.state === "fetching")) composing.add(job.scope.documentId);
  }
  const categories = useCategories();
  const [customizing, setCustomizing] = useState(false);
  const stage = useRef<HTMLElement>(null);
  const wheelTime = useRef(-Infinity);
  const deck = documents.filter(doc => !categories.members || categories.members.has(doc.id)).sort((a, b) => Number(composing.has(b.id)) - Number(composing.has(a.id)));
  const index = Math.max(0, deck.findIndex(doc => doc.id === chosen));
  const focal = deck[index];
  const caption = demo && focal && carouselCaption(focal);
  const neighbours = deck.length < 2 ? [] : [deck[(index + 1) % deck.length]];
  if (deck.length > 2) neighbours.push(deck[(index + deck.length - 1) % deck.length]);
  const archive = deck.filter(doc => doc !== focal && !neighbours.includes(doc));
  const filtered = documents.filter(doc => (!format || doc.format === format) &&
    doc.title.toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()));

  const previousCategory = useRef(categories.active);
  useEffect(() => {
    if (demo && view === "Desk" && previousCategory.current !== categories.active) completeStep("desk");
    previousCategory.current = categories.active;
  }, [demo, view, categories.active]);

  function hideEntry() {
    if (!intro) return;
    dismissEntry();
    setIntro(false);
  }

  function finishEntry(guided: boolean) {
    hideEntry();
    if (guided) startGuide();
    else endGuide();
    requestAnimationFrame(() => (guided ? stage : demoButton).current?.focus({preventScroll: true}));
  }

  const navigate: Navigate = async (target, arrived) => {
    if (!demo || locked) return;
    setLaunching(true);
    setLaunchError(false);
    if (panel) dismiss();
    try {
      if (beforeLeave.current && !await beforeLeave.current()) return;
      if (target === "Publication" || target === "Reader") {
        const source = documents.find(item => item.id === DEMO_DOCUMENT);
        if (!source) throw Error();
        const opening = target === "Publication" ? await loadBitcoin(source) : undefined;
        arrived();
        open(source, opening);
      } else {
        setView(target);
        window.scrollTo(0, 0);
        arrived();
      }
    } catch {
      setLaunchError(true);
    } finally {
      setLaunching(false);
    }
  };

  // A Reader → Edition jump passes through the existing Desk document loader.
  useEffect(() => {
    if (!reopenEdition.current || locked) return;
    reopenEdition.current = false;
    navigate("Publication", () => {});
  }, [locked]);

  const openWork: Props["open"] = (doc, publication) => {
    hideEntry();
    if (demo && demoStatus().guide?.focus) {
      if (view === "Library") completeStep("library");
      const focus = demoStatus().guide?.focus;
      if (focus && !publication) focusStep("reader");
      else if (focus === "desk" || focus === "library") focusStep("evidence");
    }
    open(doc, publication);
  };

  function move(step: number) {
    if (deck.length < 2) return;
    if (demo) completeStep("desk");
    const focus = document.activeElement?.closest(".work");
    setChosen(deck[(index + step + deck.length) % deck.length].id);
    if (focus) requestAnimationFrame(() => document.querySelector<HTMLButtonElement>(".focal .plate")?.focus());
  }

  function dismiss() {
    (panel === "Settings" ? settings : panel === "Demo" ? demoButton : add).current?.focus();
    const origin = trigger.current;
    if (origin) requestAnimationFrame(() => origin.focus());
    trigger.current = null;
    setTarget(undefined);
    if (demo) setClosing(panel);
    setPanel(undefined);
    queue.clear();
    setIntention("");
  }

  useEffect(() => {
    if (panel) window.scrollTo(0, 0);
  }, [panel]);

  useEffect(() => {
    if (!busy && incoming) {
      add.current?.focus();
      return;
    }
    if (!busy && resumeId) document.querySelector<HTMLButtonElement>(
      `[data-id="${resumeId}"]`
    )?.focus();
  }, [busy, resumeId, incoming]);

  useLayoutEffect(() => {
    const carousel = stage.current;
    function wheel(event: WheelEvent) {
      if (!event.shiftKey || event.ctrlKey || event.metaKey || !categories.categories.length || locked || panel || customizing) return;
      const delta = event.deltaY || event.deltaX;
      if (!delta) return;
      event.preventDefault();
      if (event.timeStamp - wheelTime.current > 220) categories.step(Math.sign(delta));
      wheelTime.current = event.timeStamp;
    }
    carousel?.addEventListener("wheel", wheel, {passive: false});
    return () => carousel?.removeEventListener("wheel", wheel);
  });

  useLayoutEffect(() => {
    function paste(event: ClipboardEvent) {
      if (!intro && view !== "Kept" && !locked && !customizing && isDocumentPaste(event)) {
        event.preventDefault();
        setPanel("Add");
      }
    }
    function key(event: KeyboardEvent) {
      if (intro) {
        if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "o") event.preventDefault();
        return;
      }
      if (customizing || (view === "Kept" && !panel)) return;
      if (view === "Desk" && !panel && !locked && !event.ctrlKey && !event.altKey && !event.metaKey &&
          (event.key === "ArrowLeft" || event.key === "ArrowRight")) {
        event.preventDefault();
        move(event.key === "ArrowRight" ? 1 : -1);
      }
      if ((event.ctrlKey || (demo && event.metaKey)) && event.key.toLowerCase() === "o" && !locked) {
        event.preventDefault();
        setTarget(undefined);
        setPanel("Add");
        if (!demo) chooser.current?.click();
      }
      if (event.key === "Escape" && !locked) {
        setDragging(false);
        if (panel) dismiss();
      }
    }
    function outside(event: PointerEvent) {
      if (panel && !locked && !capsule.current?.contains(event.target as Node)) dismiss();
    }
    window.addEventListener("keydown", key);
    if (demo) window.addEventListener("paste", paste);
    window.addEventListener("pointerdown", outside);
    return () => {
      window.removeEventListener("keydown", key);
      if (demo) window.removeEventListener("paste", paste);
      window.removeEventListener("pointerdown", outside);
    };
  });

  function compose(doc: Source, button: HTMLButtonElement) {
    trigger.current = button;
    setTarget(doc);
    setPanel("Add");
  }

  function choose(files: FileList | null) {
    if (demo) { setPanel("Add"); return; }
    if (!files?.length || locked) return;
    setPanel("Add");
    add.current?.focus();
    setTarget(undefined);
    queue.append(Array.from(files));
  }

  return (
    <main className={dragging ? "desk dragging" : "desk"} data-web-demo={demo || undefined}
      onPaste={demo ? undefined : event => {
        if (view === "Kept" || locked || customizing || event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement) return;
        const url = event.clipboardData.getData("text/plain").trim();
        if (/^https?:\/\//i.test(url)) {
          event.preventDefault();
          setTarget(undefined);
          setPanel("Add");
          queue.setUrl(url);
        }
      }}
      onDragOver={event => {
        if (view === "Kept") return;
        event.preventDefault();
        if (!intro && !locked && event.dataTransfer.types.includes("Files")) setDragging(true);
      }}
      onDragLeave={event => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDragging(false);
      }}
      onDrop={event => {
        if (view === "Kept") return;
        event.preventDefault();
        setDragging(false);
        if (!intro) choose(event.dataTransfer.files);
      }}>
      {!demo && <input hidden multiple type="file" ref={chooser} accept={extensions} aria-label="Choose a document"
        onChange={event => {
          choose(event.currentTarget.files);
          event.currentTarget.value = "";
        }} />}
      <header className="mast">
        <div className="brand"><Mark />GraceRead</div>
        <div ref={capsule} className="instrument">
          <nav className="glass" aria-label="Headquarters">
            {(["Desk", "Library", "Kept"] as const).map(name => (
              <button key={name} aria-current={view === name} disabled={locked}
                onClick={async () => {
                  if (name !== view && beforeLeave.current && !await beforeLeave.current()) return;
                  if (demo && name !== view && demoStatus().guide?.focus) {
                    if (name === "Library" && demoStatus().guide?.focus === "desk") advance("desk", true);
                    focusStep(name === "Library" ? "library" : name === "Desk" ? "desk" : "kept");
                  }
                  if (panel) dismiss();
                  window.scrollTo(0, 0);
                  setView(name);
                }}>{name}</button>
            ))}
            <span className="divider" />
            {demo && <button className="demo-trigger" title="Demo Mode" ref={demoButton} aria-expanded={panel === "Demo"} disabled={locked}
              onClick={() => panel === "Demo" ? dismiss() : setPanel("Demo")}>Demo</button>}
            <button ref={settings} aria-label="Settings" aria-expanded={panel === "Settings"}
              disabled={locked} onClick={() => { if (panel) dismiss(); if (panel !== "Settings") setPanel("Settings"); }}>
              <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true">
                <path d="M1 5h4m4 0h8M1 13h8m4 0h4" />
                <circle cx="7" cy="5" r="2" /><circle cx="11" cy="13" r="2" />
              </svg>
            </button>
            <button className="solid" ref={add} disabled={locked} aria-expanded={panel === "Add"}
              onClick={() => panel === "Add" ? dismiss() : setPanel("Add")}>+ Add</button>
          </nav>
          {panel !== "Settings" && <ActivityPill />}
          <div className="drawer" data-open={!!panel} inert={!panel}
            onTransitionEnd={demo ? event => {
              if (event.target === event.currentTarget && event.propertyName === "opacity") setClosing(undefined);
            } : undefined}>
            {displayedPanel && <section key={displayedPanel} aria-label={displayedPanel}>
              <div className="row">
                <h2>{displayedPanel === "Demo" ? "Browser demo" : displayedPanel === "Add" ? demo ? "Bring your own papers" :
                  target ? "Compose Interactive Edition" : "Add documents" : "Settings"}</h2>
                <button disabled={locked} aria-label="Close" onClick={dismiss}>×</button>
              </div>
              {displayedPanel === "Demo" ? <DemoMenu
                showEntry={() => navigate("Desk", () => setIntro(true))}
                start={() => navigate("Desk", startGuide)} /> : displayedPanel === "Settings" ? (
                <>
                {demo ? <DemoBoundary /> : <><Credentials /><Activity /><SoftwareUpdates /></>}
                <label><input type="checkbox" checked={opaque} onChange={e => setOpaque(e.target.checked)} /> Reduce transparency for this session</label>
                <label><input type="checkbox" checked={reduce} onChange={e => setReduce(e.target.checked)} /> Reduce motion for this session</label>
                </>
              ) : demo ? <DemoBoundary /> : target ? (
                <>
                  {queue.rows.length === 1 && <small>{queue.rows[0].status}</small>}
                  {queue.rows.length > 1 && <button onClick={() => setTarget(undefined)}>← Files</button>}
                  <Compose key={target.id} doc={target} intention={intention} setIntention={setIntention}
                    open={async () => { if (!beforeLeave.current || await beforeLeave.current()) open(target); }} started={async () => {
                      if (beforeLeave.current && !await beforeLeave.current()) return;
                      trigger.current = null;
                      if (categories.members && !categories.members.has(target.id))
                        categories.save({active: "All Works", categories: categories.categories});
                      setChosen(target.id);
                      setView("Desk");
                      if (queue.rows.length > 1) {
                        queue.setRows(rows => rows.map(row => row.doc?.id === target.id
                          ? {...row, started: true, status: "Composition requested"} : row));
                        setTarget(undefined);
                      } else dismiss();
                    }} />
                </>
              ) : (
                <Staging queue={queue} documents={documents} upload={upload} open={async doc => {
                    if (!beforeLeave.current || await beforeLeave.current()) open(doc);
                  }}
                  choose={() => chooser.current?.click()} compose={setTarget}
                  intention={intention} setIntention={setIntention} />
              )}
            </section>}
          </div>
        </div>
      </header>
      <div className="canvas" inert={locked || !!panel}>
        {view === "Kept" && <section className="kept-stage" aria-label="Kept"
          onClickCapture={event => {
            if (event.target instanceof Element && event.target.closest('a[href^="http"]')) event.preventDefault();
          }}>
          <Suspense fallback={<div className="waiting" role="status">Opening Kept…</div>}>
            <KeptCanvas documents={documents} open={open} beforeLeave={beforeLeave} />
          </Suspense>
        </section>}
        {view !== "Kept" && !documents.length && !busy && <section className="empty">
          <h1>{view === "Desk" ? "On the Desk" : "Library"}</h1>
          {demo ? <><p>Samples could not be loaded.</p><button onClick={retry}>Retry</button></> : <>
            <p>Open a paper, manuscript or technical essay to read locally.</p>
            <button className="solid" onClick={() => { setPanel("Add"); add.current?.focus(); }}>+ Add a document</button>
          </>}
        </section>}
        {view === "Desk" && documents.length > 0 && <>
          <section className="desk-stage" aria-label="On the Desk" ref={stage} tabIndex={0}
            onKeyDown={event => {
              if (event.ctrlKey || event.metaKey || event.altKey || !categories.categories.length) return;
              if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
              event.preventDefault();
              stage.current?.focus({preventScroll: true});
              categories.step(event.key === "ArrowUp" ? -1 : 1);
            }}>
            <h1>On the Desk</h1>
            {focal ? <div className="deck">
              <div className="focal">
                <Plate key={focal.id} doc={focal} open={openWork} compose={compose} />
              </div>
              {neighbours.map((doc, side) =>
                <div key={doc.id} className={side ? "peek previous" : "peek next"}>
                  <Plate doc={doc} open={open} compose={compose} peek={() => move(side ? -1 : 1)} />
                </div>)}
            </div> : <p className="glass-frame empty-category">Choose works for this category in Customize.</p>}
            {caption && <div className="demo-caption" role="status" aria-atomic="true">
              <div key={focal.id}>
                <strong>{caption.badge}</strong>
                <p>{caption.text}</p>
              </div>
            </div>}
            <nav className="turns" aria-label="Desk navigation">
              <div className="row category-turn">
                <button className="glass" disabled={!categories.categories.length} aria-label="Previous category" onClick={() => categories.step(-1)}>↑</button>
                <strong aria-live="polite">{categories.active}</strong>
                <button className="glass" disabled={!categories.categories.length} aria-label="Next category" onClick={() => categories.step(1)}>↓</button>
              </div>
              <div className="row">
                <button className="glass" disabled={deck.length < 2} aria-label="Previous work" onClick={() => move(-1)}>←</button>
                <span className="index" aria-live="polite">{String(focal ? index + 1 : 0).padStart(2, "0")} / {String(deck.length).padStart(2, "0")}</span>
                <button className="glass" disabled={deck.length < 2} aria-label="Next work" onClick={() => move(1)}>→</button>
                <button className="glass customize" aria-haspopup="dialog" onClick={() => setCustomizing(true)}>+ Customize</button>
              </div>
              {categories.error && <p role="alert">{categories.error}</p>}
            </nav>
          </section>
          {!!archive.length && <section className="wall">
            <h2>The Archive</h2>
            <div className="archive">
              {archive.map(doc => <Plate key={doc.id} doc={doc} open={openWork} compose={compose} />)}
            </div>
          </section>}
        </>}
        {view === "Library" && documents.length > 0 && <section className="wall">
          <h1 className="sr-only">Library</h1>
          <div className="filters glass" role="search">
            <input type="search" aria-label="Search Library" value={query} placeholder="Search Library"
              onChange={event => { setQuery(event.target.value); if (demo) completeStep("library"); }} />
            <span className="divider" />
            <span className="select-field"><select aria-label="Filter by format" value={format} onChange={event => { setFormat(event.target.value); if (demo) completeStep("library"); }}>
              <option value="">All formats</option>
              <option value="pdf">PDF</option><option value="epub">EPUB</option>
              <option value="markdown">Markdown</option><option value="html">HTML</option>
            </select></span>
            <span className="divider" />
            <label>− <input type="range" min="170" max="420" aria-label="Plate scale" value={scale}
              onChange={event => { setScale(event.target.valueAsNumber); if (demo) completeStep("library"); }} /> +</label>
          </div>
          <div className="archive" style={{gridTemplateColumns: `repeat(auto-fill, minmax(min(${scale}px, 100%), 1fr))`}}>
            {filtered.map(doc => <Plate key={doc.id} doc={doc} open={demo ? openWork : open} compose={compose} />)}
          </div>
          {!filtered.length && <p className="empty">No matching works.</p>}
        </section>}
      </div>
      {customizing && <CategoryEditor desk={categories} documents={documents} close={() => setCustomizing(false)} />}
      {demo && intro && documents.length > 0 && <DemoEntry finish={finishEntry} />}
      {demo && <DemoGuide surface={view} navigate={navigate}
        blocked={locked || customizing || !!panel || intro} />}
      {launchError && <div role="alert" className="notice">Could not open the sample. Try again or read directly from Desk.
        <button onClick={() => setLaunchError(false)}>Dismiss</button></div>}
      {demo && view !== "Kept" && !panel && <DemoSavedNotice />}
      {busy && <div role="status" className="notice">{busy}</div>}
      {message && <div role="alert" className="notice">{message}<button onClick={retry}>Refresh desk</button></div>}
      {dragging && <div className="drop"><span>{demo ? "Open your own files in the Linux app" : "DROP TO OPEN OR COMPOSE"}</span></div>}
    </main>
  );
}
