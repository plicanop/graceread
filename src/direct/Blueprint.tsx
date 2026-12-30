import { useEffect, useMemo, useState } from "react";
import { isWebDemoMode } from "./webDemo";
import { getCompositionProgress, onCompositionProgress, type CompositionProgress, type Edge, type Edition } from "./editions";

// Accept only static drawing primitives. Never mount parsed nodes in the page.
// Image mode also isolates element IDs, styles and local marker references.
const primitives = new Set("svg title desc defs marker g path rect line circle ellipse polyline polygon text tspan".split(" "));
const attributes = new Set(("xmlns viewBox width height role aria-label aria-labelledby id class " +
  "x y x1 y1 x2 y2 cx cy r rx ry dx dy points d transform fill stroke stroke-width " +
  "stroke-dasharray stroke-linecap stroke-linejoin opacity fill-opacity stroke-opacity " +
  "font-family font-size font-weight text-anchor dominant-baseline vector-effect color " +
  "markerWidth markerHeight markerUnits refX refY orient marker-end marker-start preserveAspectRatio").split(" "));

const tokenPaint = /^var\(--(?:ink-primary|ink-muted|ink-accent|paper-sheet|paper-recess|rule-hairline), *#[a-fA-F0-9]{6}\)$/;

export function staticDrawing(svg: string) {
  if (!svg || /<[!?]/.test(svg)) return;
  const root = new DOMParser().parseFromString(svg, "image/svg+xml").documentElement;
  if (root.tagName !== "svg") return;
  for (const node of [root, ...root.querySelectorAll("*")]) {
    if (!primitives.has(node.tagName) || node.namespaceURI !== "http://www.w3.org/2000/svg") return;
    for (const {name, value} of node.attributes) {
      if (!attributes.has(name) && !/^data-[a-z-]+$/.test(name)) return;
      if (/^(fill|stroke|color)$/.test(name) && !tokenPaint.test(value) &&
          !/^(#[a-f0-9]{3,8}|[a-z]+|rgba?\([\d.,% ]+\))$/i.test(value)) return;
      if (/^marker-/.test(name) && !/^url\(#[\w-]+\)$/.test(value)) return;
    }
  }
  return root;
}

function imageSource(svg: string) {
  const root = staticDrawing(svg);
  if (!root) return;
  if (root.classList.replace("gr-mode-stage", "gr-mode-plate"))
    root.setAttribute("data-render-mode", "plate");
  root.classList.add("gr-svg-plate");
  // CSS outside the image cannot reach its children. Strip stage detail from
  // this detached copy, including labels from editions predating semantic hooks.
  root.querySelectorAll('.gr-stage-only, .gr-edge-label, g[data-kind="edge"] text')
    .forEach(element => element.remove());
  return "data:image/svg+xml;charset=utf-8," + encodeURIComponent(new XMLSerializer().serializeToString(root));
}

export function Topology({edition}: {edition: Edition}) {
  const src = useMemo(() => imageSource(edition.topologySvg), [edition.topologySvg]);
  const [failed, setFailed] = useState(false);
  return src && !failed ? <img className="drawing gr-svg-plate" alt={(isWebDemoMode() ? "Sample diagram · " : "Verified topology · ") + edition.summary.title}
    src={src} onError={() => setFailed(true)} /> : null;
}

function edgeKey(edge: Edge) {
  return JSON.stringify([edge.from, edge.to, edge.claimId, edge.label]);
}

export function LiveBlueprint({id}: {id: string}) {
  const [snapshot, setSnapshot] = useState<CompositionProgress & {restored: Set<string>}>();
  const [warning, setWarning] = useState("");
  useEffect(() => {
    let closed = false;
    function accept(next: CompositionProgress | null, restored = false) {
      if (closed || !next || next.jobId !== id) return;
      setSnapshot(old => {
        if (old && old.version >= next.version) return old;
        // A checkpoint is already drawn. Keep its unchanged links still on later passes.
        const keys = next.edges.map(edgeKey);
        return {...next, restored: new Set(keys.filter(key => restored || old?.restored.has(key)))};
      });
    }
    const subscription = onCompositionProgress(accept);
    void subscription.then(async () => {
      if (!closed) accept(await getCompositionProgress(id), true);
    }).catch(() => {
      if (!closed) setWarning("Blueprint updates unavailable. Check External activity.");
    });
    return () => {
      closed = true;
      void subscription.then(stop => stop(), () => {});
    };
  }, [id]);
  if (!snapshot) return <small role="status">{warning || "Awaiting discoveries"}</small>;
  const nodes = new Map(snapshot.nodes.map(node => [node.id, node.label]));
  return <div className="blueprint" tabIndex={0} data-verified={snapshot.verified}>
    <small role="status">{snapshot.pass} · {snapshot.verified ? "Verified" : "Provisional"}</small>
    <p>{snapshot.nodes.map(node => node.label).join(" · ")}</p>
    {snapshot.edges.map(edge => nodes.has(edge.from) && nodes.has(edge.to) &&
      <div className="relationship" key={edgeKey(edge)} data-restored={snapshot.restored.has(edgeKey(edge))}>
        <span>{nodes.get(edge.from)}</span>
        <span>{edge.label}
          <svg viewBox="0 0 100 12" aria-hidden="true">
            <path d="M1 6H98" pathLength="100" />
            <path d="M92 1L98 6L92 11" />
          </svg>
        </span>
        <span>{nodes.get(edge.to)}</span>
      </div>)}
    {warning && <p>{warning}</p>}
  </div>;
}
