import { useRef, useState } from "react";
import { localError, type Source } from "./library";

type Row = { file: File; doc?: Source; status: string; failed?: boolean; started?: boolean };
const stageFiles = (files: File[]): Row[] => files.map(file => ({file, status: "Ready"}));

function fileSize(bytes: number) {
  if (bytes < 1024) return bytes + " B";
  return bytes < 1024 ** 2 ? (bytes / 1024).toFixed(1) + " KiB" : (bytes / 1024 ** 2).toFixed(1) + " MiB";
}

export function useStaging(incoming?: File[] | string) {
  const [rows, setRows] = useState(() => stageFiles(Array.isArray(incoming) ? incoming : []));
  const [url, setUrl] = useState(typeof incoming === "string" ? incoming : "");
  const [busy, setBusy] = useState(false);
  const [mode, setMode] = useState<"direct" | "compose">("direct");
  function append(files: File[]) {
    setRows(old => [...old, ...stageFiles(files)]);
    setUrl("");
  }
  function clear() {
    setRows([]);
    setUrl("");
    setMode("direct");
  }
  return {rows, setRows, url, setUrl, busy, setBusy, mode, setMode, append, clear};
}

export function Staging({queue, documents, upload, choose, open, compose, intention, setIntention}: {
  queue: ReturnType<typeof useStaging>;
  documents: Source[];
  upload: (file: File) => Promise<Source>;
  choose: () => void;
  open: (doc: Source) => void;
  compose: (doc: Source) => void;
  intention: string;
  setIntention: (value: string) => void;
}) {
  const {rows, setRows, url, setUrl, busy, setBusy, mode, setMode} = queue;
  const importing = useRef(false);
  async function run(action: typeof mode, retry?: Row) {
    if (importing.current) return;
    importing.current = true;
    setBusy(true);
    setMode(action);
    const known = new Set(documents.map(doc => doc.id));
    const next = [...rows];
    try {
      for (const [index, row] of rows.entries()) {
        if (row.doc || (retry && retry !== row)) continue;
        const {file} = row;
        next[index] = {file, status: "Opening locally…"};
        setRows([...next]);
        try {
          const doc = await upload(file);
          const duplicate = known.has(doc.id);
          known.add(doc.id);
          next[index] = {file, doc, status: duplicate ? "Duplicate · using library copy" : "Added"};
        } catch (error) {
          next[index] = {file, failed: true, status: localError(error)};
        }
        setRows([...next]);
      }
      if (next.length === 1 && next[0].doc) {
        if (action === "compose") compose(next[0].doc);
        else if (next[0].status === "Added") open(next[0].doc);
      }
    } finally {
      importing.current = false;
      setBusy(false);
    }
  }

  const ready = rows.some(row => !row.doc);
  return <>
    <div className="row choose">
      <button className="glass" disabled={busy} onClick={choose}>Choose files</button>
      <small>Ctrl+O · PDF, EPUB, Markdown or saved HTML · 128 MiB each</small>
    </div>
    {!!rows.length && <ul className="queue" aria-live="polite">
      {rows.map(({file, doc, failed, status, started}, i) =>
        <li key={i}>
          <div className="file-row">
            <strong>{file.name}</strong>
            <span>{fileSize(file.size)}</span>
            <span role={failed ? "alert" : undefined}>{status}</span>
          </div>
          {failed && <button disabled={busy} onClick={() => void run(mode, rows[i])}>Retry</button>}
          {doc && !busy && !started && (mode === "compose"
            ? <button onClick={() => compose(doc)}>Review scope</button>
            : <button onClick={() => open(doc)}>Open locally</button>)}
          <button aria-label={"Remove " + file.name} disabled={busy}
            onClick={() => setRows(rows.filter((_, n) => n !== i))}>×</button>
        </li>)}
    </ul>}
    <input type="url" value={url} aria-label="Source URL" placeholder="Paste a URL"
      disabled={busy} onChange={e => setUrl(e.target.value)} />
    {url && <p>URL fetching is unavailable. Choose a saved PDF or HTML file to read offline.</p>}
    <input disabled={busy} value={intention} onChange={e => setIntention(e.target.value)}
      aria-label="Reading intention" placeholder="What would you like to understand? (optional)" />
    <div className="row">
      <button className="solid" disabled={!ready || busy} onClick={() => void run("direct")}>Read Directly (Local)</button>
      <button className="glass" disabled={!ready || busy} onClick={() => void run("compose")}>Compose Edition</button>
    </div>
    <p>Direct reading uses no AI. Composition adds files locally first. Review scope and cost for each work before sending anything.</p>
  </>;
}
