import { Fragment, useEffect, useLayoutEffect, useRef, useState } from "react";
import { readPage, render, type Anchor, type Note, type Page, type Source } from "./library";
import { Scan } from "./Scan";

type Props = {
  source: Source;
  page: number;
  offset: number;
  zoom: number;
  notes: Note[];
  target?: Anchor;
  select: (anchor: Anchor | null) => void;
  remember: (offset: number) => void;
  processing: (busy: boolean) => void;
};

function includes(range: Anchor["range"], index: number) {
  return range && index >= range[0] && index < range[1];
}

export function SourcePage({
  source,
  page,
  offset,
  zoom,
  notes,
  target,
  select,
  remember,
  processing,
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
        if (active) setError(String(error));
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
      remember(initial.current);
    }
    if (target) {
      const match = view.querySelector(
        target.range ? ".match" : ".transcription",
      );
      if (match) match.scrollIntoView({ block: "center", inline: "nearest" });
      else view.scrollTop = 0;
    }
  }, [loaded, target, remember]);

  function selection() {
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
        {error}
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
          remember(Math.max(0, Math.min(1, view.scrollTop / height)));
      }}
    >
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
          <p className="flow" style={{ fontSize: 19 * zoom / 760 }}
            onMouseUp={selection} onKeyUp={selection}>
            {data.words.map(({ text }, i) => (
              <Fragment key={i}>{i > 0 && " "}<span data-word={i} className={mark(i)}>{text}</span></Fragment>
            ))}
          </p>
        </article>
      )}
      {pdf && data && (
        <>
          {data.sparse && (
            <Scan
              id={id}
              page={page}
              data={data}
              processing={processing}
              update={(transcription) => setData({ ...data, transcription })}
            />
          )}
          <div
            className="sheet"
            style={{
              width: zoom + "px",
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
              {data.words.map(({ text, rect: [x, y, w, h] }, i) => (
                <span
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
                </span>
              ))}
            </div>
          </div>
        </>
      )}
    </div>
  );
}
