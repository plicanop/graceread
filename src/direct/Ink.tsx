import { useLayoutEffect, useRef, useState, type PointerEvent } from "react";

const colors = {
  Charcoal: "var(--ink)", Vermilion: "var(--accent)",
  Cobalt: "var(--gr-cobalt)", "Warm Yellow": "var(--gr-yellow)",
};
type Color = keyof typeof colors;
type Tool = "Pen" | "Highlighter" | "Eraser";
type Stroke = { color: Color; width: number; highlight: boolean; points: string };
type Stack = { past: Stroke[][]; strokes: Stroke[]; future: Stroke[][] };

function read(key: string): {strokes: Stroke[]; error: string} {
  try {
    const strokes: Stroke[] = JSON.parse(localStorage.getItem(key) ?? "[]");
    if (!Array.isArray(strokes) || !strokes.every(s => Object.prototype.hasOwnProperty.call(colors, s.color) &&
      Number.isFinite(s.width) && typeof s.points === "string" && /^[\d., -]+$/.test(s.points))) throw Error();
    return {strokes, error: ""};
  } catch {
    return {strokes: [], error: "Could not read saved ink. Drawing is unavailable on this page."};
  }
}

export function SavedInk({id, page}: {id: string; page: number}) {
  const [saved] = useState(() => read("graceread.ink.v1:" + id + ":" + page));
  if (!saved.strokes.length) return null;
  return <svg className="ink-layer" aria-hidden="true" viewBox="0 0 1000 1000" preserveAspectRatio="none">
    <Lines strokes={saved.strokes} />
  </svg>;
}

export function useInk(id: string, page: number, notify?: (message: string) => void) {
  const [drawing, setDrawing] = useState(false);
  const receipt = useRef("");
  useLayoutEffect(() => { if (!drawing) receipt.current = ""; }, [drawing]);
  const [color, setColor] = useState<Color>("Charcoal");
  const [size, setSize] = useState(3);
  const [tool, setTool] = useState<Tool>("Pen");
  const key = "graceread.ink.v1:" + id + ":" + page;
  const [loaded, setLoaded] = useState(() => ({key, ...read(key)}));
  const [stack, setStack] = useState<Stack>({past: [], strokes: loaded.strokes, future: []});
  const [error, setError] = useState("");
  if (key !== loaded.key) {
    const next = read(key);
    setLoaded({key, ...next});
    setStack({past: [], strokes: next.strokes, future: []});
    setError("");
  }
  const {past, strokes, future} = stack;
  function save(next: Stack) {
    if (loaded.error) return;
    try {
      if (next.strokes.length) localStorage.setItem(key, JSON.stringify(next.strokes));
      else localStorage.removeItem(key);
      if (notify) receipt.current = (next.strokes.length ? "Ink saved to page " : "Ink cleared from page ") + page;
      setStack(next);
      setError("");
    } catch {
      setError("Ink change could not be saved. Check local storage space.");
    }
  }
  function replace(next: Stroke[]) {
    save({past: [...past.slice(-39), strokes], strokes: next, future: []});
  }
  const overlay = drawing && <InkLayer key={key} page={page} enabled={drawing && !loaded.error}
    strokes={strokes} replace={replace} color={color} tool={tool} size={size} />;
  function dock(turn: (delta: number) => void, count: number) {
    return drawing && <div className="glass draw-dock" role="group" aria-label="Instant Draw">
      {(["Pen","Highlighter","Eraser"] as const).map(name =>
        <button key={name} aria-pressed={name === tool} onClick={() => setTool(name)}>{name}</button>)}
      <span className="divider" />
      {(Object.keys(colors) as Color[]).map(name => <button className="swatch" key={name} aria-label={name}
        title={name} aria-pressed={color === name} style={{background: colors[name]}}
        onClick={() => { setColor(name); if (tool === "Eraser") setTool("Pen"); }} />)}
      <label>Size <input type="range" min="1" max="10" value={size} onChange={e => setSize(e.target.valueAsNumber)} /></label>
      <button disabled={!past.length} onClick={() =>
        save({past: past.slice(0,-1), strokes: past[past.length-1], future: [strokes,...future]})}>Undo</button>
      <button disabled={!future.length} onClick={() =>
        save({past: [...past,strokes], strokes: future[0], future: future.slice(1)})}>Redo</button>
      <button disabled={page === 1} onClick={() => turn(-1)}>Prev</button>
      <span>{notify && "Page "}{page} / {count}</span>
      <button disabled={page === count} onClick={() => turn(1)}>Next</button>
      <button disabled={!strokes.length} onClick={() => replace([])}>Clear</button>
      <button className="solid" onClick={() => {
        if (!error && !loaded.error && receipt.current) notify?.(receipt.current);
        setDrawing(false);
      }}>Done</button>
    </div>;
  }
  return {drawing, setDrawing, overlay, dock, error: error || loaded.error};
}

function InkLayer({page, enabled, strokes, replace, tool, size, color}: {
  page: number;
  enabled: boolean; strokes: Stroke[]; replace: (next: Stroke[]) => void;
  tool: Tool; size: number; color: Color;
}) {
  const pointer = useRef<number | null>(null);
  const [line, setLine] = useState<Stroke>();
  const [erased, setErased] = useState(new Set<number>());
  const svg = useRef<SVGSVGElement>(null);
  // Map the entire viewport onto the existing page-relative ink coordinate
  // system. Points in the margins can be negative or greater than 1000.
  useLayoutEffect(() => {
    const layer = svg.current!;
    const stage = layer.parentElement!;
    const stream = stage.querySelector(".page-stream")!;
    const slot = stream.querySelector('[data-page="' + page + '"]');
    if (!slot) return;
    function align() {
      const paper = slot?.querySelector(".sheet, .linear") ?? slot;
      if (!paper) return;
      const rect = paper.getBoundingClientRect(), frame = layer.getBoundingClientRect();
      if (!rect.width || !rect.height) return;
      const sx = 1000 / rect.width, sy = 1000 / rect.height;
      layer.setAttribute("viewBox", [(frame.left - rect.left) * sx, (frame.top - rect.top) * sy,
        frame.width * sx, frame.height * sy].join(" "));
    }
    align();
    const observer = new ResizeObserver(align);
    observer.observe(layer);
    observer.observe(slot);
    stream.addEventListener("scroll", align);
    return () => { observer.disconnect(); stream.removeEventListener("scroll", align); };
  }, [page]);
  function point(e: PointerEvent<SVGSVGElement>) {
    const xy = new DOMPoint(e.clientX, e.clientY).matrixTransform(e.currentTarget.getScreenCTM()!.inverse());
    return xy.x.toFixed(2) + "," + xy.y.toFixed(2);
  }
  function erase(e: PointerEvent<SVGSVGElement>) {
    const hit = document.elementFromPoint(e.clientX, e.clientY);
    if (hit instanceof SVGPolylineElement && e.currentTarget.contains(hit))
      setErased(previous => new Set(previous).add(Number(hit.dataset.index)));
  }
  function cancel() {
    pointer.current = null;
    setLine(undefined);
    setErased(new Set());
  }
  return <svg ref={svg} className="ink-layer" aria-hidden="true" preserveAspectRatio="none"
    data-enabled={enabled} onPointerDown={e => {
      if (pointer.current !== null || e.button !== 0) return;
      e.currentTarget.setPointerCapture(e.pointerId);
      pointer.current = e.pointerId;
      if (tool === "Eraser") return erase(e);
      const highlight = tool === "Highlighter";
      setLine({color, highlight, width: size * (highlight ? 5 : 1), points: point(e) + " " + point(e)});
    }} onPointerMove={e => {
      if (pointer.current !== e.pointerId) return;
      if (tool === "Eraser") return erase(e);
      const xy = point(e);
      setLine(s => s && {...s, points: s.points + " " + xy});
    }} onPointerCancel={cancel} onPointerUp={e => {
      if (pointer.current !== e.pointerId) return;
      if (line) replace([...strokes, line]);
      else if (erased.size) replace(strokes.filter((_,i) => !erased.has(i)));
      cancel();
    }}>
    <Lines strokes={line ? [...strokes, line] : strokes} erased={erased} />
  </svg>;
}

function Lines({strokes, erased}: {strokes: Stroke[]; erased?: Set<number>}) {
  return strokes.map((stroke, i) => !erased?.has(i) &&
      <polyline key={i} data-index={i} points={stroke.points} stroke={colors[stroke.color]}
        fill="none" strokeWidth={stroke.width} vectorEffect="non-scaling-stroke"
        strokeLinecap="round" strokeLinejoin="round" opacity={stroke.highlight ? .32 : 1} />);
}
