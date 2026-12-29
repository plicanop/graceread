import { useEffect, useMemo, useRef, useState } from "react";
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
  const styles = getComputedStyle(document.documentElement);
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

function Drawing({edition, snapshot, inspect, hover, highlight}: DrawingProps) {
  // Membership is immutable for the lifetime of an edition and beat.
  const drawing = useMemo(() => diagram(edition, snapshot, highlight),
    [edition, snapshot.beat, highlight.selectedNodeId, highlight.selectedEdgeIndex]);
  const [failed, setFailed] = useState(false);
  if (!drawing || failed) return <small>Diagram unavailable. See the verified text and citations.</small>;
  const {width, height, spots, src} = drawing;
  return <div className="diagram" aria-label="Verified topology"
    style={{width: `min(100cqw, ${100 * width / height}cqh)`, aspectRatio: width / height}}>
    <img alt={edition.summary.title} src={src} onError={() => setFailed(true)} />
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

export function VisualStage(props: DrawingProps & {critique: () => void; source: Source; cite: Cite; inline: boolean; active: boolean}) {
  const {edition, source, snapshot, inspect, cite} = props;
  const {nodes, edges, visual, selectedNodeId, selectedEdgeIndex} = snapshot;
  const node = nodes.find(item => item.id === selectedNodeId);
  const edge = edges.find(item => item.index === selectedEdgeIndex);
  const original = visual?.kind === "sourceFigure" || visual?.kind === "table";
  const page = visual?.evidence[0]?.page;
  const caption = visual?.caption.trim();
  const repeated = caption && [snapshot.beat.prose, ...snapshot.claims.map(claim => claim.text)]
    .some(text => text.replace(/\s+/g, " ").includes(caption.replace(/\s+/g, " ")));
  // Reserve every inline figure, but decode only nearby images. In particular
  // a long reduced-motion edition must not request every PDF page on open.
  const area = useRef<HTMLDivElement>(null);
  const [near, setNear] = useState(false);
  useEffect(() => {
    if (!props.inline) return;
    const observer = new IntersectionObserver(([entry]) => setNear(entry.isIntersecting),
      {root: area.current!.closest(".narrative"), rootMargin: "100% 0px"});
    observer.observe(area.current!);
    return () => observer.disconnect();
  }, [props.inline]);
  const load = !props.inline || props.active || near;
  return <figure className="visual-stage" aria-label="Beat visual">
    <div className="figure-head">
      <small>{original ? visual.kind === "table" ? "Source table" : "Original figure" :
        "Conceptual reconstruction"}</small>
      <div className="row">
        <button onClick={() => inspect(reset)}>Reset view</button>
        <button className="glass" onClick={props.critique}>Critique</button>
      </div>
    </div>
    <div className="artwork" ref={area}>
      {load && (original ? source.format === "pdf" && page && inScope(edition.summary.scope, source, page)
        ? <OriginalPage key={page} id={source.id} page={page} />
        : <small>Original image unavailable. See the caption and citations.</small>
        : <Drawing {...props} />)}
    </div>
    <div className="inspection">
      {(node || edge) ? <div className="selected-item" aria-live="polite" data-status={edge?.claim.status}>
        {node && <><strong className="caption-text">{node.label}</strong>{cite(node.evidence, 0)}</>}
        {edge && <>
          <small>{edge.claim.origin} · {edge.claim.status}</small>
          <p><span className="caption-text">{edge.claim.text}</span> {edge.claim.evidence.slice(0, 4).map(cite)}</p>
        </>}
      </div> : visual && <figcaption>
        {original && page && <small>Full page {page} · </small>}
        {!repeated &&
          <span className="caption-text">{visual.caption}</span>}
        {visual.evidence.slice(0, 4).map(cite)}
      </figcaption>}
      {!!(nodes.length || edges.length) && <span className="select-field"><select aria-label="Inspect diagram"
        value={node ? "n" + nodes.indexOf(node) : edge ? "e" + edge.index : ""}
        onChange={e => {
          const value = e.target.value;
          const i = Number(value.slice(1));
          inspect(!value ? reset : value[0] === "n" ? {...reset, selectedNodeId:nodes[i].id} :
            {...reset, selectedEdgeIndex:i});
        }}>
        <option value="">Inspect diagram</option>
        {nodes.map((item, i) => <option key={item.id} value={"n" + i}>{item.label}</option>)}
        {edges.map(item => <option key={item.index} value={"e" + item.index}>{item.description}</option>)}
      </select></span>}
    </div>
  </figure>;
}
