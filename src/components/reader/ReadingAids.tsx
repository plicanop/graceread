import { useEffect, useRef, useState } from "react";
import type { Rendition } from "epubjs";
import type { SarvamPreferences } from "../../types";
import { getContentsList } from "../../services/epub";
import { useSpeech } from "../../hooks/useSpeech";

export function Spotlight({
  rendition,
  height,
  position,
}: {
  rendition: Rendition;
  height: number;
  position: string;
}) {
  const mask = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = mask.current;
    if (!el || !rendition.book) return;
    const handlers = getContentsList(rendition).map(({ document: doc }) => {
      const move = (e: MouseEvent) => {
        const frame = doc.defaultView?.frameElement;
        if (!frame || !el.parentElement) return;
        const y =
          frame.getBoundingClientRect().top +
          e.clientY -
          el.parentElement.getBoundingClientRect().top;
        el.style.top =
          Math.max(
            0,
            Math.min(el.parentElement.clientHeight - height, y - height / 2),
          ) + "px";
      };
      doc.addEventListener("mousemove", move);
      return () => doc.removeEventListener("mousemove", move);
    });
    return () => handlers.forEach((clear) => clear());
  }, [rendition, position, height]);
  return (
    <div aria-hidden className="focus-window" ref={mask} style={{ height }} />
  );
}

// Use a temporary paragraph tint so the EPUB text nodes and saved CFIs stay intact.
export function PassageAudio({
  rendition,
  settings,
  notify,
}: {
  rendition: Rendition;
  settings: SarvamPreferences;
  notify: (message: string) => void;
}) {
  const [block, setBlock] = useState<Element | null>(null);
  const { playback, speak, stop } = useSpeech(
    settings,
    () => {},
    (msg) => {
      if (msg) notify(msg);
    },
  );
  useEffect(() => {
    if (!block || playback?.phase !== "playing") return;
    const style = block.ownerDocument.createElement("style");
    style.textContent =
      "[data-grace-reading]{background-color:rgba(208,164,61,.23)!important}";
    block.ownerDocument.head.append(style);
    block.setAttribute("data-grace-reading", "");
    return () => {
      block.removeAttribute("data-grace-reading");
      style.remove();
    };
  }, [block, playback]);
  function play() {
    if (playback) return stop();
    try {
      const { start, end } = rendition.location;
      const content = getContentsList(rendition).find(
        (p) => p.sectionIndex === start.index,
      );
      const point = content?.range(start.cfi);
      if (!point || !content) throw Error();
      const range = content.document.createRange();
      for (const p of content.document.body.querySelectorAll(
        "p,blockquote,li,pre",
      )) {
        range.selectNodeContents(p);
        if (range.comparePoint(point.startContainer, point.startOffset) > 0)
          continue;
        if (range.isPointInRange(point.startContainer, point.startOffset))
          range.setStart(point.startContainer, point.startOffset);
        if (start.index === end.index) {
          const last = content.range(end.cfi);
          if (last && range.comparePoint(last.endContainer, last.endOffset) < 0)
            break;
          if (last && range.isPointInRange(last.endContainer, last.endOffset))
            range.setEnd(last.endContainer, last.endOffset);
        }
        const text = range.toString().trim();
        if (!text) continue;
        setBlock(p);
        speak("opening", Array.from(text).slice(0, 900).join(""));
        return;
      }
    } catch {
      /* Chapter changed while locating the paragraph. */
    }
    notify("No readable paragraph here. Try the next page.");
  }
  const label = playback ? "Stop reading" : "Read first paragraph aloud";
  return (
    <button
      title={label}
      aria-label={label}
      aria-pressed={!!playback}
      className="toolbar-button reader-icon"
      onClick={play}
    >
      <svg viewBox="0 0 24 24">
        <path
          fill="currentColor"
          d={playback ? "M6 6H18V18H6Z" : "M7 4L20 12L7 20Z"}
        />
      </svg>
    </button>
  );
}
