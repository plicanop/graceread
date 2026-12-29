import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { staticDrawing } from "./Blueprint";
import type { Edition, Evidence } from "./editions";
import { render, type Source } from "./library";
import { reset, type Selection, type Snapshot } from "./readingState";
import { inScope } from "./scope";

export type Inspect = (selection: Selection) => void;
export type Cite = (item: Evidence, index: number) => React.ReactNode;

type Spot = {label: string; selection: Selection; x: number; y: number; width: number; height: number};

// Keep the stored SVG in image mode. Only numeric positions from matching
// renderer groups are used to place native controls over the static artwork.
function diagram(edition: Edition, snapshot: Snapshot) {
  const root = staticDrawing(edition.topologySvg);
  if (!root) return;
  const [left, top, width, height] = (root.getAttribute("viewBox") ?? "").split(/\s+/).map(Number);
  if (left !== 0 || top !== 0 || !(width > 0 && width <= 4096 && height > 0 && height <= 8192)) return;
  if (Array.from(root.querySelectorAll("text")).some(text => Number(text.getAttribute("font-size") ?? 12) < 10))
    return;
  const {nodes, edges, selectedNodeId, selectedEdgeIndex} = snapshot;
  const selected = edges.find(edge => edge.index === selectedEdgeIndex);
  const spots: Spot[] = [];
  const groups = root.querySelectorAll('g[data-kind="node"]');
  const links = root.querySelectorAll('g[data-kind="edge"]');
  if (groups.length !== edition.blueprint.nodes.length || links.length !== edition.blueprint.edges.length) return;
  for (const [i, group] of Array.from(groups).entries()) {
    const {id, label} = edition.blueprint.nodes[i];
    const rect = group.querySelector("rect");
    if (!rect || group.getAttribute("data-node-id") !== id ||
        group.getAttribute("data-label") !== label || !group.querySelector("text")) return;
    const eligible = nodes.some(n => n.id === id);
    if (!eligible || (selectedNodeId && selectedNodeId !== id) ||
        (selected && selected.from !== id && selected.to !== id)) group.setAttribute("opacity", ".67");
    if (eligible) spots.push({label, selection: {...reset, selectedNodeId: id},
      x: Number(rect.getAttribute("x")), y: Number(rect.getAttribute("y")),
      width: Number(rect.getAttribute("width")), height: Number(rect.getAttribute("height"))});
  }
  const paper = getComputedStyle(document.documentElement).getPropertyValue("--gr-paper-raised").trim();
  for (const [i, group] of Array.from(links).entries()) {
    const edge = edition.blueprint.edges[i];
    const text = group.querySelector("text");
    if (!text || !group.querySelector("path") || group.getAttribute("data-edge-from") !== edge.from ||
        group.getAttribute("data-edge-to") !== edge.to || group.getAttribute("data-claim-id") !== edge.claimId ||
        text.textContent !== edge.label) return;
    // Keep a crossing arrow from striking through its label in image mode.
    text.setAttribute("paint-order", "stroke fill");
    text.setAttribute("stroke", paper);
    text.setAttribute("stroke-width", "3");
    const eligible = edges.find(item => item.index === i);
    if (!eligible || (selected && selected.index !== i) ||
        (selectedNodeId && selectedNodeId !== edge.from && selectedNodeId !== edge.to))
      group.setAttribute("opacity", ".72");
    if (eligible) spots.push({label: eligible.description, selection: {...reset, selectedEdgeIndex: i},
      x: Number(text.getAttribute("x")) - 34, y: Number(text.getAttribute("y")) - 14,
      width: 68, height: 28});
  }
  if (spots.some(s => !(s.width > 0 && s.height > 0 && s.x >= 0 && s.y >= 0 &&
      s.x + s.width <= width && s.y + s.height <= height))) return;
  const src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(new XMLSerializer().serializeToString(root));
  return {width, height, spots, src};
}

function Drawing({edition, snapshot, inspect}: {
  edition: Edition; snapshot: Snapshot; inspect: Inspect;
}) {
  const drawing = useMemo(() => diagram(edition, snapshot), [edition, snapshot]);
  const [failed, setFailed] = useState(false);
  const area = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const view = area.current;
    if (!view) return;
    const selected = view.querySelector<HTMLElement>('[aria-pressed=true]');
    const targets = Array.from(view.querySelectorAll("button"));
    // Centre the participating nodes, or the first one if the graph spans
    // multiple viewports. Offsets are relative to the unscaled image.
    if (!targets.length) return;
    const left = Math.min(...targets.map(item => item.offsetLeft));
    const top = Math.min(...targets.map(item => item.offsetTop));
    const width = Math.max(...targets.map(item => item.offsetLeft + item.offsetWidth)) - left;
    const height = Math.max(...targets.map(item => item.offsetTop + item.offsetHeight)) - top;
    if (selected && (width > view.clientWidth || height > view.clientHeight)) {
      view.scrollLeft = selected.offsetLeft + (selected.offsetWidth - view.clientWidth) / 2;
      view.scrollTop = selected.offsetTop + (selected.offsetHeight - view.clientHeight) / 2;
      return;
    }
    view.scrollLeft = left + (Math.min(width, view.clientWidth) - view.clientWidth) / 2;
    view.scrollTop = top + (Math.min(height, view.clientHeight) - view.clientHeight) / 2;
  }, [drawing]);
  if (!drawing || failed) return <small>Diagram unavailable. See the verified text and citations.</small>;
  const {width, height, spots, src} = drawing;
  return <div className="diagram" ref={area} tabIndex={0} aria-label="Verified topology">
    <div style={{width, height}}>
      <img alt={edition.summary.title} src={src} onError={() => setFailed(true)} />
      {spots.map(({label, selection, x, y, width, height}, i) =>
        <button key={i} title={label} aria-label={label}
          aria-pressed={selection.selectedNodeId === snapshot.selectedNodeId &&
            selection.selectedEdgeIndex === snapshot.selectedEdgeIndex}
          style={{left:x, top:y, width, height}} onClick={() => inspect(selection)} />)}
    </div>
  </div>;
}

function OriginalPage({id, page}: {id: string; page: number}) {
  const [url, setUrl] = useState("");
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let closed = false;
    let image = "";
    void render(id, page).then(blob => {
      if (!closed) {
        image = URL.createObjectURL(blob);
        setUrl(image);
      }
    }, () => { if (!closed) setFailed(true); });
    return () => {
      closed = true;
      if (image) URL.revokeObjectURL(image);
    };
  }, [id, page]);
  if (failed) return <small>Page image unavailable. See the caption and citations.</small>;
  return url ? <img src={url} alt={"Original page " + page} onError={() => setFailed(true)}
    onLoad={e => { if (e.currentTarget.naturalWidth < 240) setFailed(true); }} /> : <small>Opening page…</small>;
}

export function VisualStage({edition, source, snapshot, cite, inspect}: {
  edition: Edition; source: Source; snapshot: Snapshot; cite: Cite; inspect: Inspect;
}) {
  const {nodes, edges, visual, selectedNodeId, selectedEdgeIndex} = snapshot;
  const node = nodes.find(item => item.id === selectedNodeId);
  const edge = edges.find(item => item.index === selectedEdgeIndex);
  const original = visual?.kind === "sourceFigure" || visual?.kind === "table";
  const page = visual?.evidence[0]?.page;
  const body = useRef<HTMLDivElement>(null);
  const [resetCount, setResetCount] = useState(0);
  useLayoutEffect(() => { body.current?.scrollTo(0, 0); }, [snapshot]);

  return <figure className="visual-stage" aria-label="Beat visual">
    <div className="figure-head">
      <small>{original ? visual.kind === "table" ? "Source table" : "Original figure" :
        "Conceptual reconstruction"}</small>
      <button onClick={() => {
        setResetCount(count => count + 1);
        inspect(reset);
        body.current?.scrollTo(0, 0);
      }}>Reset view</button>
    </div>
    <div className="artwork">
      {original ? source.format === "pdf" && page && inScope(edition.summary.scope, source, page)
        ? <OriginalPage key={page} id={source.id} page={page} />
        : <small>Original image unavailable. See the caption and citations.</small>
        : <Drawing key={resetCount} edition={edition} snapshot={snapshot} inspect={inspect} />}
    </div>
    <div className="inspection" ref={body} tabIndex={0}>
      {(node || edge) && <div className="selected-item" aria-live="polite">
        {node && <><strong>{node.label}</strong>{cite(node.evidence, 0)}</>}
        {edge && <>
          <strong>{edge.description}</strong>
          <small>{edge.claim.origin} · {edge.claim.status}</small>
          <p>{edge.claim.text}</p>{edge.claim.evidence.map(cite)}
        </>}
      </div>}
      {visual && <figcaption>
        {original && page && <small>Full page {page}</small>}
        {visual.caption}
        <div>{visual.evidence.map(cite)}</div>
      </figcaption>}
      <div className="concepts">
        {nodes.map(item => <button key={item.id} aria-pressed={node === item}
          data-node={item.id} data-ghost={!!(node && item !== node || edge && edge.from !== item.id && edge.to !== item.id)}
          onClick={() => inspect({...reset, selectedNodeId: item.id})}>{item.label}</button>)}
      </div>
      {edges.map(item => <button key={item.index} className="link-row" data-edge={item.index}
        data-status={item.claim.status} aria-pressed={edge === item}
        data-ghost={!!(edge && item !== edge || node && item.from !== node.id && item.to !== node.id)}
        onClick={() => inspect({...reset, selectedEdgeIndex: item.index})}>
        {item.description}<small>{item.claim.status}</small>
      </button>)}
    </div>
  </figure>;
}
