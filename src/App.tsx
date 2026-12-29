import { ActivityProvider } from "./direct/Activity";
import { useCallback, useEffect, useState } from "react";
import { Publication } from "./direct/Publication";
import type { Opening } from "./direct/readingState";
import { Desk } from "./direct/Desk";
import { Reader } from "./direct/Reader";
import { localError, importDocument, list, type Source } from "./direct/library";

export default function App() {
  const [documents, setDocuments] = useState<Source[]>([]);
  const [current, setCurrent] = useState<Source | null>(null);
  const [edition, setEdition] = useState<Opening>();
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState("Opening your library…");
  const [reduce, setReduce] = useState(false);
  const [opaque, setOpaque] = useState(false);
  const [incoming, setIncoming] = useState<File | string>();
  const [resumeId, setResumeId] = useState("");

  const refresh = useCallback(async () => {
    setBusy("Opening your library…");
    setMessage("");
    try {
      setDocuments(await list());
    } catch (error) {
      setMessage(localError(error));
    } finally {
      setBusy("");
    }
  }, []);
  useEffect(() => { void refresh(); }, [refresh]);

  async function open(file: File) {
    setBusy("Opening locally…");
    setMessage("");
    try {
      const doc = await importDocument(file);
      setDocuments(previous => [doc, ...previous.filter(item => item.id !== doc.id)]);
      return doc;
    } catch (error) {
      setMessage(localError(error));
    } finally {
      setBusy("");
    }
  }

  function closeReader(input?: File | string) {
    if (!current) return;
    setIncoming(input);
    setResumeId(current.id);
    setEdition(undefined);
    setCurrent(null);
    void refresh();
  }

  return (
    <div className={`${opaque ? "opaque" : ""} ${reduce ? "reduce" : ""}`}>
      <ActivityProvider documents={current ? [current, ...documents] : documents}>
        {current && edition ? (
          <Publication source={current} opening={edition} close={closeReader} />
        ) : current ? (
          <Reader source={current} close={closeReader} />
        ) : (
          <Desk incoming={incoming} documents={documents} open={(doc, publication) => { setEdition(publication); setCurrent(doc); }} upload={open}
            busy={busy} message={message} retry={refresh} resumeId={resumeId}
            reduce={reduce} setReduce={setReduce} opaque={opaque} setOpaque={setOpaque} />
        )}
      </ActivityProvider>
    </div>
  );
}
