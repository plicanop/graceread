import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { staticDrawing } from "./Blueprint";
import type { Edition, Evidence } from "./editions";
import { render, type Source } from "./library";
import { reset, type Selection, type Snapshot } from "./readingState";
import { inScope } from "./scope";

export type Inspect = (selection: Selection) => void;
export type Cite = (item: Evidence, index: number) => React.ReactNode;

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

type Spot = {
  label: string; selection: Selection; ghost: boolean; path?: string;
  x: number; y: number; width: number; height: number;
};
type Hover = (selection?: Selection) => void;

// The publication stays in image mode. Only bounded geometry for native
// controls and path coordinates for pointer hit testing leave the detached SVG.
function diagram(edition: Edition, snapshot: Snapshot, highlight: Selection) {
  if (!edition.topologySvg || !(snapshot.nodes.length || snapshot.edges.length)) return;
  const root = staticDrawing(edition.topologySvg);
  if (!root) return;
  const [left, top, width, height] = (root.getAttribute("viewBox") ?? "").split(/\s+/).map(Number);
  if (left !== 0 || top !== 0 || !(width > 0 && width <= 4096 && height > 0 && height <= 8192)) return;
  if (Array.from(root.querySelectorAll("text")).some(text => Number(text.getAttribute("font-size") ?? 12) < 10))
    return;
  const {nodes, edges} = snapshot;
  const {selectedNodeId: id, selectedEdgeIndex: index} = highlight;
  const selected = edges.find(edge => edge.index === index);
  const spots: Spot[] = [];
  const groups = root.querySelectorAll('.gr-node[data-node-id], g[data-kind="node"]');
  const links = root.querySelectorAll('.gr-edge[data-edge-index], g[data-kind="edge"]');
  if (groups.length !== edition.blueprint.nodes.length || links.length !== edition.blueprint.edges.length) return;
  const styles = getComputedStyle(document.querySelector(".publication") ?? document.documentElement);
  const accent = styles.getPropertyValue("--ink-accent").trim();
  const ink = styles.getPropertyValue("--ink-primary").trim();
  const paper = styles.getPropertyValue("--paper-sheet").trim();
  const seen = new Set<string>();
  function paint(group: Element, ghost: boolean) {
    if (ghost) {
      group.setAttribute("opacity", "0.45");
      group.querySelectorAll(".gr-node-index").forEach(tag => tag.setAttribute("fill", ink));
    } else if (id !== null || selected) {
      group.querySelectorAll("rect:not(.gr-edge-label-bg),path,line,circle,ellipse,polyline,polygon").forEach(shape => {
        shape.setAttribute("stroke", accent);
      });
      group.querySelectorAll("text,tspan").forEach(text => text.setAttribute("fill", accent));
    }
  }
  for (const group of groups) {
    const node = edition.blueprint.nodes.find(n => n.id === group.getAttribute("data-node-id"));
    const shape = group.querySelector("rect,circle,ellipse");
    if (!node || !shape || seen.has(node.id) || !group.querySelector("text") ||
        group.getAttribute("data-label") !== node.label) return;
    seen.add(node.id);
    const eligible = nodes.includes(node);
    const ghost = !eligible || (id !== null && id !== node.id) ||
      (!!selected && selected.from !== node.id && selected.to !== node.id);
    paint(group, ghost);
    if (!eligible) continue;
    const n = (key: string) => Number(shape.getAttribute(key));
    const rx = n("rx") || n("r"), ry = n("ry") || n("r");
    const box = shape.tagName === "rect"
      ? {x:n("x"), y:n("y"), width:n("width"), height:n("height")}
      : {x:n("cx") - rx, y:n("cy") - ry, width:2*rx, height:2*ry};
    spots.push({...box, label: node.label, selection: {...reset, selectedNodeId: node.id}, ghost});
  }
  const seenEdges = new Set<number>();
  for (const [order, group] of Array.from(links).entries()) {
    const i = Number(group.getAttribute("data-edge-index") ?? order);
    const edge = edition.blueprint.edges[i];
    const text = group.querySelector("text.gr-edge-label, .gr-edge-label text, text");
    const path = group.querySelector("path")?.getAttribute("d");
    if (!edge || seenEdges.has(i) || !text || !path || !/^[MmZzLlHhVvCcSsQqTtAaEe0-9.,+\s-]+$/.test(path) ||
        group.getAttribute("data-edge-from") !== edge.from || group.getAttribute("data-edge-to") !== edge.to ||
        group.getAttribute("data-claim-id") !== edge.claimId ||
        text.textContent !== edge.label ||
        (group.hasAttribute("data-edge-label") && group.getAttribute("data-edge-label") !== edge.label)) return;
    seenEdges.add(i);
    const eligible = edges.find(item => item.index === i);
    const ghost = !eligible || (index !== null && index !== i) ||
      (id !== null && id !== edge.from && id !== edge.to);
    paint(group, ghost);
    text.setAttribute("paint-order", "stroke fill");
    text.setAttribute("stroke", paper);
    text.setAttribute("stroke-width", "3");
    if (eligible) spots.push({label: eligible.description, selection: {...reset, selectedEdgeIndex: i}, ghost, path,
      x: Math.max(0, Math.min(width - 68, Number(text.getAttribute("x")) - 34)),
      y: Math.max(0, Math.min(height - 28, Number(text.getAttribute("y")) - 14)), width: 68, height: 28});
  }
  if (spots.some(s => !(s.width > 0 && s.height > 0 && s.x >= 0 && s.y >= 0 &&
      s.x + s.width <= width && s.y + s.height <= height))) return;
  root.removeAttribute("width");
  root.removeAttribute("height");
  root.classList.add("gr-svg-stage");
  const src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(new XMLSerializer().serializeToString(root));
  return {width, height, spots, src};
}

type DrawingProps = {
  edition: Edition; snapshot: Snapshot; inspect: Inspect; hover: Hover; highlight: Selection;
};

type Diagram = NonNullable<ReturnType<typeof diagram>>;

function Drawing({edition, drawing, snapshot, inspect, hover, onError}: DrawingProps & {
  drawing: Diagram; onError: () => void;
}) {
  const {width, height, spots, src} = drawing;
  const area = useRef<HTMLDivElement>(null);
  // Tall topologies stay readable at native scale. Bring the first relevant
  // concept into the figure viewport without scrolling the publication.
  useLayoutEffect(() => {
    const view = area.current?.parentElement;
    const spot = spots[0];
    if (!view || !spot) return;
    view.scrollTop = (spot.y + spot.height / 2) * view.scrollWidth / width - view.clientHeight / 2;
    view.scrollLeft = (spot.x + spot.width / 2) * view.scrollWidth / width - view.clientWidth / 2;
  }, [snapshot.beat, width]);
  return <div ref={area} className="diagram" aria-label="Verified topology"
    style={{minWidth: width, aspectRatio: width / height}}>
    <img alt={edition.summary.title} src={src} onError={onError} />
    <svg aria-hidden="true" viewBox={`0 0 ${width} ${height}`}>
      {spots.map(({selection, path}, i) => path && <path key={i} d={path} fill="none" stroke="transparent"
        strokeWidth="14" vectorEffect="non-scaling-stroke" onPointerEnter={() => hover(selection)}
        onPointerLeave={() => hover()} onClick={() => inspect(selection)} />)}
    </svg>
    {spots.map(({label, selection, ghost, ...spot}, i) =>
      <button key={i} title={label} aria-label={label} data-ghost={ghost}
        data-node={selection.selectedNodeId} data-edge={selection.selectedEdgeIndex}
        aria-pressed={selection.selectedNodeId === snapshot.selectedNodeId &&
          selection.selectedEdgeIndex === snapshot.selectedEdgeIndex}
        onPointerEnter={() => hover(selection)} onPointerLeave={() => hover()}
        style={{left:spot.x * 100 / width + "%", top:spot.y * 100 / height + "%",
          width:spot.width * 100 / width + "%", height:spot.height * 100 / height + "%"}}
        onClick={() => inspect(selection)} />)}
  </div>;
}

export function VisualStage(props: DrawingProps & {
  critique: () => void; source: Source; cite: Cite;
  showSource: boolean; changeView: (source: boolean) => void;
}) {
  const {edition, source, snapshot, highlight, inspect, cite} = props;
  const {nodes, edges, visual, selectedNodeId, selectedEdgeIndex} = snapshot;
  const node = nodes.find(item => item.id === selectedNodeId);
  const edge = edges.find(item => item.index === selectedEdgeIndex);
  const drawing = useMemo(() => diagram(edition, snapshot, highlight),
    [edition, snapshot.beat, highlight.selectedNodeId, highlight.selectedEdgeIndex]);
  const [failed, setFailed] = useState(false);
  const hasDiagram = !!drawing && !failed;
  const evidence = visual?.evidence[0] ?? snapshot.claims[0]?.evidence[0] ??
    nodes[0]?.evidence ?? edges[0]?.claim.evidence[0];
  const page = evidence?.page;
  const sourceKind = visual?.kind === "sourceFigure" ? "Original figure" :
    visual?.kind === "table" ? "Source table" : "";
  const showSource = !!evidence && (props.showSource || !hasDiagram);
  const caption = visual?.caption.trim();
  const repeated = caption && [snapshot.beat.prose, ...snapshot.claims.map(claim => claim.text)]
    .some(text => text.replace(/\s+/g, " ").includes(caption.replace(/\s+/g, " ")));
  const references = visual?.evidence.length ? visual.evidence : evidence ? [evidence] : [];

  return <figure className="visual-stage" aria-label="Beat visual">
    <div className="figure-head">
      <nav aria-label="Figure view">
        {hasDiagram && <button aria-pressed={!showSource} onClick={() => props.changeView(false)}>Diagram</button>}
        {evidence && <button aria-pressed={showSource} onClick={() => props.changeView(true)}>Source</button>}
        <button onClick={props.critique}>Critique</button>
      </nav>
      {!showSource && (node || edge) && <button onClick={() => inspect(reset)}>Reset view</button>}
    </div>
    <div className="artwork" key={showSource ? "source" : "diagram"} tabIndex={0}
      role="region" aria-label={showSource ? "Original source" : "Beat diagram"}>
      {showSource && evidence ? inScope(edition.summary.scope, source, evidence.page)
        ? source.format === "pdf" ? <OriginalPage key={page} id={source.id} page={evidence.page} />
          : <blockquote>{evidence.quote}</blockquote>
        : <small>This page is outside the edition’s scope.</small>
        : drawing && !failed ? <Drawing {...props} drawing={drawing} onError={() => setFailed(true)} />
          : <p>{caption || "This beat has no diagram or linked source page."}</p>}
    </div>
    <figcaption className="inspection">
      {!showSource && (node || edge) ? <div className="selected-item" aria-live="polite" data-status={edge?.claim.status}>
        {node && <><strong>{node.label}</strong> {cite(node.evidence, 0)}</>}
        {edge && <>
          <small>{edge.claim.origin} · {edge.claim.status}</small>
          <p>{edge.claim.text} {edge.claim.evidence.slice(0, 4).map(cite)}</p>
        </>}
      </div> : <>
        <small>{showSource ? <>Page {page}{sourceKind && " · " + sourceKind}</>
          : hasDiagram ? "Conceptual reconstruction" : "Reading notes"}</small>
        <p>{(hasDiagram || showSource) && !repeated && caption} {references.slice(0, 4).map(cite)}</p>
      </>}
    </figcaption>
  </figure>;
}
