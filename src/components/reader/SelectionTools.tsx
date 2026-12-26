import type { Tool } from "../../services/readingSource";
import { useState } from "react";
import type { Passage } from "../../hooks/useReader";

interface Props {
  selection: Passage | null;
  open: (tool: Tool) => void;
  clear: () => void;
  save: (
    type: "highlight" | "note",
    passage: Passage,
    note?: string,
  ) => boolean;
}

export default function SelectionTools({
  selection,
  clear,
  save,
  open,
}: Props) {
  const [draft, setDraft] = useState<Passage | null>(null);
  const [note, setNote] = useState("");
  function close() {
    setDraft(null);
    setNote("");
    clear();
  }
  if (draft)
    return (
      <form
        className="reader-note-editor"
        onSubmit={(event) => {
          event.preventDefault();
          if (note.trim() && save("note", draft, note)) close();
        }}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            event.preventDefault();
            close();
          }
        }}
      >
        <blockquote>{draft.text}</blockquote>
        <textarea
          autoFocus
          rows={3}
          maxLength={4000}
          aria-label="New note"
          placeholder="Write a note…"
          value={note}
          onChange={(event) => setNote(event.target.value)}
        />
        <div className="annotation-actions">
          <button
            className="button-primary button-small"
            disabled={!note.trim()}
          >
            Save note
          </button>
          <button
            type="button"
            className="button-ghost button-small"
            onClick={close}
          >
            Cancel
          </button>
        </div>
      </form>
    );
  if (!selection) return null;
  return (
    <div
      className="reader-selection-bar"
      role="group"
      aria-label="Selected passage"
      onMouseDown={(event) => event.preventDefault()}
    >
      <button
        className="text-button"
        onClick={() => {
          if (save("highlight", selection)) close();
        }}
      >
        Highlight
      </button>
      <button className="text-button" onClick={() => setDraft(selection)}>
        Add note
      </button>
      {(["Ask", "Summary", "Translate"] as const).map((tool) => (
        <button key={tool} className="text-button" onClick={() => open(tool)}>
          {tool}
        </button>
      ))}
      <button className="text-button" onClick={close}>
        Clear
      </button>
    </div>
  );
}
