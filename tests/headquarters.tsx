// Offline visual fixtures only. Never import this entry point into the application.
import { createRoot } from "react-dom/client";
import type { Source } from "../src/direct/library";
import { Desk } from "../src/direct/Desk";
import { KeptCard, Plate } from "../src/direct/Plates";
import "../src/styles/tokens.css";
import "../src/direct/reading.css";

const root = createRoot(document.getElementById("root")!);
const titles: [string, Source["format"], number, number][] = [
  ["Observation of Gravitational Waves from a Binary Black Hole Merger", "pdf", 5, 16],
  ["Small Steps: Gradient Descent Notes", "epub", 2, 2],
  ["Gradient Accumulation in Practice", "markdown", 1, 4],
  ["Sparse Attention in Practice", "html", 1, 1],
];
const documents: Source[] = titles.map(([title,format,page,pageCount], i) => ({
  title, format, page, pageCount, id: String(i), offset: 0,
  eligibility: null, revision: null, origin: null,
}));

const noop = () => {};
declare global {
  interface Window { preview: (state: string) => void }
}
window.preview = (state) => {
  if (state === "examples") {
    // Olah, Computational Graphs: c = a+b, d = b+1, e = c*d.
    const graph: NonNullable<Parameters<typeof Plate>[0]["graph"]> = {
      nodes: [
        {label:"a",x:22,y:32}, {label:"b",x:22,y:86},
        {label:"c = a + b",x:132,y:32}, {label:"d = b + 1",x:132,y:108},
        {label:"e = c × d",x:264,y:70},
      ],
      edges: [[0,2],[1,2],[1,3],[2,4],[3,4]],
      description:"Both a and b feed c. b also feeds d. c and d multiply to give e.",
    };
    root.render(<main className="desk"><div className="canvas">
      <h1>On the Desk</h1>
      <Plate doc={{...documents[0], title:"Calculus on Computational Graphs"}} graph={graph} open={noop} />
      <h2>Kept</h2>
      <div className="archive"><KeptCard open={noop} item={{
        title:"Two paths from b", detail:"Changing b affects the product through both sums, c and d.",
        timestamp:"28 Dec 2026", origin:"Olah", context:"Computational Graphs",
      }}/></div>
    </div></main>);
    setTimeout(() => document.querySelector<HTMLButtonElement>(".discovery")?.focus(), 100);
    return;
  }
  root.render(<Desk key={state} documents={state === "empty" ? [] : documents}
    open={noop} upload={async () => {}} busy="" message="" retry={noop} resumeId="" reduce={false} setReduce={noop} opaque={false} setOpaque={noop}/>);
  setTimeout(() => {
    const el = (s: string) => document.querySelector<HTMLElement>(s)!;
    if (state === "library") el("nav button:nth-child(2)").click();
    if (state === "kept") el("nav button:nth-child(3)").click();
    if (state === "add") el("nav .solid").click();
    if (state === "focus") el(".canvas > .plate").focus();
    if (state === "drop") {
      const dataTransfer = new DataTransfer();
      dataTransfer.items.add(new File(["# Note"], "note.md"));
      el(".desk").dispatchEvent(new DragEvent("dragover", {dataTransfer, bubbles:true, cancelable:true}));
    }
  },100);
};
