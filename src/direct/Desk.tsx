import type { Source } from "./library";

type Props = {
  documents: Source[];
  open: (doc: Source) => void;
  busy: string;
  choose: () => void;
};

function Plate({ doc, open }: { doc: Source; open: Props["open"] }) {
  return (
    <button className="plate" onClick={() => open(doc)}>
      <span className="plate-title">{doc.title}</span>
      <span className="plate-meta">
        <span>
          PDF · Page {doc.page} of {doc.pageCount}
        </span>
        Resume ↗
      </span>
      <span
        className="progress"
        style={{ width: (doc.page / doc.pageCount) * 100 + "%" }}
      />
    </button>
  );
}

export function Desk({ documents, open, busy, choose }: Props) {
  const [latest, ...archive] = documents;
  return (
    <>
      <header className="mast">
        <div className="brand">GraceRead</div>
        <div className="glass">
          <span>Desk</span>
          <span className="divider" />
          <button
            onClick={choose}
            disabled={!!busy}
            title="Open a local PDF (Ctrl+O)"
          >
            ＋ Add PDF
          </button>
        </div>
      </header>
      {busy ? (
        <div className="waiting" role="status">
          {busy}
        </div>
      ) : latest ? (
        <div className="collection">
          <h1>On the desk</h1>
          <Plate doc={latest} open={open} />
          {!!archive.length && (
            <section>
              <h2>Archive</h2>
              <div className="archive">
                {archive.map((doc) => (
                  <Plate doc={doc} open={open} key={doc.id} />
                ))}
              </div>
            </section>
          )}
        </div>
      ) : (
        <section className="empty">
          <svg
            viewBox="0 0 252 150"
            fill="none"
            stroke="currentColor"
            aria-hidden="true"
          >
            <path d="M12 59 140 8l100 43-128 57Z M12 69l100 49 128-57 M12 79l100 49 128-57 M12 89l100 49 128-57" />
            <path
              d="M12 51v46m100 3v46m128-103v46M140 0v16"
              strokeDasharray="2 3"
            />
            <path
              d="m57 57 80-33m-70 38 48-20m-37 25 80-33M89 72l80-33m-69 38 47-20"
              stroke="var(--accent)"
            />
          </svg>
          <h1>On the desk</h1>
          <p>Drop a PDF anywhere to read, search and annotate it locally.</p>
          <button className="solid" onClick={choose}>
            Read directly <span aria-hidden="true">↗</span>
          </button>
        </section>
      )}
    </>
  );
}
