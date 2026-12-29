import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type RefObject } from "react";
import { readPage, type Anchor, type Note, type Source } from "./library";
import { SourcePage } from "./SourcePage";
import { renderOverview } from "./thumbnails";
import { SavedInk } from "./Ink";
import { isWebDemoMode } from "./webDemo";

const modes = ["Single Page", "Double Page", "Continuous Scroll", "Overview Mode"] as const;
type Mode = typeof modes[number];
const fits = ["Auto Fit", "Fit Width", "Fit Height"] as const;
type Scale = number | typeof fits[number];
const baseWidth = 760;
const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(max, value));

export function usePageView(source: Source, page: number) {
  const viewport = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({width: 0, height: 0});
  const [mode, setMode] = useState<Mode>("Continuous Scroll");
  const [scale, setScale] = useState<Scale>("Auto Fit");
  const [overviewScale, setOverviewScale] = useState<Scale>("Auto Fit");
  const [jump, setJump] = useState({page: source.page, offset: source.offset});
  const [ratio, setRatio] = useState(1.36);
  const overview = mode === "Overview Mode";
  const continuous = mode === "Continuous Scroll";
  const double = mode === "Double Page";
  const setting = overview ? overviewScale : scale;
  const available = Math.max(100, size.width - 40);
  const columns = overview ? (size.width <= 840 ? 2 : 3) : double ? 2 : 1;
  const across = overview ? Math.floor((available - 18 * (columns - 1)) / columns) :
    double ? (available - 18) / 2 : available;
  const tall = Math.max(100, (size.height - 112) / (overview ? 1.36 : ratio));
  const width = Math.round(typeof setting === "number" ? setting * baseWidth / 100 :
    setting === "Fit Width" ? across : setting === "Fit Height" ? tall :
    overview ? across : continuous ? Math.min(baseWidth, across) : Math.min(across, tall));
  const first = continuous || overview ? 1 : double ? page - (page - 1) % 2 : page;
  const count = continuous || overview ? source.pageCount : Math.min(columns, source.pageCount - first + 1);
  const percent = width * 100 / baseWidth;
  const min = overview ? 10 : 20;
  const zoom = useCallback((next: Scale) => {
    (overview ? setOverviewScale : setScale)(typeof next === "number" ? clamp(next, min, 500) : next);
  }, [overview, min]);
  const anchor = useRef<{page: number; x: number; y: number; fx: number; fy: number} | null>(null);
  useLayoutEffect(() => {
    const el = viewport.current!;
    const resize = new ResizeObserver(() => {
      const width = el.clientWidth, height = el.clientHeight;
      setSize(previous => previous.width === width && previous.height === height ? previous : {width, height});
    });
    resize.observe(el);
    return () => resize.disconnect();
  }, []);
  useLayoutEffect(() => {
    const el = viewport.current!;
    let frame = 0;
    let delta = 0;
    function wheel(event: WheelEvent) {
      if (!event.ctrlKey && !event.metaKey) return;
      event.preventDefault();
      delta += event.deltaY * (event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? el.clientHeight : 1);
      if (frame) return;
      const {clientX: x, clientY: y} = event;
      let slot = (event.target as Element).closest<HTMLElement>(".page-slot");
      // In the gutters, anchor to the nearby row even if the selection is far offscreen.
      if (!slot && overview) {
        const grid = el.querySelector<HTMLElement>(".page-grid");
        if (grid) {
          const box = grid.getBoundingClientRect();
          const row = Math.floor((y - box.top + 22) / (width * 1.36 + 44));
          const col = clamp(Math.floor((x - box.left + 9) / (width + 18)), 0, columns - 1);
          slot = grid.children[clamp(row * columns + col, 0, grid.childElementCount - 1)] as HTMLElement;
        }
      }
      const sheet = slot ?? getSlot(viewport, page);
      if (!sheet) return;
      const box = sheet.getBoundingClientRect();
      frame = requestAnimationFrame(() => {
        frame = 0;
        const next = clamp(percent * Math.exp(-delta * .002), min, 500);
        delta = 0;
        if (Math.round(next * baseWidth / 100) === width) return;
        anchor.current = {page: Number(sheet.dataset.page), x, y, fx: (x-box.left)/box.width, fy: (y-box.top)/box.height};
        zoom(next);
      });
    }
    const stage = el.parentElement!;
    stage.addEventListener("wheel", wheel, {passive: false});
    return () => {
      stage.removeEventListener("wheel", wheel);
      cancelAnimationFrame(frame);
    };
  }, [page, percent, width, min, zoom, overview, columns]);

  const navigate = useCallback((next: number, offset = 0, focus = true) => {
    if (overview && focus) setMode("Continuous Scroll");
    setJump({page: next, offset});
  }, [overview]);
  return {viewport, page, jump, navigate, mode, setMode, overview, continuous, double, first, count,
    width, columns, percent, zoom, min, anchor, setRatio, ready: size.width > 0};
}

type View = ReturnType<typeof usePageView>;

export function ViewControls({view}: {view: View}) {
  const [open, setOpen] = useState(false);
  const menu = useRef<HTMLDivElement>(null);
  const {mode, setMode, percent, min, zoom} = view;
  const value = Math.round(percent);
  useEffect(() => {
    if (!open) return;
    function outside(e: PointerEvent) {
      if (!menu.current?.contains(e.target as Node)) setOpen(false);
    }
    window.addEventListener("pointerdown", outside);
    return () => window.removeEventListener("pointerdown", outside);
  }, [open]);
  return <>
    <div className="view-modes" role="group" aria-label="View mode">
      {modes.map((name,i) => <button key={name} title={name} aria-label={name} aria-pressed={mode === name}
        onClick={() => setMode(name)}>
        <svg aria-hidden="true" width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.5">
          {i === 0 && <rect x="4" y="2" width="12" height="16" rx="2" />}
          {i === 1 && <path d="M2 4h7v12H2zM11 4h7v12h-7z" />}
          {i === 2 && <path d="M4 1v5h12V1M4 19v-5h12v5M4 10h12" />}
          {i === 3 && [3,11].flatMap(x => [3,11].map(y => <rect key={x+','+y} x={x} y={y} width="6" height="6" rx="1"/>))}
        </svg>
        {i === 3 && isWebDemoMode() && <span className="demo-overview-label">Overview</span>}
      </button>)}
    </div>
    <span className="divider" />
    <div role="group" aria-label="Zoom" ref={menu} onKeyDown={event => {
      if (event.key === "Escape" && open) {
        event.stopPropagation();
        setOpen(false);
        menu.current?.querySelector<HTMLButtonElement>("[aria-expanded]")?.focus();
      }
    }} onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false); }}>
      <button aria-label="Zoom out" disabled={value <= min} onClick={() => zoom(value - 10)}>−</button>
      <form key={value} onSubmit={e => {
        e.preventDefault();
        const input = e.currentTarget.querySelector("input")!;
        zoom(input.valueAsNumber);
        input.blur();
      }}>
        <input type="number" required aria-label="Zoom percentage" min={min} max={500} step="any"
          defaultValue={value} onFocus={e => e.currentTarget.select()}
          onBlur={e => { e.currentTarget.value = String(value); }} />%
      </form>
      <button aria-label="Zoom in" disabled={value >= 500} onClick={() => zoom(value + 10)}>+</button>
      <button aria-label="Zoom presets" aria-expanded={open} onClick={() => setOpen(!open)}>⌃</button>
      {open && <div className="glass-frame zoom-menu">
        {[...fits, 75, 100, 125, 150, 200].map(item => <button key={item}
          onClick={() => { zoom(item); setOpen(false); }}>{typeof item === "number" ? item + "%" : item}</button>)}
      </div>}
    </div>
  </>;
}

function Preview({source, page, large}: {source: Source; page: number; large: boolean}) {
  const [image, setImage] = useState("");
  const [text, setText] = useState("");
  useEffect(() => {
    let url = "";
    const controller = new AbortController();
    async function load() {
      if (source.format === "pdf") {
        const blob = await renderOverview(source.id, page, controller.signal, large);
        if (blob && !controller.signal.aborted) setImage(url = URL.createObjectURL(blob));
      } else {
        const data = await readPage(source.id, page);
        if (!controller.signal.aborted) setText(data.words.slice(0, 450).map(w => w.text).join(" "));
      }
    }
    void load().catch(() => { if (!controller.signal.aborted) setText("Preview unavailable"); });
    return () => { controller.abort(); if (url) URL.revokeObjectURL(url); };
  }, [source, page, large]);
  return image ? <img src={image} alt="" draggable={false}/> : <span>{text}</span>;
}

type SlotProps = {
  source: Source;
  page: number;
  width: number;
  overview: boolean;
  active: boolean;
  visible: boolean;
  bookmarked: boolean;
  target?: Anchor;
  notes: Note[];
  select: (value: Anchor | null) => void;
  ready: (page: number, ratio?: number) => void;
  drawing: boolean;
};

const Slot = memo(function Slot({source, page, width, overview, active, visible, bookmarked, target, notes, select, ready, drawing}: SlotProps) {
  const slot = useRef<HTMLDivElement>(null);
  const [ratio, setRatio] = useState(1.36);
  const [loaded, setLoaded] = useState(false);
  useLayoutEffect(() => {
    if (!visible || overview) setLoaded(false);
  }, [visible, overview]);
  const onReady = useCallback((n: number, aspect?: number) => {
    setLoaded(true);
    if (aspect) setRatio(aspect);
    if (!overview) ready(n, aspect);
  }, [ready, overview]);
  useLayoutEffect(() => {
    if (!loaded || !visible || overview) return;
    const el = slot.current!;
    const observer = new ResizeObserver(() => {
      if (el.offsetHeight) setRatio(el.offsetHeight / el.offsetWidth);
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [loaded, visible, overview]);
  const ribbon = useMemo(() => bookmarked && <span className="ribbon" aria-label="Bookmarked" />, [bookmarked]);
  const overlay = useMemo(() => <>{ribbon}{!drawing && <SavedInk id={source.id} page={page}/>}</>,
    [ribbon, drawing, source.id, page]);
  return <div className="page-slot" data-page={page} ref={slot} data-active={active || undefined}
    style={{height: overview ? (drawing ? undefined : width * 1.36) : !loaded || !visible ? width * ratio : undefined}}>
    {overview && !drawing ? <button className="tile" aria-label={"Select page " + page} aria-current={active ? "page" : undefined}
      title="Double-click or press Enter to focus page">
      {visible && <Preview source={source} page={page} large={width > 380}/>}
      {visible && overlay}
    </button> : visible && <StreamPage source={source} page={page} offset={0}
      zoom={source.format === "pdf" ? baseWidth : width} notes={notes}
      select={select} target={target} onReady={onReady} overlay={overlay} />}
    {overview && <small>{page}</small>}
  </div>;
});

// PDF geometry is handled in CSS, so zooming can reuse the selectable text layer.
const StreamPage = memo(SourcePage);

type StreamProps = {
  view: View;
  source: Source;
  bookmarks: number[] | null;
  notes: Note[];
  target?: Anchor;
  select: SlotProps["select"];
  remember: (page: number, offset: number) => void;
  go: (page: number) => void;
  drawing: boolean;
};

function getSlot(root: RefObject<HTMLDivElement | null>, page: number) {
  return root.current?.querySelector<HTMLElement>('[data-page="' + page + '"]');
}

export function PageStream({view, source, bookmarks, notes, target, select, remember, go, drawing}: StreamProps) {
  const {viewport, overview, continuous, first, count, width, columns, page, jump, anchor, setRatio} = view;
  const [visible, setVisible] = useState(new Set<number>());
  const [observedMode, setObservedMode] = useState(view.mode);
  const [loaded, setLoaded] = useState(0);
  const ratios = useRef(new Map<number, number>());
  const onReady = useCallback((n: number, ratio?: number) => {
    if (ratio) ratios.current.set(n, ratio);
    setLoaded(value => value + 1);
  }, []);
  useLayoutEffect(() => {
    const ratio = ratios.current.get(page);
    if (ratio) setRatio(ratio);
  }, [page, loaded, setRatio]);

  useLayoutEffect(() => {
    const root = viewport.current!;
    if (!view.ready || (!overview && !continuous)) return;
    const observer = new IntersectionObserver(entries => {
      setObservedMode(view.mode);
      setVisible(previous => {
        const next = new Set(previous);
        for (const entry of entries) {
          const n = Number((entry.target as HTMLElement).dataset.page);
          if (entry.isIntersecting) next.add(n);
          else next.delete(n);
        }
        return next;
      });
    }, {root, rootMargin: overview ? "240px" : "85% 0px"});
    root.querySelectorAll(".page-slot").forEach(el => observer.observe(el));
    return () => { observer.disconnect(); setVisible(new Set()); };
  }, [viewport, view.ready, view.mode, overview, continuous, count]);

  // The stored point belongs to one page. Keep it stationary when a neighbour
  // finishes rendering, even for mixed paper sizes and reflowable chapters.
  const point = useRef(jump);
  const previousJump = useRef<typeof jump | null>(null);
  const pendingMatch = useRef<Anchor | undefined>(undefined);
  const previousMode = useRef(view.mode);
  const previousWidth = useRef(width);
  useLayoutEffect(() => {
    if (!view.ready) return;
    const root = viewport.current!;
    const changed = previousJump.current !== jump;
    if (changed) {
      point.current = jump;
      previousJump.current = jump;
      pendingMatch.current = target;
    }
    const modeChanged = previousMode.current !== view.mode;
    const resized = previousWidth.current !== width;
    previousWidth.current = width;
    previousMode.current = view.mode;
    const focus = anchor.current;
    anchor.current = null;
    const slot = getSlot(viewport, focus?.page ?? point.current.page);
    if (!slot) return;
    const box = slot.getBoundingClientRect();
    const rect = root.getBoundingClientRect();
    const match = pendingMatch.current && slot.querySelector<HTMLElement>(
      pendingMatch.current.range ? ".match" : ".transcription");
    if (match) {
      pendingMatch.current = undefined;
      const hit = match.getBoundingClientRect();
      const distance = Math.max(0, hit.top - box.top - (root.clientHeight - hit.height) / 2);
      root.scrollTop += box.top - rect.top - 16 + distance;
      if (hit.left < rect.left || hit.right > rect.right)
        root.scrollLeft += hit.left - rect.left - (root.clientWidth - hit.width) / 2;
      point.current = {page: point.current.page, offset: distance / Math.max(1, box.height)};
    } else if (focus && !changed) {
      root.scrollTop += box.top + focus.fy * box.height - focus.y;
      root.scrollLeft += box.left + focus.fx * box.width - focus.x;
    } else {
      const height = continuous ? box.height : Math.max(0, box.height + 112 - root.clientHeight);
      root.scrollTop += box.top - rect.top - 16 + (overview ? 0 : point.current.offset * height);
      if (changed || modeChanged || resized) {
        if (view.double && root.scrollWidth > root.clientWidth) root.scrollLeft += box.left - rect.left - 20;
        else if (overview) root.scrollLeft += box.left - rect.left - (root.clientWidth - box.width) / 2;
        else root.scrollLeft = Math.max(0, (root.scrollWidth - root.clientWidth) / 2);
      }
    }
  }, [jump, view.mode, view.ready, width, columns, loaded, target, viewport, anchor, continuous, overview, view.double]);

  function track(root: HTMLDivElement) {
    if (overview || !view.ready) return;
    const top = root.getBoundingClientRect().top + 16;
    let n = page;
    if (continuous) {
      let low = 1, high = count;
      while (low < high) {
        const mid = Math.ceil((low + high) / 2);
        const slot = getSlot(viewport, mid);
        if (slot && slot.getBoundingClientRect().top <= top + 1) low = mid;
        else high = mid - 1;
      }
      n = low;
    }
    const slot = getSlot(viewport, n);
    if (!slot) return;
    const box = slot.getBoundingClientRect();
    const height = continuous ? box.height : Math.max(0, box.height + 112 - root.clientHeight);
    const offset = height > 0 ? clamp((top - box.top) / height, 0, 1) : 0;
    point.current = {page: n, offset};
    if (pendingMatch.current?.page !== n) pendingMatch.current = undefined;
    remember(n, offset);
  }

  return <div className="viewport page-stream" tabIndex={0} aria-label="Document pages" ref={viewport}
    onScroll={event => track(event.currentTarget)}
    onClick={event => {
      if (!overview) return;
      const el = (event.target as Element).closest(".tile")?.closest<HTMLElement>(".page-slot");
      if (!el) return;
      const n = Number(el.dataset.page);
      point.current = {page: n, offset: 0};
      pendingMatch.current = undefined;
      remember(n, 0);
    }}
    onDoubleClick={event => {
      if (!overview) return;
      const el = (event.target as Element).closest(".tile")?.closest<HTMLElement>(".page-slot");
      if (el) go(Number(el.dataset.page));
    }}
    onKeyDown={event => {
      if (overview && event.key === "Enter" && (event.target as Element).matches(".tile")) {
        event.preventDefault();
        go(Number((event.target as Element).closest<HTMLElement>(".page-slot")?.dataset.page));
      }
    }}>
    {view.ready && <div className="page-grid" data-continuous={continuous} data-overview={overview}
      style={{gridTemplateColumns: "repeat(" + Math.min(count, columns) + ", " + width + "px)"}}>
      {Array.from({length: count}, (_, i) => {
        const n = first + i;
        return <Slot key={n} source={source} page={n} width={width} overview={overview} active={overview && page === n}
          visible={(!continuous && !overview) || n === page || (observedMode === view.mode && visible.has(n))}
          bookmarked={!!bookmarks?.includes(n)} notes={notes} target={target?.page === n ? target : undefined}
          select={select} ready={onReady} drawing={drawing && page === n} />;
      })}
    </div>}
  </div>;
}
