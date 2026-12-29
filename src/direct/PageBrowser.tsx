import { useEffect, useRef, useState } from "react";
import type { Source } from "./library";
import { MiniPage } from "./Previews";
import { pages } from "./scope";

export function PageBrowser({source, page, bookmarks, jump, toggle}: {
  source: Source; page: number; bookmarks: number[];
  jump: (page: number) => void; toggle: (page: number) => void;
}) {
  const {pageCount, format} = source;
  const chapters = source.eligibility?.chapters.filter(item =>
    item.title.trim() && Number.isInteger(item.first_page) && item.first_page >= 1 &&
    Number.isInteger(item.page_count) && item.page_count > 0 &&
    item.first_page + item.page_count - 1 <= pageCount) ?? [];
  const [tab, setTab] = useState(format === "pdf" || !chapters.length ? "Pages" : "Outline");
  const [columns, setColumns] = useState(2);
  const nav = useRef<HTMLElement>(null);
  useEffect(() => {
    nav.current?.querySelector<HTMLElement>("[aria-current]")?.scrollIntoView({block:"nearest"});
  }, [tab, page, columns]);

  return <>
    <div className="row">
      {["Pages", "Outline", "Bookmarks"].map(name =>
        <button key={name} aria-pressed={tab === name} onClick={() => setTab(name)}>{name}</button>)}
    </div>
    {tab === "Pages" && <div className="row">
      <small>Page {page} of {pageCount}</small>
      <div>{[2,3].map(n => <button key={n} aria-pressed={columns === n}
        onClick={() => setColumns(n)}>{n} col</button>)}</div>
    </div>}
    <nav ref={nav} className={"results " + (tab === "Pages" ? "page-index" : "outline")}
      aria-label={tab} style={{gridTemplateColumns: "repeat(" + columns + ", minmax(0,1fr))"}}>
      {tab === "Pages" ? Array.from({length: pageCount}, (_, i) =>
        <button key={i} aria-label={"Page " + (i + 1)} aria-current={i + 1 === page ? "page" : undefined}
          onClick={() => jump(i + 1)}>
          {format === "pdf" && <MiniPage id={source.id} page={i + 1} />}
          {bookmarks.includes(i + 1) && <span className="ribbon" />}
          {i + 1}
        </button>) : tab === "Bookmarks" ? bookmarks.length ? bookmarks.map(n =>
        <div className="row" key={n}>
          <button aria-current={n === page ? "page" : undefined} onClick={() => jump(n)}>Page {n}</button>
          <button aria-label={"Remove bookmark on page " + n} onClick={() => toggle(n)}>Remove</button>
        </div>) : <small>No bookmarks yet. Press Ctrl+B to add one.</small>
      : chapters.length ? chapters.map(({title, first_page, page_count}, i) => {
        const current = page >= first_page && page < first_page + page_count;
        return <button key={i} aria-current={current ? "location" : undefined} onClick={() => jump(first_page)}>
          <small>{current && "Current · "}{pages(first_page, page_count)}</small>{title}
        </button>;
      }) : <small>No outline was found for this work.</small>}
    </nav>
  </>;
}
