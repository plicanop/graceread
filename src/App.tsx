import { useCallback, useEffect, useRef, useState } from "react";
import { Desk } from "./direct/Desk";
import { Reader } from "./direct/Reader";
import { importPdf, list, type Source } from "./direct/library";

export default function App() {
  const [documents, setDocuments] = useState<Source[]>([]);
  const [current, setCurrent] = useState<Source | null>(null);
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState("Opening your library…");
  const [dragging, setDragging] = useState(false);
  const chooser = useRef<HTMLInputElement>(null);

  const refresh = useCallback(async () => {
    setMessage("");
    try {
      setDocuments(await list());
    } catch (error) {
      setMessage(String(error));
    } finally {
      setBusy("");
    }
  }, []);
  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    const shortcut = (event: KeyboardEvent) => {
      if (!current && !busy && event.ctrlKey && event.key === "o") {
        event.preventDefault();
        chooser.current?.click();
      }
    };
    window.addEventListener("keydown", shortcut);
    return () => window.removeEventListener("keydown", shortcut);
  }, [current, busy]);

  async function open(file?: File) {
    if (!file || busy) return;
    setMessage("");
    setBusy("Opening PDF locally…");
    try {
      setCurrent(await importPdf(file));
    } catch (error) {
      setMessage(String(error));
    } finally {
      setBusy("");
    }
  }

  if (current)
    return (
      <Reader
        source={current}
        close={() => {
          setBusy("Opening your library…");
          setCurrent(null);
          void refresh();
        }}
      />
    );

  return (
    <main
      className="desk"
      onDragOver={(event) => {
        event.preventDefault();
        if (!busy && event.dataTransfer.types.includes("Files"))
          setDragging(true);
      }}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null))
          setDragging(false);
      }}
      onDrop={(event) => {
        event.preventDefault();
        setDragging(false);
        const files = event.dataTransfer.files;
        if (files.length !== 1) setMessage("Drop one PDF at a time.");
        else void open(files[0]);
      }}
    >
      <input
        hidden
        ref={chooser}
        type="file"
        accept=".pdf,application/pdf"
        aria-label="Choose a PDF"
        onChange={(event) => {
          void open(event.target.files?.[0]);
          event.target.value = "";
        }}
      />
      <Desk
        documents={documents}
        open={setCurrent}
        busy={busy}
        choose={() => chooser.current?.click()}
      />
      {message && (
        <div className="notice" role="alert">
          {message}
          <button onClick={refresh}>Refresh desk</button>
        </div>
      )}
      {dragging && (
        <div className="drop">
          <span className="glass">Drop to read directly</span>
        </div>
      )}
    </main>
  );
}
