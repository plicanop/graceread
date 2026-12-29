import { Fragment, useEffect, useLayoutEffect, useRef, useState } from "react";
import { localError, readPage, render, type Anchor, type Note, type Page, type Source } from "./library";
import type { Evidence } from "./editions";
import { Scan } from "./Scan";

type Props = {
  source: Source;
  page: number;
  offset: number;
  zoom: number;
  notes: Note[];
  target?: Anchor;
  overlay?: React.ReactNode;
  restoreZoom?: () => void;
} & ({
  peek?: never;
  evidence?: never;
  select: (anchor: Anchor | null) => void;
  remember: (offset: number) => void;
} | {
  peek?: never;
  evidence: Evidence;
  select?: never;
  remember?: never;
} | {
  peek: true;
  evidence?: never;
  select?: never;
  remember?: never;
});

// Capture before React changes the sheet size or reflows the text. A scroll
// percentage alone loses the current line when the number of lines changes.
export function captureZoom(view: HTMLElement) {
  const box = view.getBoundingClientRect();
  const x = box.left + view.clientWidth / 2;
  const y = box.top + view.clientHeight / 2;
  const sheet = view.querySelector(".sheet");
  if (sheet) {
    if (getComputedStyle(sheet).visibility !== "visible") return;
    const before = sheet.getBoundingClientRect();
    if (!before.width || !before.height) return;
    const fx = (x - before.left) / before.width;
    const fy = (y - before.top) / before.height;
    return () => {
      const after = sheet.getBoundingClientRect();
      view.scrollLeft += after.left + fx * after.width - x;
      view.scrollTop += after.top + fy * after.height - y;
    };
  }
  const words = view.querySelectorAll(".flow [data-word]");
  let lo = 0, hi = words.length;
  while (lo < hi) {
    const mid = Math.floor((lo + hi) / 2);
    if (words[mid].getBoundingClientRect().bottom < y) lo = mid + 1;
    else hi = mid;
  }
  const word = words[lo];
  if (!word) return;
  const top = word.getBoundingClientRect().top;
  return () => { view.scrollTop += word.getBoundingClientRect().top - top; };
}

function resolution(data: Page, evidence: Evidence, pdf: boolean) {
  const [start, end] = evidence.range;
  if (!Number.isInteger(start) || !Number.isInteger(end) || start < 0 || end <= start ||
      end > data.words.length) return "The word range is unavailable.";
  const words = data.words.slice(start, end);
  if (words.map(word => word.text).join(" ") !== evidence.quote)
    return "The saved quote does not match this passage.";
  if (pdf && words.some(({rect}) => {
    if (!rect || rect.length !== 4 || !rect.every(Number.isFinite)) return true;
    const [x, y, w, h] = rect;
    return x < 0 || y < 0 || w <= 0 || h <= 0 || x + w > 1.00001 || y + h > 1.00001;
  })) return "The page has no usable coordinates for this quote.";
  return "";
}

function includes(range: Anchor["range"], index: number) {
  return range && index >= range[0] && index < range[1];
}

// Merge only neighbouring boxes on the same line. A column gap or a line
// break starts another wash, leaving the selectable word geometry intact.
function evidenceLines(data: Page, [start, end]: Evidence["range"]) {
  const lines: {left: number; top: number; right: number; bottom: number}[] = [];
  for (const {rect: [x, y, w, h]} of data.words.slice(start, end)) {
    const last = lines[lines.length - 1];
    if (last && y + h / 2 >= last.top && y + h / 2 <= last.bottom &&
        x <= last.right + h && x + w >= last.left - h) {
      last.left = Math.min(last.left, x);
      last.top = Math.min(last.top, y);
      last.right = Math.max(last.right, x + w);
      last.bottom = Math.max(last.bottom, y + h);
    } else lines.push({left: x, top: y, right: x + w, bottom: y + h});
  }
  return lines;
}

export function SourcePage({
  source,
  page,
  offset,
  zoom,
  notes,
  target: requested,
  evidence,
  overlay,
  peek,
  restoreZoom,
  select,
  remember,
}: Props) {
  const { id, format, eligibility } = source;
  const pdf = format === "pdf";
  const [data, setData] = useState<Page>();
  const [image, setImage] = useState("");
  const [error, setError] = useState("");
  const [loaded, setLoaded] = useState(false);
  const pane = useRef<HTMLDivElement>(null);
  const initial = useRef(offset);
  const restored = useRef(false);

  const issue = data && evidence ? resolution(data, evidence, pdf) : "";
  const target = issue ? undefined : evidence ?? requested;
  useLayoutEffect(() => { restoreZoom?.(); }, [zoom, restoreZoom]);

  useEffect(() => {
    let active = true;
    let url = "";
    Promise.all([readPage(id, page), pdf ? render(id, page) : null])
      .then(([content, blob]) => {
        if (!active) return;
        if (blob) url = URL.createObjectURL(blob);
        else setLoaded(true);
        setData(content);
        setImage(url);
      })
      .catch((error) => {
        if (active) setError(localError(error));
      });
    return () => {
      active = false;
      if (url) URL.revokeObjectURL(url);
    };
  }, [id, page, pdf]);

  useLayoutEffect(() => {
    const view = pane.current;
    if (!loaded || !view) return;
    if (!restored.current) {
      view.scrollTop =
        initial.current * (view.scrollHeight - view.clientHeight);
      restored.current = true;
      remember?.(initial.current);
    }
    if (target) {
      const match = view.querySelector(
        target.range ? ".match" : ".transcription",
      );
      if (match && evidence) {
        // Centre only the aperture. Never scroll an enclosing edition beat.
        const rect = match.getBoundingClientRect();
        view.scrollTop += rect.top - view.getBoundingClientRect().top + (rect.height - view.clientHeight) / 2;
      } else if (match) match.scrollIntoView({ block: "center", inline: "nearest" });
      else view.scrollTop = 0;
    }
  }, [loaded, target, remember]);

  function selection() {
    if (!select) return;
    const selected = window.getSelection();
    if (!selected || selected.isCollapsed) return select(null);
    const range = selected.getRangeAt(0);
    const body = pane.current?.querySelector(".words, .flow");
    if (!body?.contains(range.commonAncestorContainer)) return select(null);

    // Use document order even for backwards selections. Separators live
    // outside the word spans. Touching a token boundary selects no letters.
    let start: number | undefined;
    let end = 0;
    for (const span of body.querySelectorAll<HTMLElement>("[data-word]")) {
      const text = span.firstChild;
      if (!text || !range.intersectsNode(text)) continue;
      if (range.startContainer === text && range.startOffset >= (text.textContent?.length ?? 0)) continue;
      if (range.endContainer === text && range.endOffset === 0) continue;
      const index = Number(span.dataset.word);
      start ??= index;
      end = index + 1;
    }
    select(start === undefined ? null : { page, range: [start, end] });
  }

  if (error)
    return (
      <div className="waiting" role="alert">
        {evidence ? "Unresolved evidence. Could not open the local page." : error}
      </div>
    );
  const ranges = notes
    .filter((n) => n.anchor.page === page)
    .map((n) => n.anchor.range);

  const mark = (i: number) => includes(target?.range ?? null, i)
    ? "match" : ranges.some(r => includes(r, i)) ? "marked" : "";
  const observations = eligibility?.observations ?? [];
  const missing = observations.some(item => item.includes("Remote images"));
  return (
    <div
      className="viewport"
      tabIndex={0}
      aria-label={"Page " + page}
      ref={pane}
      onScroll={(event) => {
        if (!restored.current) return;
        const view = event.currentTarget;
        const height = view.scrollHeight - view.clientHeight;
        if (height > 0)
          remember?.(Math.max(0, Math.min(1, view.scrollTop / height)));
      }}
    >
      {issue && <p role="alert" className="limitation">Unresolved evidence. {issue}</p>}
      {!loaded && (
        <div className="waiting" role="status">
          Opening page {page}…
        </div>
      )}
      {data && !pdf && (
        <article className="linear">
          <header>
            <small>{format === "epub" ? "EPUB · Chapter " + page :
              format === "markdown" ? "Markdown · Section " + page : "Web snapshot"}</small>
            <details>
              <summary>Text view · Layout flattened</summary>
              <p>Text follows the local index. Spacing, figures, tables and equations may differ from the original.</p>
              {observations.map((item, i) => <p key={i}>{item}</p>)}
            </details>
          </header>
          {missing && <p className="limitation">Remote images are unavailable offline, including any equations stored as MathJax images.</p>}
          {data.sparse && <p className="limitation">Little or no text was found in this section.</p>}
          <p className="flow" style={{ fontSize: `calc(var(--gr-prose-size) * ${zoom / 760})` }}
            onMouseUp={selection} onKeyUp={selection}>
            {data.words.map(({ text }, i) => (
              <Fragment key={i}>
                {i > 0 && (evidence && !issue && i > evidence.range[0] && i < evidence.range[1]
                  ? <span className="wash"> </span> : " ")}
                <span data-word={i} className={mark(i)}>{text}</span>
              </Fragment>
            ))}
          </p>
          {overlay}
        </article>
      )}
      {pdf && data && (
        <>
          {data.sparse && !evidence && !peek && (
            <Scan
              id={id}
              page={page}
              data={data}
            />
          )}
          <div
            className="sheet"
            style={{
              width: evidence || peek ? "100%" : zoom + "px",
              visibility: loaded ? "visible" : "hidden",
            }}
          >
            <img
              src={image}
              alt={"Original PDF, page " + page}
              draggable={false}
              onLoad={() => setLoaded(true)}
              onError={() => setError("Could not display this page.")}
            />
            <div className="words" onMouseUp={selection} onKeyUp={selection}>
              {evidence && !issue && evidenceLines(data, evidence.range).map(({left, top, right, bottom}, i) =>
                <div key={i} className="wash" aria-hidden="true" style={{
                  left: left * 100 + "%", top: top * 100 + "%",
                  width: (right - left) * 100 + "%", height: (bottom - top) * 100 + "%",
                }} />)}
              {data.words.map(({ text, rect }, i) => {
                if (!rect || rect.length !== 4) return null;
                const [x, y, w, h] = rect;
                return <span
                  key={i}
                  data-word={i}
                  className={mark(i)}
                  style={{
                    left: x * 100 + "%",
                    top: y * 100 + "%",
                    width: w * 100 + "%",
                    height: h * 100 + "%",
                    fontSize: h * 100 + "cqh",
                  }}
                >
                  {text}{" "}
                </span>;
              })}
            </div>
            {overlay}
          </div>
        </>
      )}
    </div>
  );
}
