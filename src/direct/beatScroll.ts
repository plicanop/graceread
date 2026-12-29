import { useCallback, useLayoutEffect, useRef, useState } from "react";
import { reset, type Opening, type useEditionPosition } from "./readingState";

type Position = ReturnType<typeof useEditionPosition>;

// The hero belongs to the first beat's saved interval. Subsequent boundaries
// are the points where the reading line enters each section, in pane pixels.
function boundary(view: HTMLElement, index: number) {
  if (index === 0) return 0;
  const section = view.querySelector<HTMLElement>(`[data-beat-index="${index}"]`);
  return section ? Math.max(0, section.offsetTop - Math.round(view.clientHeight * .24))
    : view.scrollHeight - view.clientHeight;
}

export function useBeatScroll({edition}: Opening, {latest, update}: Position, reduce: boolean) {
  const {beats} = edition.blueprint;
  const pane = useRef<HTMLDivElement>(null);
  const placed = useRef(0);
  const [ready, setReady] = useState(false);

  const place = useCallback(() => {
    const view = pane.current;
    const index = beats.findIndex(beat => beat.id === latest.current.beatId);
    if (!view || index < 0) return;
    const start = boundary(view, index);
    const end = boundary(view, index + 1);
    const maximum = end - (index < beats.length - 1 ? 1 : 0);
    view.scrollTop = Math.max(start, Math.min(maximum, start + (end - start) * latest.current.offset));
    placed.current = view.scrollTop;
  }, [beats, latest]);

  useLayoutEffect(() => {
    const view = pane.current!;
    let cancelled = false;
    let frame = 0;
    // Reflow on a width change, never pull the reader back on disclosure,
    // image load or normal scrolling.
    const observer = new ResizeObserver(place);
    void document.fonts.ready.then(() => {
      if (cancelled) return;
      frame = requestAnimationFrame(() => {
        place();
        observer.observe(view);
        setReady(true);
      });
    });
    return () => {
      cancelled = true;
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  }, [place]);

  const sample = useCallback((force = false) => {
    const view = pane.current;
    if (!ready || !view || (!force && placed.current === view.scrollTop)) return;
    const down = view.scrollTop > placed.current;
    const y = placed.current = view.scrollTop;
    let index = 0, end = beats.length;
    while (index + 1 < end) {
      const mid = (index + end) >> 1;
      if (boundary(view, mid) <= y) index = mid;
      else end = mid;
    }
    const start = boundary(view, index);
    const stop = boundary(view, index + 1);
    const offset = Math.min(1, Math.max(0, (y - start) / Math.max(1, stop - start)));
    const beatId = beats[index].id;
    if (beatId === latest.current.beatId) update({offset});
    else update({beatId, offset, ...reset});
    return down && y > 72;
  }, [beats, ready, latest, update]);

  const jump = useCallback((index: number) => {
    const view = pane.current;
    if (!ready || !view || !beats[index]) return;
    const top = boundary(view, index);
    view.scrollTo({top, behavior: reduce || matchMedia("(prefers-reduced-motion: reduce)").matches
      ? "instant" : "smooth"});
    // Let native scrolling drive the cursor, including an interrupted jump.
    sample();
  }, [beats, ready, reduce, sample]);
  return {pane, ready, jump, sample};
}
