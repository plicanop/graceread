import { Activity, ActivityPill, Credentials, active, useActivity } from "./Activity";
import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState } from "react";
import { extensions, type Source } from "./library";
import { composition } from "./scope";
import { Compose } from "./Compose";
import type { Opening } from "./readingState";
import { Plate } from "./Plates";
import { Staging, useStaging } from "./Staging";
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
type View = "Desk" | "Library" | "Kept";
type Panel = "Add" | "Settings";

function Mark() {
  return (
    <svg width="28" height="28" viewBox="0 0 28 28" aria-hidden="true">
      <path d="M2 6h10l2 3 2-3h10v16H16l-2 2-2-2H2Z M14 9v15" />
      <path d="M5 2h7l2 2 2-2h7" />
    </svg>
  );
}

export function Desk({ incoming, documents, open, upload, busy, message, retry, resumeId, reduce, setReduce, opaque, setOpaque }: Props) {
  const [view, setView] = useState<View>("Desk");
  const [panel, setPanel] = useState<Panel | undefined>(incoming ? "Add" : undefined);
  const beforeLeave = useRef<(() => Promise<boolean>) | null>(null);
  const queue = useStaging(incoming);
  const locked = !!busy || queue.busy;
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
  const deck = [...documents].sort((a, b) => Number(composing.has(b.id)) - Number(composing.has(a.id)));
  const index = Math.max(0, deck.findIndex(doc => doc.id === chosen));
  const focal = deck[index];
  const neighbours = deck.length < 2 ? [] : [deck[(index + 1) % deck.length]];
  if (deck.length > 2) neighbours.push(deck[(index + deck.length - 1) % deck.length]);
  const archive = deck.filter(doc => doc !== focal && !neighbours.includes(doc));
  const filtered = documents.filter(doc => (!format || doc.format === format) &&
    doc.title.toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()));

  function move(step: number) {
    if (deck.length < 2) return;
    const focus = document.activeElement?.closest(".work");
    setChosen(deck[(index + step + deck.length) % deck.length].id);
    if (focus) requestAnimationFrame(() => document.querySelector<HTMLButtonElement>(".focal .plate")?.focus());
  }

  function dismiss() {
    (panel === "Settings" ? settings : add).current?.focus();
    const origin = trigger.current;
    if (origin) requestAnimationFrame(() => origin.focus());
    trigger.current = null;
    setTarget(undefined);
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
    function key(event: KeyboardEvent) {
      if (view === "Kept" && !panel) return;
      if (view === "Desk" && !panel && !locked && !event.ctrlKey && !event.altKey && !event.metaKey &&
          (event.key === "ArrowLeft" || event.key === "ArrowRight")) {
        event.preventDefault();
        move(event.key === "ArrowRight" ? 1 : -1);
      }
      if (event.ctrlKey && event.key.toLowerCase() === "o" && !locked) {
        event.preventDefault();
        setTarget(undefined);
        setPanel("Add");
        chooser.current?.click();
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
    window.addEventListener("pointerdown", outside);
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("pointerdown", outside);
    };
  });

  function compose(doc: Source, button: HTMLButtonElement) {
    trigger.current = button;
    setTarget(doc);
    setPanel("Add");
  }

  function choose(files: FileList | null) {
    if (!files?.length || locked) return;
    setPanel("Add");
    add.current?.focus();
    setTarget(undefined);
    queue.append(Array.from(files));
  }

  return (
    <main className={dragging ? "desk dragging" : "desk"}
      onPaste={event => {
        if (view === "Kept" || locked || event.target instanceof HTMLInputElement) return;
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
        if (!locked && event.dataTransfer.types.includes("Files")) setDragging(true);
      }}
      onDragLeave={event => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDragging(false);
      }}
      onDrop={event => {
        if (view === "Kept") return;
        event.preventDefault();
        setDragging(false);
        choose(event.dataTransfer.files);
      }}>
      <input hidden multiple type="file" ref={chooser} accept={extensions} aria-label="Choose a document"
        onChange={event => {
          choose(event.currentTarget.files);
          event.currentTarget.value = "";
        }} />
      <header className="mast">
        <div className="brand"><Mark />GraceRead</div>
        <div ref={capsule} className="instrument">
          <nav className="glass" aria-label="Headquarters">
            {(["Desk", "Library", "Kept"] as const).map(name => (
              <button key={name} aria-current={view === name} disabled={locked}
                onClick={async () => {
                  if (name !== view && beforeLeave.current && !await beforeLeave.current()) return;
                  if (panel) dismiss();
                  window.scrollTo(0, 0);
                  setView(name);
                }}>{name}</button>
            ))}
            <span className="divider" />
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
          <div className="drawer" data-open={!!panel} inert={!panel}>
            {panel && <section key={panel} aria-label={panel}>
              <div className="row">
                <h2>{panel === "Add" ? target ? "Compose Edition" : "Add documents" : "Settings"}</h2>
                <button disabled={locked} aria-label="Close" onClick={dismiss}>×</button>
              </div>
              {panel === "Settings" ? (
                <>
                <Credentials />
                <Activity />
                <label><input type="checkbox" checked={opaque} onChange={e => setOpaque(e.target.checked)} /> Reduce transparency for this session</label>
                <label><input type="checkbox" checked={reduce} onChange={e => setReduce(e.target.checked)} /> Reduce motion for this session</label>
                </>
              ) : target ? (
                <>
                  {queue.rows.length === 1 && <small>{queue.rows[0].status}</small>}
                  {queue.rows.length > 1 && <button onClick={() => setTarget(undefined)}>← Files</button>}
                  <Compose key={target.id} doc={target} intention={intention} setIntention={setIntention}
                    open={async () => { if (!beforeLeave.current || await beforeLeave.current()) open(target); }} started={async () => {
                      if (beforeLeave.current && !await beforeLeave.current()) return;
                      trigger.current = null;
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
        {view !== "Kept" && !focal && !busy && <section className="empty">
          <h1>{view === "Desk" ? "On the Desk" : "Library"}</h1>
          <p>Open a paper, manuscript or technical essay to read locally.</p>
          <button className="solid" onClick={() => { setPanel("Add"); add.current?.focus(); }}>+ Add a document</button>
        </section>}
        {view === "Desk" && focal && <>
          <section className="desk-stage" aria-label="On the Desk">
            <h1>On the Desk</h1>
            <div className="deck">
              <div className="focal">
                <Plate key={focal.id} doc={focal} open={open} compose={compose} />
              </div>
              {neighbours.map((doc, side) =>
                <div key={doc.id} className={side ? "peek previous" : "peek next"}>
                  <Plate doc={doc} open={open} compose={compose} peek={() => move(side ? -1 : 1)} />
                </div>)}
            </div>
            {deck.length > 1 && <nav className="turns" aria-label="Desk navigation">
              <button className="glass" aria-label="Previous work" onClick={() => move(-1)}>←</button>
              <span className="index" aria-live="polite">{String(index + 1).padStart(2, "0")} / {String(deck.length).padStart(2, "0")}</span>
              <button className="glass" aria-label="Next work" onClick={() => move(1)}>→</button>
            </nav>}
          </section>
          {!!archive.length && <section className="wall">
            <h2>The Archive</h2>
            <div className="archive">
              {archive.map(doc => <Plate key={doc.id} doc={doc} open={open} compose={compose} />)}
            </div>
          </section>}
        </>}
        {view === "Library" && focal && <section className="wall">
          <h1 className="sr-only">Library</h1>
          <div className="filters glass" role="search">
            <input type="search" aria-label="Search Library" value={query} placeholder="Search Library"
              onChange={event => setQuery(event.target.value)} />
            <span className="divider" />
            <span className="select-field"><select aria-label="Filter by format" value={format} onChange={event => setFormat(event.target.value)}>
              <option value="">All formats</option>
              <option value="pdf">PDF</option><option value="epub">EPUB</option>
              <option value="markdown">Markdown</option><option value="html">HTML</option>
            </select></span>
            <span className="divider" />
            <label>− <input type="range" min="170" max="420" aria-label="Plate scale" value={scale}
              onChange={event => setScale(event.target.valueAsNumber)} /> +</label>
          </div>
          <div className="archive" style={{gridTemplateColumns: `repeat(auto-fill, minmax(min(${scale}px, 100%), 1fr))`}}>
            {filtered.map(doc => <Plate key={doc.id} doc={doc} open={open} compose={compose} />)}
          </div>
          {!filtered.length && <p className="empty">No matching works.</p>}
        </section>}
      </div>
      {busy && <div role="status" className="notice">{busy}</div>}
      {message && <div role="alert" className="notice">{message}<button onClick={retry}>Refresh desk</button></div>}
      {dragging && <div className="drop"><span>DROP TO OPEN OR COMPOSE</span></div>}
    </main>
  );
}
