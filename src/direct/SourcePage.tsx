import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { readPage, render, type Anchor, type Note, type Page } from "./library";
import { Scan } from "./Scan";

type Props = {
  id: string;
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
  id,
  page,
  offset,
  zoom,
  notes,
  target,
  select,
  remember,
  processing,
}: Props) {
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
    Promise.all([readPage(id, page), render(id, page)])
      .then(([content, blob]) => {
        if (!active) return;
        url = URL.createObjectURL(blob);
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
  }, [id, page]);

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
    const word = (node: Node | null) => {
      const el = node instanceof Element ? node : node?.parentElement;
      const span = el?.closest<HTMLElement>("[data-word]");
      return span && pane.current?.contains(span)
        ? Number(span.dataset.word)
        : null;
    };
    const a = word(selected.anchorNode);
    const b = word(selected.focusNode);
    if (a === null || b === null) return select(null);
    select({ page, range: [Math.min(a, b), Math.max(a, b) + 1] });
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
      {data && (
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
                  className={
                    includes(target?.range ?? null, i)
                      ? "match"
                      : ranges.some((r) => includes(r, i))
                        ? "marked"
                        : ""
                  }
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
