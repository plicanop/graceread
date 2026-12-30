import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { staticDrawing } from "./Blueprint";
import type { Edition, Evidence, Status } from "./editions";
import { render, type Source } from "./library";
import { SourcePage } from "./SourcePage";
import { reset, type PreparedBeat, type Selection } from "./readingState";
import { inScope } from "./scope";
import { isWebDemoMode } from "./webDemo";

export type Inspect = (selection: Selection) => void;
export type Cite = (item: Evidence, status?: Status) => React.ReactNode;
export type DrawerMode = "source" | "diagram" | "critique";
export type Reference = {item: Evidence; status?: Status};

export function firstReference(beat: PreparedBeat, preferred?: Evidence): Reference | undefined {
  const claims = [...beat.claims, ...beat.edges.map(edge => edge.claim)];
  const item = preferred ?? claims[0]?.evidence[0] ?? beat.visual?.evidence[0] ?? beat.nodes[0]?.evidence;
  if (!item) return;
  const claim = claims.find(c => c.evidence.some(e => e.page === item.page &&
    e.range[0] === item.range[0] && e.range[1] === item.range[1]));
  return {item, status:claim?.status};
}

function OriginalPage({id, page}: {id: string; page: number}) {
  const host = useRef<HTMLSpanElement>(null);
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    const observer = new IntersectionObserver(entries => {
      setVisible(entries.some(entry => entry.isIntersecting));
    }, {rootMargin: "400px"});
    observer.observe(host.current!);
    return () => observer.disconnect();
  }, []);
  const [url, setUrl] = useState("");
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!visible || failed) return;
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
      setUrl("");
    };
  }, [id, page, visible, failed]);
  return <span className="page-preview" ref={host}>{failed ?
    <small>Page image unavailable. See the caption and citations.</small> : url ? <img src={url} alt={(isWebDemoMode() ? "Sample page " : "Original page ") + page} onError={() => setFailed(true)}
    onLoad={e => { if (e.currentTarget.naturalWidth < 240) setFailed(true); }} /> : <small>Opening page…</small>}</span>;
}

type Spot = {
  label: string; selection: Selection; ghost: boolean; path?: string;
  x: number; y: number; width: number; height: number;
};
type Hover = (selection?: Selection) => void;

// The publication stays in image mode. Only bounded geometry for native
// controls and path coordinates for pointer hit testing leave the detached SVG.
function diagram(edition: Edition, snapshot: PreparedBeat, highlight: Selection) {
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
  const styles = getComputedStyle(document.documentElement);
  const accent = styles.getPropertyValue("--gr-vermilion").trim();
  const ink = styles.getPropertyValue("--gr-carbon").trim();
  const paper = styles.getPropertyValue("--gr-archival-paper").trim();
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
    if (!eligible) {
      group.remove();
      continue;
    }
    const ghost = (id !== null && id !== node.id) ||
      (!!selected && selected.from !== node.id && selected.to !== node.id);
    paint(group, ghost);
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
    if (!eligible) {
      group.remove();
      continue;
    }
    const ghost = (index !== null && index !== i) ||
      (id !== null && id !== edge.from && id !== edge.to);
    paint(group, ghost);
    text.setAttribute("paint-order", "stroke fill");
    text.setAttribute("stroke", paper);
    text.setAttribute("stroke-width", "3");
    spots.push({label: eligible.description, selection: {...reset, selectedEdgeIndex: i}, ghost, path,
      x: Math.max(0, Math.min(width - 68, Number(text.getAttribute("x")) - 34)),
      y: Math.max(0, Math.min(height - 28, Number(text.getAttribute("y")) - 14)), width: 68, height: 28});
  }
  if (spots.some(s => !(s.width > 0 && s.height > 0 && s.x >= 0 && s.y >= 0 &&
      s.x + s.width <= width && s.y + s.height <= height))) return;
  // Crop the edition-wide canvas to this beat. Include the control points of
  // routed curves so backward arrows and cycles keep their original geometry.
  if (!spots.length) return;
  const xs = spots.flatMap(s => [s.x, s.x + s.width]);
  const ys = spots.flatMap(s => [s.y, s.y + s.height]);
  for (const {path} of spots) {
    if (!path) continue;
    if (!/^M[0-9., +\-]+C[0-9., +\-]+$/.test(path)) {
      xs.push(0, width);
      ys.push(0, height);
      break;
    }
    const points = path.match(/-?\d+(?:\.\d+)?/g)?.map(Number);
    if (points?.length !== 8) return;
    points.forEach((point,i) => (i % 2 ? ys : xs).push(point));
  }
  const x = Math.max(0, Math.min(...xs) - 24);
  const y = Math.max(0, Math.min(...ys) - 24);
  const w = Math.min(width, Math.max(...xs) + 24) - x;
  const h = Math.min(height, Math.max(...ys) + 24) - y;
  const viewBox = [x, y, w, h].join(" ");
  root.setAttribute("viewBox", viewBox);
  root.setAttribute("width", String(w));
  root.setAttribute("height", String(h));
  root.classList.add("gr-svg-stage");
  const src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(new XMLSerializer().serializeToString(root));
  return {width:w, height:h, viewBox, spots:spots.map(s => ({...s, x:s.x-x, y:s.y-y})), src};
}

type FigureProps = {
  edition: Edition; snapshot: PreparedBeat; highlight: Selection;
};

function useDrawing({edition, snapshot, highlight}: FigureProps) {
  const [failed, setFailed] = useState(false);
  const drawing = useMemo(() => diagram(edition, snapshot, highlight),
    [edition, snapshot, highlight.selectedNodeId, highlight.selectedEdgeIndex]);
  return {drawing: failed ? undefined : drawing, onError: () => setFailed(true)};
}

const normalize = (text: string) => text.trim().replace(/\s+/g, " ");

export const FigurePlate = memo(function FigurePlate(props: FigureProps & {
  source: Source;
  open: (mode: DrawerMode, button: HTMLButtonElement, reference?: Reference) => void;
}) {
  const {snapshot, edition, source, open, highlight} = props;
  const {nodes, edges, visual, beat} = snapshot;
  const {drawing, onError} = useDrawing(props);
  const reference = firstReference(snapshot, visual?.evidence[0]);
  const evidence = reference?.item;
  const original = visual?.kind === "sourceFigure" || visual?.kind === "table";
  const selected = highlight.selectedNodeId !== null || highlight.selectedEdgeIndex !== null;
  const showDrawing = !original || selected || !evidence;
  const caption = visual?.caption.trim().replace(/(?:\s*·)+\s*$/, "");
  const description = edges.map(edge => edge.description).join(". ") || nodes.map(n => n.label).join(", ");
  if (!nodes.length && !visual) return null;

  return <figure className="figure-plate">
    <div className="plate-viewport">
      {showDrawing && drawing ? <img src={drawing.src} alt={description} onError={onError} /> :
        evidence && inScope(edition.summary.scope, source, evidence.page) ?
          source.format === "pdf" ? <OriginalPage id={source.id} page={evidence.page} /> :
            <blockquote>{evidence.quote}</blockquote> :
          <span>{description || "No linked visual available."}</span>}
    </div>
    <figcaption>
      <p>{caption && normalize(caption) !== normalize(beat.prose) ? caption :
        showDrawing && drawing ? "Conceptual reconstruction" :
          evidence ? "Source page " + evidence.page : "Mapped concepts"}</p>
      <div className="figure-actions">
        {!!nodes.length && <button onClick={e => open("diagram", e.currentTarget)}>Inspect diagram ↗</button>}
        {evidence && <button onClick={e => open("source", e.currentTarget, reference)}>
          View source p. {evidence.page}
        </button>}
        <button onClick={e => open("critique", e.currentTarget)}>Critique</button>
      </div>
    </figcaption>
  </figure>;
});

export function VisualStage(props: FigureProps & {
  inspect: Inspect; hover: Hover; selection: Selection; cite: Cite;
  guidance: boolean; dismissGuidance: () => void;
}) {
  const {snapshot, selection, inspect, hover, cite, guidance, dismissGuidance} = props;
  const demo = isWebDemoMode();
  const {nodes, edges, beat} = snapshot;
  const node = nodes.find(n => n.id === selection.selectedNodeId);
  const edge = edges.find(e => e.index === selection.selectedEdgeIndex);
  const {drawing, onError} = useDrawing(props);
  const area = useRef<HTMLDivElement>(null);

  function resetView() {
    inspect(reset);
    hover();
    if (area.current) area.current.scrollTo(0, 0);
  }

  const relationship = (link: PreparedBeat["edges"][number]) => {
    if (normalize(link.description) !== normalize(beat.prose)) return link.description;
    return [nodes.find(n => n.id === link.from)?.label, link.label,
      nodes.find(n => n.id === link.to)?.label].join(" → ");
  };
  const related = node ? edges.filter(e => e.from === node.id || e.to === node.id) : edges;
  return <section className="explorer" aria-label="Diagram explorer" onClick={dismissGuidance}>
    <div className="row">
      <small>{nodes.length} {nodes.length === 1 ? "concept" : "concepts"} · {edges.length} {edges.length === 1 ? "link" : "links"}</small>
      <button onClick={resetView}>Reset view</button>
    </div>
    {drawing ? <div className="artwork" ref={area} tabIndex={0} aria-label={demo ? "Sample concept diagram" : "Verified topology"}>
      <div className="diagram" style={{width: drawing.width, minWidth: drawing.width * .82,
        aspectRatio: drawing.width / drawing.height}}>
        <img src={drawing.src} alt={nodes.map(n => n.label).join(", ")} onError={onError} />
        <svg aria-hidden="true" viewBox={drawing.viewBox}>
          {drawing.spots.map(({selection, path}, i) => path && <path key={i} d={path} fill="none"
            stroke="transparent" strokeWidth="14" vectorEffect="non-scaling-stroke"
            onPointerEnter={() => hover(selection)} onPointerLeave={() => hover()} onClick={() => inspect(selection)} />)}
        </svg>
        {drawing.spots.map(({label, selection: target, ghost, x, y, width, height}, i) =>
          <button key={i} title={label} aria-label={label} data-ghost={ghost}
            aria-pressed={target.selectedNodeId === selection.selectedNodeId &&
              target.selectedEdgeIndex === selection.selectedEdgeIndex}
            onPointerEnter={() => hover(target)} onPointerLeave={() => hover()}
            style={{left:x * 100 / drawing.width + "%", top:y * 100 / drawing.height + "%",
              width:width * 100 / drawing.width + "%", height:height * 100 / drawing.height + "%"}}
            onClick={() => inspect(target)} />)}
      </div>
    </div> : <p>{nodes.length ? (demo ? "Drawing unavailable. Explore the concepts below." : "Drawing unavailable. Explore the verified concepts below.") :
      "This beat has no mapped diagram. Open the source to check its evidence."}</p>}
    {guidance && !!nodes.length && <small>Select a concept or arrow to inspect its evidence. You can also use Tab and Enter.</small>}
    <div className="inspection" aria-live="polite">
      {node && <p><strong>{node.label}</strong> {cite(node.evidence)}</p>}
      {edge ? <>
        <small>{edge.claim.origin} · {edge.claim.status}</small>
        <p><strong>{relationship(edge)}</strong></p>
        {normalize(edge.claim.text) !== normalize(beat.prose) &&
          normalize(edge.claim.text) !== normalize(edge.description) && <p>{edge.claim.text}</p>}
        {edge.claim.evidence.map(item => cite(item, edge.claim.status))}
      </> : <>
        {(!drawing || !edges.length) && !node && nodes.map(n =>
          <button key={n.id} onClick={() => inspect({...reset, selectedNodeId: n.id})}>{n.label}</button>)}
        {related.map(e => <div key={e.index}>
          <button onClick={() => inspect({...reset, selectedEdgeIndex: e.index})}>{relationship(e)}</button>
          {e.claim.evidence[0] && cite(e.claim.evidence[0], e.claim.status)}
        </div>)}
        {!!nodes.length && !related.length && <p>No verified links for {node ? "this concept" : "this beat"}.</p>}
      </>}
    </div>
  </section>;
}

export function Aperture({reference, source, edition, index, dismiss}: {
  reference?: Reference; source: Source; edition: Edition; index: number; dismiss: () => void;
}) {
  const [zoom, setZoom] = useState(100);
  const area = useRef<HTMLDivElement>(null);
  const evidence = reference?.item;
  const status = reference?.status;
  useLayoutEffect(() => {
    const view = area.current?.querySelector<HTMLElement>(".viewport");
    const match = view?.querySelector(".match");
    if (!view || !match) return;
    const rect = match.getBoundingClientRect(), bounds = view.getBoundingClientRect();
    view.scrollLeft += rect.left - bounds.left + (rect.width - bounds.width) / 2;
    view.scrollTop += rect.top - bounds.top + (rect.height - bounds.height) / 2;
  }, [zoom]);
  return <section className="source-aperture" aria-label="Source Aperture">
    <div className="row">
      <button onClick={dismiss}>← Return to Beat {index + 1}</button>
      {evidence && <div className="zoom-controls" role="group" aria-label="Source zoom">
        <button aria-label="Zoom out" disabled={zoom <= 75} onClick={() => setZoom(zoom - 25)}>−</button>
        <button title={zoom + "% · Fit page width"} onClick={() => setZoom(100)}>Fit</button>
        <button aria-label="Zoom in" disabled={zoom >= 300} onClick={() => setZoom(zoom + 25)}>+</button>
      </div>}
    </div>
    {!evidence ? <p>No source passage is linked to this beat.</p> :
      !inScope(edition.summary.scope, source, evidence.page) ?
        <p role="alert">Unresolved evidence. This page is outside the edition’s scope.</p> : <>
        <small>{isWebDemoMode() ? "Reconstructed sample · " :
          (source.format === "pdf" ? "Original PDF" : source.format === "epub" ? "EPUB" :
            source.format === "markdown" ? "Markdown" : "Web snapshot") + " · "}Page {evidence.page} · Words {evidence.range[0] + 1}–{evidence.range[1]}
          {status && " · " + status[0].toUpperCase() + status.slice(1)}</small>
        <blockquote tabIndex={0}><mark>{evidence.quote}</mark></blockquote>
        <div className="evidence" ref={area} style={{"--page-width": zoom + "%"} as CSSProperties}>
          <SourcePage source={source} page={evidence.page} notes={[]} evidence={evidence}
            offset={0} zoom={760 * zoom / 100} />
        </div>
      </>}
  </section>;
}
