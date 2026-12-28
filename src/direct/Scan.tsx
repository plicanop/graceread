import { useEffect, useState } from "react";
import { Invitation, useActivity } from "./Activity";
import { readPage, type Page } from "./library";

export function Scan({ id, page, data }: {id: string; page: number; data: Page}) {
  const {jobs} = useActivity();
  const [text, setText] = useState(data.transcription);
  const [failed, setFailed] = useState(false);
  const completed = jobs.some(({scope, state}) => state === "completed" &&
    scope.kind === "ocr" && scope.documentId === id && scope.page === page);

  useEffect(() => {
    if (!completed || text) return;
    let current = true;
    void readPage(id, page).then(result => {
      if (!current) return;
      if (result.transcription) setText(result.transcription);
      else setFailed(true);
    }, () => { if (current) setFailed(true); });
    return () => { current = false; };
  }, [completed, text, id, page]);

  if (text) return (
    <section className="transcription">
      <strong>Sarvam Vision · Page {page}</strong>
      <p>{text}</p>
    </section>
  );
  return (
    <div className="scan">
      <span>{data.words.length ? "Limited embedded text." : "No embedded text."} Extraction uses API credits.</span>
      {failed ? <p role="alert">Reopen this page to load the transcription.</p> :
        <Invitation request={{kind: "ocr", documentId: id, page}} />}
    </div>
  );
}
