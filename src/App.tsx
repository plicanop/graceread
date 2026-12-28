import { useCallback, useEffect, useState } from "react";
import { Desk } from "./direct/Desk";
import { Reader } from "./direct/Reader";
import { importDocument, list, type Source } from "./direct/library";

export default function App() {
  const [documents, setDocuments] = useState<Source[]>([]);
  const [current, setCurrent] = useState<Source | null>(null);
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState("Opening your library…");
  const [opaque, setOpaque] = useState(false);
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

  return (
    <div className={opaque ? "opaque" : undefined}>
      {current ? (
        <Reader source={current} close={() => {
          setResumeId(current.id);
          setCurrent(null);
          void refresh();
        }} />
      ) : (
        <Desk documents={documents} open={setCurrent} upload={open}
          busy={busy} message={message} retry={refresh} resumeId={resumeId}
          opaque={opaque} setOpaque={setOpaque} />
      )}
    </div>
  );
}
