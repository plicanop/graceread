import { useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { isWebDemoMode } from "./webDemo";
import { SourcePage } from "./SourcePage";
import type { Note, Source } from "./library";

type Bounds = {left: number; top: number; width: number; height: number};

function fit(box: Bounds, area: HTMLElement): Bounds {
  const width = Math.min(area.clientWidth, Math.max(210, box.width));
  const height = Math.min(area.clientHeight, Math.max(160, box.height));
  return {width, height,
    left: Math.min(area.clientWidth - width, Math.max(0, box.left)),
    top: Math.min(area.clientHeight - height, Math.max(0, box.top))};
}

export function PagePin({source, page, notes, index, jump, remove, raise}: {
  source: Source; page: number; notes: Note[]; index: number;
  jump: () => void; remove: () => void; raise: () => void;
}) {
  const demo = isWebDemoMode();
  const card = useRef<HTMLElement>(null);
  const [box, setBox] = useState<Bounds>(() => {
    const width = Math.min(360, window.innerWidth * .3);
    return {width, height: Math.min(520, window.innerHeight * .59),
      left: window.innerWidth - width - 24 - index % 7 * 36, top: 95 + index % 7 * 38};
  });
  useLayoutEffect(() => {
    const area = card.current!.parentElement!;
    const observer = new ResizeObserver(() => {
      if (demo && (!area.clientWidth || !area.clientHeight)) return;
      setBox(current => fit(current, area));
    });
    observer.observe(area);
    return () => observer.disconnect();
  }, [demo]);
  function handle(resize: boolean) {
    if (!demo) return;
    return {
      role: "group", tabIndex: 0,
      "aria-label": (resize ? "Resize" : "Move") + " pinned page " + page + " with arrow keys",
      onKeyDown(event: KeyboardEvent) {
        const dx = event.key === "ArrowRight" ? 12 : event.key === "ArrowLeft" ? -12 : 0;
        const dy = event.key === "ArrowDown" ? 12 : event.key === "ArrowUp" ? -12 : 0;
        if (!dx && !dy) return;
        event.preventDefault();
        const area = card.current!.parentElement!;
        setBox(current => adjust(current, area, dx, dy, resize));
      },
    };
  }
  function adjust(b: Bounds, area: HTMLElement, dx: number, dy: number, resize: boolean) {
    return fit(resize ? {...b, width: Math.min(area.clientWidth - b.left, b.width + dx),
      height: Math.min(area.clientHeight - b.top, b.height + dy)} :
      {...b, left: b.left + dx, top: b.top + dy}, area);
  }
  const gesture = useRef<{id: number; x: number; y: number; start: Bounds; resize: boolean} | null>(null);
  function start(event: PointerEvent, resize: boolean) {
    if (event.button !== 0 || (!resize && (event.target as Element).closest("button"))) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    gesture.current = {id: event.pointerId, start: box, x: event.clientX, y: event.clientY, resize};
  }
  return <section ref={card} className="glass-frame reference" aria-label={"Pinned page " + page}
    style={{...box, zIndex: index + 1}} onPointerDownCapture={raise} onFocus={raise}
    onLostPointerCapture={() => { gesture.current = null; }}
    onPointerMove={e => {
      const drag = gesture.current;
      if (!drag || drag.id !== e.pointerId) return;
      const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
      setBox(adjust(drag.start, e.currentTarget.parentElement!, dx, dy, drag.resize));
    }}>
    <header onPointerDown={e => start(e, false)}>
      <span aria-hidden={demo ? undefined : true} {...handle(false)}>⠿</span>
      <button onClick={jump}>Jump to p. {page}</button>
      <button aria-label={"Unpin page " + page} onClick={remove}>×</button>
    </header>
    <div className="peek-body" onClick={jump} title={"Jump to page " + page}>
      <div inert>
        <SourcePage peek source={source} page={page} notes={notes} offset={0} zoom={540} />
      </div>
    </div>
    <span className="resize-pin" title="Resize pin" {...handle(true)} onPointerDown={e => start(e, true)} />
  </section>;
}
