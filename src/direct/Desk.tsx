import { Activity, Credentials, active, useActivity } from "./Activity";
import { useEffect, useRef, useState } from "react";
import { extensions, type Source } from "./library";
import { composition } from "./scope";
import { Compose } from "./Compose";
import type { Opening } from "./readingState";
import { Plate } from "./Plates";
import "./desk.css";

type Props = {
  incoming?: File | string;
  documents: Source[];
  open: (source: Source, edition?: Opening) => void;
  upload: (file: File) => Promise<Source | undefined>;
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
  const [file, setFile] = useState<File | undefined>(incoming instanceof File ? incoming : undefined);
  const [url, setUrl] = useState(typeof incoming === "string" ? incoming : "");
  const [target, setTarget] = useState<Source>();
  const trigger = useRef<HTMLButtonElement | null>(null);
  const [dragging, setDragging] = useState(false);
  const [warning, setWarning] = useState("");
  const [intention, setIntention] = useState("");
  const chooser = useRef<HTMLInputElement>(null);
  const add = useRef<HTMLButtonElement>(null);
  const settings = useRef<HTMLButtonElement>(null);
  const capsule = useRef<HTMLDivElement>(null);
  const {jobs} = useActivity();
  const [latest] = documents;
  const deskIds = new Set([latest?.id]);
  for (const job of jobs) {
    if (composition(job.scope) && (active(job) || job.state === "fetching")) deskIds.add(job.scope.documentId);
  }
  const onDesk = documents.filter(doc => deskIds.has(doc.id));
  const archive = documents.filter(doc => !deskIds.has(doc.id));

  function dismiss() {
    (panel === "Settings" ? settings : add).current?.focus();
    const origin = trigger.current;
    if (origin) requestAnimationFrame(() => origin.focus());
    trigger.current = null;
    setTarget(undefined);
    setPanel(undefined);
    setWarning("");
    setIntention("");
    setFile(undefined);
    setUrl("");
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

  useEffect(() => {
    function key(event: KeyboardEvent) {
      if (event.ctrlKey && event.key.toLowerCase() === "o" && !busy) {
        event.preventDefault();
        setPanel("Add");
        chooser.current?.click();
      }
      if (event.key === "Escape" && !busy) {
        setDragging(false);
        if (panel) dismiss();
      }
    }
    function outside(event: PointerEvent) {
      if (panel && !busy && !capsule.current?.contains(event.target as Node)) dismiss();
    }
    window.addEventListener("keydown", key);
    window.addEventListener("pointerdown", outside);
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("pointerdown", outside);
    };
  }, [busy, panel]);

  function compose(doc: Source, button: HTMLButtonElement) {
    trigger.current = button;
    setTarget(doc);
    setPanel("Add");
  }

  async function importFile(read: boolean) {
    if (!file) return;
    const doc = await upload(file);
    if (!doc) return;
    if (read) open(doc);
    else setTarget(doc);
  }

  function choose(files: FileList | null) {
    if (!files?.length || busy) return;
    setPanel("Add");
    add.current?.focus();
    setUrl("");
    setTarget(undefined);
    setFile(files.length === 1 ? files[0] : undefined);
    setWarning(files.length === 1 ? "" : "Choose one file at a time.");
  }

  return (
    <main className={dragging ? "desk dragging" : "desk"}
      onDragOver={event => {
        event.preventDefault();
        if (!busy && event.dataTransfer.types.includes("Files")) setDragging(true);
      }}
      onDragLeave={event => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDragging(false);
      }}
      onDrop={event => {
        event.preventDefault();
        setDragging(false);
        choose(event.dataTransfer.files);
      }}>
      <input hidden type="file" ref={chooser} accept={extensions} aria-label="Choose a document"
        onChange={event => {
          choose(event.currentTarget.files);
          event.currentTarget.value = "";
        }} />
      <header className="mast">
        <div className="brand"><Mark />GraceRead</div>
        <div ref={capsule} className="instrument">
          <nav className="glass" aria-label="Headquarters">
            {(["Desk", "Library", "Kept"] as const).map(name => (
              <button key={name} aria-current={view === name} disabled={!!busy}
                onClick={() => { if (panel) dismiss(); setView(name); }}>{name}</button>
            ))}
            <span className="divider" />
            <button ref={settings} aria-label="Settings" aria-expanded={panel === "Settings"}
              disabled={!!busy} onClick={() => panel === "Settings" ? dismiss() : setPanel("Settings")}>
              <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true">
                <path d="M1 5h4m4 0h8M1 13h8m4 0h4" />
                <circle cx="7" cy="5" r="2" /><circle cx="11" cy="13" r="2" />
              </svg>
            </button>
            <button className="solid" ref={add} disabled={!!busy} aria-expanded={panel === "Add"}
              onClick={() => panel === "Add" ? dismiss() : setPanel("Add")}>+ Add</button>
          </nav>
          <div className="drawer" data-open={!!panel} inert={!panel}>
            {panel && <section key={panel} aria-label={panel}>
              <div className="row">
                <h2>{panel === "Add" ? target ? "Compose Edition" : "Add a document" : "Settings"}</h2>
                <button disabled={!!busy} aria-label="Close" onClick={dismiss}>×</button>
              </div>
              {panel === "Settings" ? (
                <>
                <Credentials />
                <Activity />
                <label><input type="checkbox" checked={opaque} onChange={e => setOpaque(e.target.checked)} /> Reduce transparency for this session</label>
                <label><input type="checkbox" checked={reduce} onChange={e => setReduce(e.target.checked)} /> Reduce motion for this session</label>
                </>
              ) : target ? (
                <Compose key={target.id} doc={target} intention={intention} setIntention={setIntention}
                  open={() => open(target)} started={() => {
                    trigger.current = null;
                    setView("Desk");
                    dismiss();
                    requestAnimationFrame(() => document.querySelector<HTMLButtonElement>(
                      `[data-id="${target.id}"]`
                    )?.focus());
                  }} />
              ) : (
                <>
                  <div className="row choose">
                    <button disabled={!!busy} onClick={() => chooser.current?.click()}>Choose file</button>
                    <span>{file?.name ?? "Ctrl+O"}</span>
                  </div>
                  <small>PDF, EPUB, Markdown or saved HTML · up to 128 MiB</small>
                  <input type="url" value={url} aria-label="Source URL" placeholder="Or paste a URL"
                    disabled={!!busy} onChange={e => { setUrl(e.target.value); setFile(undefined); }} />
                  {url && <p>URL fetching is unavailable. Choose a saved PDF or HTML file to read offline.</p>}
                  <input value={intention} onChange={e => setIntention(e.target.value)} aria-label="Reading intention" placeholder="What would you like to understand? (optional)" />
                  <div className="row">
                    <button className="solid" disabled={!file || !!busy}
                      onClick={() => void importFile(true)}>Read Directly</button>
                    <button disabled={!file || !!busy} onClick={() => void importFile(false)}>Compose Edition</button>
                  </div>
                  <p>Direct reading stays on this device. Compose Edition adds the file locally and checks eligibility before you review the scope and cost.</p>
                  {warning && <p role="alert">{warning}</p>}
                </>
              )}
            </section>}
          </div>
        </div>
      </header>
      <div className="canvas" inert={!!busy || !!panel}>
        {view === "Kept" || (!latest && !busy) ? (
          <section className="empty">
            {view === "Desk" && <Activity />}
            <h1>{view === "Kept" ? "Kept" : view === "Desk" ? "On the Desk" : "Library"}</h1>
            {view === "Kept" ? <p>Discoveries you choose to keep will appear here.</p> : <>
              <p>Open a paper, manuscript or technical essay to read locally.</p>
              <button className="solid" onClick={() => { setPanel("Add"); add.current?.focus(); }}>+ Add a document</button>
            </>}
          </section>
        ) : latest && (
          <>
            <h1>{view === "Desk" ? "On the Desk" : "Library"}</h1>
            {view === "Desk" && <Activity />}
            {view === "Desk" && onDesk.map(doc => <Plate key={doc.id} doc={doc} open={open} compose={compose} />)}
            {view === "Desk" && archive.length > 0 && <h2>The Archive</h2>}
            <div className="archive">
              {(view === "Desk" ? archive : documents).map(doc => <Plate key={doc.id} doc={doc} open={open} compose={compose} />)}
            </div>
          </>
        )}
      </div>
      {busy && <div role="status" className="notice">{busy}</div>}
      {message && <div role="alert" className="notice">{message}<button onClick={retry}>Refresh desk</button></div>}
      {dragging && <div className="drop"><span>Drop to open or compose</span></div>}
    </main>
  );
}
