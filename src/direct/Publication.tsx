import { useEffect, useRef, useState } from "react";
import { Activity } from "./Activity";
import { Topology } from "./Blueprint";
import type { Edition, Evidence } from "./editions";
import { render, type Source } from "./library";
import { scopeLabel } from "./scope";
import { SourcePage } from "./SourcePage";

function SourceFigure({id, page}: {id: string; page: number}) {
  const [url, setUrl] = useState("");
  useEffect(() => {
    let closed = false;
    let image = "";
    void render(id, page).then(blob => {
      if (!closed) {
        image = URL.createObjectURL(blob);
        setUrl(image);
      }
    }, () => {});
    return () => {
      closed = true;
      if (image) URL.revokeObjectURL(image);
    };
  }, [id, page]);
  return url ? <img src={url} alt={"Original page " + page} /> : null;
}

export function Publication({source, edition, close}: {
  source: Source;
  edition: Edition;
  close: () => void;
}) {
  const {blueprint, summary} = edition;
  const {scope} = summary;
  const [anchor, setAnchor] = useState<Evidence>();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => { if (anchor) dialog.current?.showModal(); }, [anchor]);

  function cite(item: Evidence, i: number) {
    return <button key={i} onClick={() => setAnchor(item)} title={item.quote}>
      Page {item.page} · words {item.range[0] + 1}–{item.range[1]} ↗
    </button>;
  }
  return <main className="publication">
    <button className="glass" autoFocus onClick={() => close()}>← Desk</button>
    <Activity />
    <small>{source.title} · {scopeLabel(scope, source)} · Edition {summary.version}</small>
    <h1>{blueprint.title}</h1>
    {scope.intention && <p>{scope.intention}</p>}
    <Topology edition={edition} />
    {blueprint.beats.map((beat, i) => {
      const visual = blueprint.visuals.find(item => item.id === beat.visualId);
      const ids = new Set([...beat.nodeIds, ...(visual?.nodeIds ?? [])]);
      return <section key={beat.id} aria-label={"Beat " + (i + 1)}>
        <p>{beat.prose}</p>
        {visual && <figure>
          {visual.kind === "sourceFigure" && source.format === "pdf" && visual.evidence[0] &&
            <SourceFigure id={source.id} page={visual.evidence[0].page} />}
          <figcaption>{visual.caption}</figcaption>
          {visual.evidence.map(cite)}
        </figure>}
        {blueprint.nodes.filter(node => ids.has(node.id)).map(node =>
          <div key={node.id}>{node.label} {cite(node.evidence, 0)}</div>)}
        {blueprint.edges.filter(edge => ids.has(edge.from) && ids.has(edge.to)).map((edge, j) =>
          <div key={j}>{blueprint.nodes.find(n => n.id === edge.from)?.label} → {edge.label} →{" "}
            {blueprint.nodes.find(n => n.id === edge.to)?.label} · {blueprint.claims.find(c => c.id === edge.claimId)?.status}</div>)}
        {beat.claimIds.map(id => {
          const claim = blueprint.claims.find(item => item.id === id);
          return claim && <div className="claim" key={id}>
            <small>{claim.origin} · {claim.status}</small>
            <p>{claim.text}</p>
            {claim.evidence.map(cite)}
          </div>;
        })}
      </section>;
    })}
    <dialog ref={dialog} aria-label="Source evidence" onClose={() => setAnchor(undefined)}>
      <button onClick={() => dialog.current?.close()}>Back to edition</button>
      {anchor && <>
        <p>Page {anchor.page} · {anchor.quote}</p>
        <div className="evidence">
          <SourcePage source={source} page={anchor.page} notes={[]} target={anchor}
            offset={0} zoom={760} select={() => {}} remember={() => {}} />
        </div>
      </>}
    </dialog>
  </main>;
}
