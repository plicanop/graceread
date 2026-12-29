import { useCallback, useLayoutEffect, useRef, useState } from "react";
import { reset, type Opening, type useEditionPosition } from "./readingState";

type Position = ReturnType<typeof useEditionPosition>;

// Use one coordinate system for scroll, jump and restore. The last section is
// at least one viewport tall, so even a one-line conclusion can reach the top.
export function useBeatScroll({edition}: Opening, {latest, update}: Position) {
  const {beats} = edition.blueprint;
  const pane = useRef<HTMLDivElement>(null);
  const placed = useRef(0);
  const [ready, setReady] = useState(false);

  const place = useCallback(() => {
    const view = pane.current!;
    const index = beats.findIndex(beat => beat.id === latest.current.beatId);
    const section = view.children[index] as HTMLElement;
    const end = (section.nextElementSibling as HTMLElement | null)?.offsetTop ??
      (view.scrollHeight - view.clientHeight);
    const start = section.offsetTop;
    const maximum = end - (index < beats.length - 1 ? 1 : 0);
    view.scrollTop = Math.max(start, Math.min(maximum, start + (end - start) * latest.current.offset));
    placed.current = view.scrollTop;
  }, [beats, latest]);

  useLayoutEffect(() => {
    const view = pane.current!;
    let cancelled = false;
    let frame = 0;
    const observer = new ResizeObserver(place);
    void document.fonts.ready.then(() => {
      if (cancelled) return;
      frame = requestAnimationFrame(() => {
        place();
        observer.observe(view);
        for (const child of view.children) observer.observe(child);
        setReady(true);
      });
    });
    return () => {
      cancelled = true;
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  }, [place]);

  const sample = useCallback(() => {
    const view = pane.current;
    if (!ready || !view || placed.current === view.scrollTop) return;
    const y = placed.current = view.scrollTop;
    let index = 0, end = beats.length;
    while (index + 1 < end) {
      const mid = (index + end) >> 1;
      if ((view.children[mid] as HTMLElement).offsetTop <= y) index = mid;
      else end = mid;
    }
    const start = (view.children[index] as HTMLElement).offsetTop;
    const stop = (view.children[index + 1] as HTMLElement | undefined)?.offsetTop ??
      (view.scrollHeight - view.clientHeight);
    const offset = Math.min(1, Math.max(0, (y - start) / Math.max(1, stop - start)));
    const beatId = beats[index].id;
    if (beatId === latest.current.beatId) update({offset});
    else update({beatId, offset, ...reset});
  }, [beats, ready, latest, update]);

  const jump = useCallback((index: number) => {
    if (!ready || !beats[index]) return;
    update({beatId: beats[index].id, offset: 0, ...reset});
    place();
  }, [beats, place, ready, update]);
  return {pane, ready, jump, sample, place};
}
