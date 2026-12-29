import { useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { active, useActivity } from "./Activity";
import { LiveBlueprint, Topology } from "./Blueprint";
import { getEdition, getEditionState, listEditions, type Edition, type EditionSummary } from "./editions";
import { composition, unavailable } from "./scope";
import type { Opening } from "./readingState";
import type { Source } from "./library";

const formats = { pdf: "PDF", markdown: "Markdown", epub: "EPUB", html: "Web snapshot" };
const units = { pdf: "Page", markdown: "Section", epub: "Chapter", html: "Essay" };
const sources = { pdf: "Original PDF", markdown: "Local text", epub: "Digital publication", html: "Saved article" };

export function Plate({ doc, open, compose, peek }: {
  peek?: () => void;
  doc: Source;
  open: (source: Source, edition?: Opening) => void;
  compose: (source: Source, button: HTMLButtonElement) => void;
}) {
  const {jobs} = useActivity();
  const related = jobs.filter(({scope}) => composition(scope) && scope.documentId === doc.id);
  const running = related.filter(job => active(job) || job.state === "fetching");
  const completed = related.filter(job => job.state === "completed").map(job => job.id).sort().join(",");
  const [edition, setEdition] = useState<Edition>();
  const [earlier, setEarlier] = useState<EditionSummary[]>([]);
  const [progress, setProgress] = useState<{index: number; offset: number}>();
  const [error, setError] = useState("");
  const [attempt, setAttempt] = useState(0);
  const [loading, setLoading] = useState(true);
  const [opening, setOpening] = useState(false);
  const mounted = useRef(false);
  const pending = useRef<Promise<Edition | undefined> | null>(null);
  const reason = unavailable(doc);

  async function read(id: string) {
    const saved = await getEdition(id);
    if (!saved || saved.summary.id !== id || saved.summary.scope.documentId !== doc.id ||
        saved.blueprint.schemaVersion !== 1 || !saved.blueprint.beats.length) throw Error();
    return saved;
  }

  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);
  useEffect(() => {
    let closed = false;
    async function load() {
      setLoading(true);
      setError("");
      const [primary, ...others] = await listEditions(doc.id);
      if (closed) return;
      setEarlier(others);
      const saved = primary && await read(primary.id);
      if (closed) return;
      setEdition(saved);
      setProgress(undefined);
      setLoading(false);
      if (saved) void getEditionState(saved.summary.id).then(state => {
        const index = saved.blueprint.beats.findIndex(beat => beat.id === state.beatId);
        if (!closed && index >= 0) setProgress({index, offset: state.offset});
      }, () => {
        if (!closed) setError("Could not load the reading position.");
      });
      return saved;
    }
    pending.current = load();
    void pending.current.catch(() => {
      if (!closed) {
        setLoading(false);
        setError("Could not load the local edition.");
      }
    });
    return () => { closed = true; };
  }, [doc.id, completed, attempt]);

  async function enter(version?: EditionSummary) {
    if (opening) return;
    setOpening(true);
    try {
      const saved = version ? await read(version.id) : await pending.current;
      if (!mounted.current) return;
      if (!saved) return open(doc);
      const state = await getEditionState(saved.summary.id);
      if (!saved.blueprint.beats.some(beat => beat.id === state.beatId)) throw Error();
      if (!mounted.current) return;
      const show = () => { if (mounted.current) open(doc, {edition: saved, state}); };
      const image = plate.current?.querySelector("img");
      if (version || !image || !document.startViewTransition || image.closest(".reduce") ||
          matchMedia("(prefers-reduced-motion: reduce)").matches) {
        show();
      } else {
        image.style.viewTransitionName = "topology";
        document.startViewTransition(() => flushSync(show));
      }
    } catch {
      setOpening(false);
      setError("Could not open this edition. Your saved place is unchanged.");
    }
  }
  const plate = useRef<HTMLButtonElement>(null);
  const fraction = edition ? (progress ? (progress.index + progress.offset) / edition.blueprint.beats.length : 0)
    : (doc.page - 1 + doc.offset) / doc.pageCount;
  const specimen = !loading && !edition && !running.length;
  const titleSize = doc.title.length > 100 ? "compact" : doc.title.length > 44 || /\S{16}/.test(doc.title) ? "small" : "normal";
  return (
    <article className="work" data-format={doc.format}>
      <button className="plate gr-plate" ref={plate} data-id={doc.id} aria-busy={loading || opening}
        aria-disabled={opening} onClick={peek ?? (() => void enter())} tabIndex={peek ? -1 : 0} title={doc.title}>
        {specimen && <span className="specimen eyebrow">
          <span>{formats[doc.format]}</span>
          <span>{doc.pageCount} {units[doc.format]}{doc.pageCount === 1 ? "" : "s"}</span>
        </span>}
        <span className="plate-title" data-size={titleSize}>{doc.title}</span>
        {specimen && <span className="specimen imprint">
          {doc.eligibility?.chapters[0]?.title || sources[doc.format]}
        </span>}
        {!running.length && edition && <Topology key={edition.summary.id} edition={edition} />}
        {fraction > 0 && <span className="progress" style={{ width: fraction * 100 + "%" }} />}
      </button>
      {running.map(job => <LiveBlueprint key={job.id} id={job.id} />)}
      {!peek && <div className="plate-meta">
        <span>{formats[doc.format]} · {edition
          ? "Edition " + edition.summary.version + (progress ? " · Beat " + (progress.index + 1) +
            "/" + edition.blueprint.beats.length : "")
          : units[doc.format] + " " + doc.page + " / " + doc.pageCount}</span>
        {earlier.length > 0 && <details className="versions">
          <summary>Earlier editions</summary>
          <div>{earlier.map(item => <button key={item.id} disabled={opening} onClick={() => void enter(item)}>
            Edition {item.version} · {item.scope.intention || item.title}
          </button>)}</div>
        </details>}
        {edition && <button disabled={opening} onClick={() => void enter()}>Resume</button>}
        <button disabled={opening} onClick={() => open(doc)}>Read Directly</button>
        <button disabled={opening || !!reason || !!running.length}
          onClick={event => compose(doc, event.currentTarget)}>{edition ? "Compose again" : "Compose Edition"}</button>
        {reason && <span>{reason}</span>}
        {error && <span role="alert">{error} <button onClick={() => setAttempt(n => n + 1)}>Retry</button></span>}
      </div>}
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
