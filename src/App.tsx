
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

// Structure of each message sent to Sarvam.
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

  // Stores conversation history sent to Sarvam.
  const [messages, setMessages] = useState<ChatMessage[]>([]);

  const [isSending, setIsSending] = useState(false);
  const [error, setError] = useState("");
  const [speech, setSpeech] = useState("");

  const responseViewportRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const responseContentRef = useRef<HTMLDivElement>(null);

  const [pageIndex, setPageIndex] = useState(0);
  const [pageCount, setPageCount] = useState(1);
  const [pageHeight, setPageHeight] = useState(98);

  const speechTimer = useRef<number | null>(null);

  // Calculate response pagination.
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

    const observer = new ResizeObserver(updatePagination);

    observer.observe(viewport);
    observer.observe(content);

    return () => observer.disconnect();
  }, [reply]);

  // Display a temporary message from Minion.
  function speak(text: string) {
    setSpeech(text);

    if (speechTimer.current !== null) {
      window.clearTimeout(speechTimer.current);
    }

    speechTimer.current = window.setTimeout(() => {
      setSpeech("");
      speechTimer.current = null;
    }, 2500);
  }

  // Send a message to Sarvam 105B.
  async function handleSend(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();

    const text = message.trim();

    if (!text || isSending) return;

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
      // Call the Sarvam Rust command.
      const answer = await invoke<string>("chat_with_sarvam", {
        messages: nextMessages,
      });

      // Save the conversation.
      setMessages([
        ...nextMessages,
        {
          role: "assistant",
          content: answer,
        },
      ]);

      setReply(answer);
      setMessage("");

    } catch (error) {
      console.error("Sarvam error:", error);

      setReply("I couldn't get a response. Please try again.");
      setError(String(error));

    } finally {
      setIsSending(false);
    }
  }

  // Detect whether Minion was clicked or dragged.
  function handlePointerDown(
    event: ReactPointerEvent<HTMLDivElement>
  ) {
    if (event.button !== 0) return;

    event.preventDefault();

    const startX = event.screenX;
    const startY = event.screenY;

    let dragging = false;

    const handlePointerMove = (moveEvent: PointerEvent) => {
      const distance = Math.hypot(
        moveEvent.screenX - startX,
        moveEvent.screenY - startY
      );

      if (!dragging && distance > 7) {
        dragging = true;

        void getCurrentWindow()
          .startDragging()
          .catch(console.error);
      }
    };

    const handlePointerUp = () => {
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", handlePointerUp);
      window.removeEventListener("pointercancel", handlePointerUp);

      if (dragging) {
        speak("Where are we going now?");
      } else {
        setIsChatVisible((visible) => {
          const nextVisible = !visible;

          if (nextVisible) {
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

  // Clear speech timeout when the component unmounts.
  useEffect(() => {
    return () => {
      if (speechTimer.current !== null) {
        window.clearTimeout(speechTimer.current);
      }
    };
  }, []);

  return (
    <main className="companion-window">

      {/* MINION */}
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

          <button
            className="window-close"
            onClick={() => void getCurrentWindow().close()}
            aria-label="Close GraceRead"
            title="Close"
          >
            ×
          </button>

          {/* MINION'S RESPONSE */}
          <div className="response-block">

            <div className="response-label">
              {/* Minion's comment */}
            </div>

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

            {/* RESPONSE PAGE NAVIGATION */}
            {pageCount > 1 && (
              <div className="response-navigation">

                <button
                  type="button"
                  onClick={() =>
                    setPageIndex((page) => Math.max(0, page - 1))
                  }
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
                  onClick={() =>
                    setPageIndex((page) =>
                      Math.min(pageCount - 1, page + 1)
                    )
                  }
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

          {/* MESSAGE INPUT */}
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
