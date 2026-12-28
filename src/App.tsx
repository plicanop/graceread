import { useCallback, useEffect, useState } from "react";
import { Desk } from "./direct/Desk";
import { Reader } from "./direct/Reader";
import { importDocument, list, type Source } from "./direct/library";

export default function App() {
  const [documents, setDocuments] = useState<Source[]>([]);
  const [current, setCurrent] = useState<Source | null>(null);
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
      setMessage(String(error));
    } finally {
      setBusy("");
    }
  }, []);
  useEffect(() => { void refresh(); }, [refresh]);

  async function open(file: File) {
    setBusy("Opening locally…");
    setMessage("");
    try {
      setCurrent(await importDocument(file));
    } catch (error) {
      setMessage(String(error));
    } finally {
      setBusy("");
    }
  }

  function closeReader(input?: File | string) {
    if (!current) return;
    setIncoming(input);
    setResumeId(current.id);
    setCurrent(null);
    void refresh();
  }

  return (
    <div className={`${opaque ? "opaque" : ""} ${reduce ? "reduce" : ""}`}>
      {current ? (
        <Reader source={current} close={closeReader} />
      ) : (
        <Desk incoming={incoming} documents={documents} open={setCurrent} upload={open}
          busy={busy} message={message} retry={refresh} resumeId={resumeId}
          reduce={reduce} setReduce={setReduce} opaque={opaque} setOpaque={setOpaque} />
      )}
    </div>
  );
}
