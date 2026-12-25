import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { useEffect, useRef, useState } from "react";
import type {
  FormEvent,
  PointerEvent as ReactPointerEvent,
} from "react";

import { invoke } from "@tauri-apps/api/core";

import {
  currentMonitor,
  getCurrentWindow,
} from "@tauri-apps/api/window";

import { WebviewWindow } from "@tauri-apps/api/webviewWindow";

import "./App.css";

// The exact model name from `ollama list`.
const OLLAMA_MODEL = "qwen3.5:4b";

// Structure of each message sent to Ollama.
type ChatMessage = {
  role: "user" | "assistant";
  content: string;
};


// ==================================================
// CHAT WINDOW
// ==================================================

function ChatWindow() {
  const [message, setMessage] = useState("");

  const [reply, setReply] = useState(
    "Hello! I'm here. What would you like to read today?"
  );

  // Stores the conversation history.
  const [messages, setMessages] = useState<ChatMessage[]>([]);

  // Prevents multiple requests at the same time.
  const [isSending, setIsSending] = useState(false);

  // Stores any connection or model errors.
  const [error, setError] = useState("");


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
      // Call the Rust command.
      // Rust sends the conversation to the local Ollama server.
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

      // Show only the latest response.
      setReply(answer);

      // Clear the input after a successful response.
      setMessage("");

    } catch (error) {
      console.error("Ollama error:", error);

      setReply("I couldn't get a response from Ollama.");
      setError(String(error));

    } finally {
      // Allow another message to be sent.
      setIsSending(false);
    }
  }


  return (
    <main className="chat-window">

      {/* Header used to move the chat window. */}
      <header className="chat-header">

        <div
          className="chat-drag-handle"
          data-tauri-drag-region
        >
          GraceRead
        </div>

        <button
          className="chat-close"
          onClick={() => void getCurrentWindow().close()}
          aria-label="Close chat"
        >
          ×
        </button>

      </header>


      {/* Response area. */}
      <section className="chat-response" aria-live="polite">

        <div className="response-text">
          <ReactMarkdown remarkPlugins={[remarkGfm]}>
            {reply}
          </ReactMarkdown>
        </div>

        {error && (
          <p className="chat-error">
            {error}
          </p>
        )}

      </section>


      {/* Input area, always below the response. */}
      <form className="chat-form" onSubmit={handleSend}>

        <input
          className="chat-input"
          type="text"
          value={message}
          onChange={(event) => setMessage(event.target.value)}
          placeholder={isSending ? "Thinking..." : "Write something..."}
          autoFocus
          disabled={isSending}
        />

        <button
          className="send-button"
          type="submit"
          disabled={isSending || !message.trim()}
          aria-label="Send message"
        >
          {isSending ? "…" : "↑"}
        </button>

      </form>

      <ResizeHandle />

    </main>
  );
}


// ==================================================
// CHARACTER WINDOW
// ==================================================

function CharacterWindow() {
  const [speech, setSpeech] = useState("");

  // Prevents multiple chat windows from opening simultaneously.
  const openingChat = useRef(false);

  // Stores the speech bubble's timeout.
  const speechTimer = useRef<number | null>(null);


  // Display a temporary speech bubble.
  function speak(text: string) {
    setSpeech(text);

    // Cancel the previous timeout, if one exists.
    if (speechTimer.current !== null) {
      window.clearTimeout(speechTimer.current);
    }

    // Hide the speech bubble after 2.5 seconds.
    speechTimer.current = window.setTimeout(() => {
      setSpeech("");
      speechTimer.current = null;
    }, 2500);
  }


  // Open the chat window beside the character.
  async function openChatWindow() {
    if (openingChat.current) return;

    openingChat.current = true;

    try {
      // Reuse the existing chat window if it is already open.
      const existing = await WebviewWindow.getByLabel("chat");

      if (existing) {
        await existing.setFocus();
        openingChat.current = false;
        return;
      }

      // Get the character's current screen position.
      const mainWindow = getCurrentWindow();

      const [physicalPosition, scaleFactor, monitor] =
        await Promise.all([
          mainWindow.outerPosition(),
          mainWindow.scaleFactor(),
          currentMonitor(),
        ]);

      // Convert the character's position to logical coordinates.
      const characterPosition =
        physicalPosition.toLogical(scaleFactor);

      const chatWidth = 440;
      const chatHeight = 380;

      // Initially position the chat window to the right.
      let x = characterPosition.x + 252;
      let y = characterPosition.y;

      // Keep the chat window inside the monitor's usable area.
      if (monitor) {
        const areaPosition =
          monitor.workArea.position.toLogical(monitor.scaleFactor);

        const areaSize =
          monitor.workArea.size.toLogical(monitor.scaleFactor);

        const minX = areaPosition.x + 8;
        const maxX =
          areaPosition.x + areaSize.width - chatWidth - 8;

        const minY = areaPosition.y + 8;
        const maxY =
          areaPosition.y + areaSize.height - chatHeight - 8;

        // Move it to the left if there isn't enough room on the right.
        if (x > maxX) {
          x = characterPosition.x - chatWidth - 12;
        }

        // Keep the position within the monitor boundaries.
        x = Math.max(minX, Math.min(x, Math.max(minX, maxX)));
        y = Math.max(minY, Math.min(y, Math.max(minY, maxY)));
      }

      // Create one native window for both response and input.
      const chatWindow = new WebviewWindow("chat", {
        url: "/?window=chat",
        title: "GraceRead",

        width: chatWidth,
        height: chatHeight,

        minWidth: 360,
        minHeight: 280,

        x,
        y,

        decorations: false,
        transparent: true,
        alwaysOnTop: true,
        skipTaskbar: true,
        resizable: true,
        shadow: false,
        focus: true,
      });

      // Reset the opening flag when the window is created.
      chatWindow.once("tauri://created", () => {
        openingChat.current = false;
      });

      // Also reset it if window creation fails.
      chatWindow.once("tauri://error", (event) => {
        openingChat.current = false;
        console.error("Could not create chat window:", event.payload);
      });

    } catch (error) {
      openingChat.current = false;
      console.error("Could not open chat:", error);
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
        speak("Let's have a chat!");
        void openChatWindow();
      }
    };

    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", handlePointerUp);
    window.addEventListener("pointercancel", handlePointerUp);
  }


  // Clear the timeout when the character window is closed.
  useEffect(() => {
    return () => {
      if (speechTimer.current !== null) {
        window.clearTimeout(speechTimer.current);
      }
    };
  }, []);


  return (
    <main className="pet-window">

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

    </main>
  );
}


// ==================================================
// RESIZE HANDLE FOR THE CHAT WINDOW
// ==================================================

function ResizeHandle() {
  return (
    <button
      className="resize-handle"
      aria-label="Resize chat window"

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
// SELECT WHICH WINDOW TO DISPLAY
// ==================================================

function App() {
  const windowType = new URLSearchParams(
    window.location.search
  ).get("window");

  // The chat window has its own interface.
  if (windowType === "chat") {
    return <ChatWindow />;
  }

  // Otherwise, show the character.
  return <CharacterWindow />;
}

export default App;
