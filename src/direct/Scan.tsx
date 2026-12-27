import { useState } from "react";
import { connect, connected, extract, type Page } from "./library";

type Props = {
  id: string;
  page: number;
  data: Page;
  processing: (busy: boolean) => void;
  update: (text: string) => void;
};

export function Scan({ id, page, data, processing, update }: Props) {
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");

  async function request() {
    processing(true);
    setError("");
    try {
      setStatus("Checking your local keyring…");
      if (!(await connected())) {
        setStatus("Connecting to Sarvam…");
        if (!(await connect())) return;
      }
      setStatus("Sarvam Vision is extracting page " + page + "…");
      update(await extract(id, page));
    } catch (error) {
      setError(String(error));
    } finally {
      setStatus("");
      processing(false);
    }
  }

  if (data.transcription)
    return (
      <section className="transcription">
        <strong>Sarvam Vision · Page {page}</strong>
        <p>{data.transcription}</p>
      </section>
    );
  return (
    <div className="scan">
      <span>
        {data.words.length ? "Limited embedded text." : "No embedded text."}{" "}
        Only page {page} will be sent if you extract it. Uses API credits.
      </span>
      {status ? (
        <span role="status">{status}</span>
      ) : (
        <button onClick={request}>Extract with Sarvam Vision</button>
      )}
      {error && <span role="alert">{error}</span>}
    </div>
  );
}
