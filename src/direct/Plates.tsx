import { useEffect, useState } from "react";
import { flushSync } from "react-dom";
import { active, useActivity } from "./Activity";
import { LiveBlueprint, Topology } from "./Blueprint";
import { getEdition, listEditions, type Edition } from "./editions";
import { composition, unavailable } from "./scope";
import type { Source } from "./library";

const formats = { pdf: "PDF", markdown: "Markdown", epub: "EPUB", html: "Web snapshot" };
const units = { pdf: "Page", markdown: "Section", epub: "Chapter", html: "Essay" };

export function Plate({ doc, open, compose }: {
  doc: Source;
  open: (source: Source, edition?: Edition) => void;
  compose: (source: Source, button: HTMLButtonElement) => void;
}) {
  const {jobs} = useActivity();
  const related = jobs.filter(({scope}) => composition(scope) && scope.documentId === doc.id);
  const running = related.filter(job => active(job) || job.state === "fetching");
  const completed = related.filter(job => job.state === "completed").map(job => job.id).sort().join(",");
  const [edition, setEdition] = useState<Edition>();
  const [failed, setFailed] = useState(false);
  const reason = unavailable(doc);
  useEffect(() => {
    let closed = false;
    async function load() {
      const [primary] = await listEditions(doc.id);
      if (closed || !primary) return;
      const saved = await getEdition(primary.id);
      if (!saved || saved.summary.id !== primary.id || saved.summary.scope.documentId !== doc.id ||
          saved.blueprint.schemaVersion !== 1) throw Error();
      if (!closed) {
        setEdition(saved);
        setFailed(false);
      }
    }
    void load().catch(() => { if (!closed) setFailed(true); });
    return () => { closed = true; };
  }, [doc.id, completed]);
  const progress = (doc.page - 1 + doc.offset) / doc.pageCount;
  function enter(button: HTMLButtonElement) {
    const image = button.querySelector("img");
    if (!edition || !image || !document.startViewTransition || button.closest(".reduce") ||
        matchMedia("(prefers-reduced-motion: reduce)").matches) {
      open(doc, edition);
      return;
    }
    image.style.viewTransitionName = "topology";
    document.startViewTransition(() => flushSync(() => open(doc, edition)));
  }
  return (
    <article className="work">
      <button className="plate" data-id={doc.id} onClick={e => enter(e.currentTarget)}>
        <span className="plate-title">{doc.title}</span>
        {!running.length && edition && <Topology key={edition.summary.id} edition={edition} />}
        {progress > 0 && <span className="progress" style={{ width: progress * 100 + "%" }} />}
      </button>
      {running.map(job => <LiveBlueprint key={job.id} id={job.id} />)}
      <div className="plate-meta">
        <span>{formats[doc.format]} · {units[doc.format]} {doc.page} / {doc.pageCount}
          {edition && " · Edition " + edition.summary.version}</span>
        <button onClick={() => open(doc)}>Read Directly</button>
        <button disabled={!!reason || !!running.length}
          onClick={event => compose(doc, event.currentTarget)}>Compose Edition</button>
        {reason && <span>{reason}</span>}
        {failed && <span>Could not load the local edition.</span>}
      </div>
    </article>
  );
}

export type Discovery = {
  title: string;
  detail: string;
  origin?: string;
  timestamp: string;
  context?: string;
};

export function KeptCard({ item, open }: { item: Discovery; open: () => void }) {
  return (
    <button className="plate discovery" onClick={open}>
      <span className="plate-title">{item.title}</span>
      <span className="detail">{item.detail}</span>
      <span className="plate-meta">
        {[item.origin, item.timestamp, item.context].filter(Boolean).join(" · ")}
      </span>
    </button>
  );
}
