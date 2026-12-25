
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";

import { useEffect, useRef, useState } from "react";
import type {
  FormEvent,
  PointerEvent as ReactPointerEvent,
} from "react";

import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

import "./App.css";

// The exact model name from `ollama list`.
const OLLAMA_MODEL = "qwen3.5:4b";

// Structure of each message sent to Ollama.
type ChatMessage = {
  role: "user" | "assistant";
  content: string;
};

// ==================================================
// MAIN COMPANION WINDOW
// ==================================================

function CompanionWindow() {
  const [isChatVisible, setIsChatVisible] = useState(false);
  const [message, setMessage] = useState("");

  const [reply, setReply] = useState(
    "Hello! I'm here. What would you like to read today?"
  );

  // Stores the conversation history sent to Ollama.
  const [messages, setMessages] = useState<ChatMessage[]>([]);

  const [isSending, setIsSending] = useState(false);
  const [error, setError] = useState("");
  const [speech, setSpeech] = useState("");

  // References to the response area and input field.
  const responseViewportRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  // References to the response content and its visible area.
  const responseContentRef = useRef<HTMLDivElement>(null);

  // Tracks which page of the response is currently visible.
  const [pageIndex, setPageIndex] = useState(0);

  // Tracks how many pages the complete response requires.
  const [pageCount, setPageCount] = useState(1);

  // Stores the height of one visible response page.
  const [pageHeight, setPageHeight] = useState(98);

  // Stores the speech bubble's timeout.
  const speechTimer = useRef<number | null>(null);

  // When a new response arrives, start reading from its beginning.
// Calculate how many pages are needed for the response.
useEffect(() => {
  const viewport = responseViewportRef.current;
  const content = responseContentRef.current;

  if (!viewport || !content) return;

  function updatePagination() {
    const height = viewport!.clientHeight;

    if (height <= 0) return;

    const totalHeight = content!.scrollHeight;

    setPageHeight(height);
    setPageCount(Math.max(1, Math.ceil(totalHeight / height)));
    setPageIndex(0);
  }

  updatePagination();

  // Recalculate when the response or available space changes.
  const observer = new ResizeObserver(updatePagination);

  observer.observe(viewport);
  observer.observe(content);

  return () => observer.disconnect();
}, [reply]);

  // Display a temporary message from the minion.
  function speak(text: string) {
    setSpeech(text);

    // Cancel the previous timeout, if one exists.
    if (speechTimer.current !== null) {
      window.clearTimeout(speechTimer.current);
    }

    // Hide the message after 2.5 seconds.
    speechTimer.current = window.setTimeout(() => {
      setSpeech("");
      speechTimer.current = null;
    }, 2500);
  }

  // Send a message to the local Ollama model.
  async function handleSend(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();

    const text = message.trim();

    // Ignore empty messages and prevent duplicate requests.
    if (!text || isSending) return;

    // Add the user's message to the existing conversation.
    const nextMessages: ChatMessage[] = [
      ...messages,
      {
        role: "user",
        content: text,
      },
    ];

    setIsSending(true);
    setError("");
    setReply("Thinking...");

    try {
      // Call the existing Rust command.
      const answer = await invoke<string>("chat_with_ollama", {
        messages: nextMessages,
        model: OLLAMA_MODEL,
      });

      // Save both the user's message and the model's reply.
      setMessages([
        ...nextMessages,
        {
          role: "assistant",
          content: answer,
        },
      ]);

      // Display the latest response.
      setReply(answer);

      // Clear the input after a successful response.
      setMessage("");

    } catch (error) {
      console.error("Ollama error:", error);

      setReply("I couldn't get a response from Ollama.");
      setError(String(error));

    } finally {
      setIsSending(false);
    }
  }

  // Detect whether the character was clicked or dragged.
  function handlePointerDown(
    event: ReactPointerEvent<HTMLDivElement>
  ) {
    // Only respond to the left mouse button.
    if (event.button !== 0) return;

    event.preventDefault();

    const startX = event.screenX;
    const startY = event.screenY;

    let dragging = false;

    // Check how far the pointer has moved.
    const handlePointerMove = (moveEvent: PointerEvent) => {
      const distance = Math.hypot(
        moveEvent.screenX - startX,
        moveEvent.screenY - startY
      );

      // Start native dragging after a small movement threshold.
      if (!dragging && distance > 7) {
        dragging = true;

        void getCurrentWindow()
          .startDragging()
          .catch(console.error);
      }
    };

    // Clean up event listeners and decide what happened.
    const handlePointerUp = () => {
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
      window.removeEventListener("pointercancel", handlePointerUp);

    if (dragging) {
      speak("Where are we going now?");
    } else {
      // Toggle the conversation when the minion is clicked.
      setIsChatVisible((visible) => {
        const nextVisible = !visible;
      
        if (nextVisible) {
          // Focus the input after the conversation appears.
          window.setTimeout(() => {
            inputRef.current?.focus();
          }, 100);
        }
      
        return nextVisible;
      });
    }
    };

    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);
    window.addEventListener("pointercancel", handlePointerUp);
  }

  // Clear the speech timeout when the window closes.
  useEffect(() => {
    return () => {
      if (speechTimer.current !== null) {
        window.clearTimeout(speechTimer.current);
      }
    };
  }, []);

  return (
    <main className="companion-window">

      {/* MINION: stays on the left. */}
      <section className="pet-panel">
        <div
          className="pet-zone"
          onPointerDown={handlePointerDown}
          onPointerEnter={() => setSpeech("Hey there!")}
          onPointerLeave={() => setSpeech("")}
          onContextMenu={(event) => event.preventDefault()}
        >
          <img
            src="/base.gif"
            alt="Reading companion"
            className="pet"
            draggable={false}
          />
        </div>

        {speech && (
          <div className="speech-bubble">
            {speech}
          </div>
        )}
      </section>
      
      {isChatVisible && (
      <section className="chat-panel">
      {/* CONVERSATION: sits beside the minion. */}
      <section className="chat-panel">

        {/* Close the entire companion window. */}
        <button
          className="window-close"
          onClick={() => void getCurrentWindow().close()}
          aria-label="Close GraceRead"
          title="Close"
        >
          ×
        </button>

        {/* Minion's response. */}
        <div className="response-block">

          <div className="response-label">
            {/* minion's comment */}
          </div>

          {/* Fixed-height response area without a scrollbar. */}
          <section
            className="response-viewport"
            ref={responseViewportRef}
            aria-live="polite"
            aria-label="Minion response"
          >
            <div
              className="response-text"
              ref={responseContentRef}
              style={{
                transform: `translateY(-${pageIndex * pageHeight}px)`,
              }}
            >
              <ReactMarkdown remarkPlugins={[remarkGfm]}>
                {reply}
              </ReactMarkdown>
            </div>
          </section>

    {/* Page navigation appears only when necessary. */}
    {pageCount > 1 && (
      <div className="response-navigation">
      
        <button
          type="button"
          onClick={() => setPageIndex((page) => Math.max(0, page - 1))}
          disabled={pageIndex === 0}
          aria-label="Previous response section"
        >
          ‹
        </button>
    
        <span className="response-page-count">
          {pageIndex + 1} / {pageCount}
        </span>
    
        <button
          type="button"
          onClick={() => setPageIndex((page) => Math.min(pageCount - 1, page + 1))}
          disabled={pageIndex >= pageCount - 1}
          aria-label="Next response section"
        >
          ›
        </button>
    
      </div>
    )}
  
  {error && (
    <p className="chat-error">
      {error}
    </p>
  )}

</div>

        {/* Single-line input and small send control. */}
        <form className="chat-form" onSubmit={handleSend}>
          <input
            ref={inputRef}
            className="chat-input"
            type="text"
            value={message}
            onChange={(event) => setMessage(event.target.value)}
            placeholder={isSending ? "thinking..." : "my ask..."}
            autoFocus
            disabled={isSending}
          />

          <button
            className="send-button"
            type="submit"
            disabled={isSending || !message.trim()}
            aria-label="Send message"
          >
            send ↗
          </button>
        </form>

      </section>
      </section>
      )}

      <ResizeHandle />

    </main>
  );
}

// ==================================================
// RESIZE HANDLE
// ==================================================

function ResizeHandle() {
  return (
    <button
      className="resize-handle"
      aria-label="Resize GraceRead"
      onPointerDown={(event) => {
        event.preventDefault();
        event.stopPropagation();

        void getCurrentWindow()
          .startResizeDragging("SouthEast")
          .catch(console.error);
      }}
    />
  );
}

// ==================================================
// APP ENTRY POINT
// ==================================================

function App() {
  return <CompanionWindow />;
}

export default App;
