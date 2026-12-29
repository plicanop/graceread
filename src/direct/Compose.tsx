import { useEffect, useRef, useState } from "react";
import { explain, useActivity } from "./Activity";
import { previewAction, startJob, type ActionPreview } from "./jobs";
import type { CompositionScope } from "./editions";
import type { Source } from "./library";
import { composition, pages, scopeLabel, unavailable } from "./scope";

export function Compose({doc, intention, setIntention, open, started}: {
  doc: Source;
  intention: string;
  setIntention: (value: string) => void;
  open: () => void;
  started: () => void;
}) {
  const {receive, jobs} = useActivity();
  const [index, setIndex] = useState(0);
  const [preview, setPreview] = useState<ActionPreview & {scope: CompositionScope}>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);
  const disclosure = useRef<HTMLDivElement>(null);
  useEffect(() => { if (preview) disclosure.current?.focus(); }, [preview]);
  const reason = unavailable(doc);
  const chapters = doc.eligibility?.triage === "chapters" ? doc.eligibility.chapters : [];
  const chapter = chapters[index];
  const uncertain = jobs.some(({scope, state}) => composition(scope) &&
    scope.documentId === doc.id && state === "uncertain");

  async function submit() {
    setBusy(true);
    setError("");
    try {
      if (preview) {
        setPreview(undefined);
        receive(await startJob(preview.grantId));
        if (mounted.current) started();
        return;
      }
      const target = {documentId: doc.id, intention: intention.trim() || null};
      if (target.intention && new TextEncoder().encode(target.intention).length > 2000) {
        setError("Shorten your reading intention to 2,000 UTF-8 bytes or fewer.");
        return;
      }
      const result = await previewAction(chapter
        ? {...target, kind: "composeChapter", chapterIndex: index}
        : {...target, kind: "composeFull"});
      const {scope} = result;
      if (!result.grantId || result.provider !== "Sarvam" || result.mayCost !== true ||
          !composition(scope) || scope.documentId !== doc.id || scope.intention !== target.intention ||
          (chapter ? scope.kind !== "composeChapter" || scope.chapterIndex !== index ||
            scope.firstPage !== chapter.first_page || scope.pageCount !== chapter.page_count
            : scope.kind !== "composeFull")) throw Error();
      setPreview({...result, scope});
    } catch (failure) {
      setError(explain(failure));
    } finally {
      setBusy(false);
    }
  }

  return <>
    <strong>{doc.title}</strong>
    {preview ? <div className="disclosure" role="status" tabIndex={-1} ref={disclosure}>
      <strong>{scopeLabel(preview.scope, doc)}</strong>
      <p>{preview.scope.intention || "No reading intention"}</p>
      <p>This material and any reading intention go to Sarvam for external processing.
        {" "}Sarvam may use credits.</p>
      {uncertain && <p>An earlier request may already have incurred charges. This is a new request.</p>}
    </div> : reason ? <p>{reason}</p> : <>
      {chapter ? <label>Eligible chapter
        <span className="select-field"><select autoFocus disabled={busy} value={index} onChange={e => setIndex(Number(e.target.value))}>
          {chapters.map((item, i) => <option key={i} value={i}>
            {item.title} · {pages(item.first_page, item.page_count)}
          </option>)}
        </select></span>
      </label> : <small>Full document · {doc.pageCount} pages</small>}
      <input autoFocus={!chapter} disabled={busy} value={intention} onChange={e => setIntention(e.target.value)}
        aria-label="Reading intention" placeholder="What would you like to understand? (optional)" />
    </>}
    <div className="row">
      <button onClick={open}>Read Directly</button>
      {preview && <button onClick={() => setPreview(undefined)}>Back</button>}
      <button className="solid" disabled={busy || !!reason} onClick={submit}>
        {preview ? "Start composition" : "Compose Edition"}
      </button>
    </div>
    {error && <p role="alert">{error}</p>}
    <p>Read Directly stays on this device and uses no AI credits.</p>
  </>;
}
