import type { Source } from "./library";

const formats = { pdf: "PDF", markdown: "Markdown", epub: "EPUB", html: "Web snapshot" };
const units = { pdf: "Page", markdown: "Section", epub: "Chapter", html: "Essay" };

type Topology = {
  nodes: { label: string; x: number; y: number }[];
  edges: [number, number][];
  description: string;
};

function Drawing({ graph }: { graph: Topology }) {
  return (
    <svg className="drawing" viewBox="0 0 300 140" role="img" aria-label={graph.description}>
      {graph.edges.map(([from, to]) => {
        const a = graph.nodes[from], b = graph.nodes[to];
        return <line key={from + "-" + to} x1={a.x} y1={a.y} x2={b.x} y2={b.y} />;
      })}
      {graph.nodes.map(({ label, x, y }) => (
        <g key={label} transform={`translate(${x} ${y})`}>
          <circle r="5" />
          <text y="-12" textAnchor="middle">{label}</text>
        </g>
      ))}
    </svg>
  );
}

export function Plate({ doc, open, graph }: {
  doc: Source;
  open: (source: Source) => void;
  graph?: Topology;
}) {
  const progress = (doc.page - 1 + doc.offset) / doc.pageCount;
  return (
    <button className="plate" data-id={doc.id} onClick={() => open(doc)}>
      <span className="plate-title">{doc.title}</span>
      {graph && <Drawing graph={graph} />}
      <span className="plate-meta">
        <span>{formats[doc.format]} · {units[doc.format]} {doc.page} / {doc.pageCount}</span>
        <strong>{progress ? "Resume" : "Read"} ↗</strong>
      </span>
      {progress > 0 && <span className="progress" style={{ width: progress * 100 + "%" }} />}
    </button>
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
