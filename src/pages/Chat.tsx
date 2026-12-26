import { useEffect, useRef, useState } from "react";
import type { FormEvent } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";

import { sendChat, sarvamError } from "../services/sarvam";
import type {
  ChatMessage,
  ConversationRecord,
  SarvamPreferences,
  ReadingContext,
} from "../types";

interface ChatProps {
  readingContext: ReadingContext | null;
  conversations: ConversationRecord[];
  activeConversationId: string | null;
  onSelectConversation: (conversationId: string | null) => void;
  onSaveConversation: (conversation: ConversationRecord) => void;
  onDeleteConversation: (conversationId: string) => void;
  settings: SarvamPreferences;
  connected: boolean;
  onOpenSettings: () => void;
}

function createId(): string {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 9)}`;
}

function deriveTitle(text: string): string {
  const singleLine = text.replace(/\s+/g, " ").trim();
  return singleLine.length > 58
    ? `${singleLine.slice(0, 58)}…`
    : singleLine || "New conversation";
}

function formatConversationTime(timestamp: number): string {
  return new Date(timestamp).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export default function Chat({
  readingContext,
  conversations,
  activeConversationId,
  onSelectConversation,
  onSaveConversation,
  onDeleteConversation,
  settings,
  connected,
  onOpenSettings,
}: ChatProps) {
  const [input, setInput] = useState("");
  const [isSending, setIsSending] = useState(false);
  const [error, setError] = useState("");
  const [useBookContext, setUseBookContext] = useState(false);
  const messagesRef = useRef<HTMLDivElement>(null);

  const activeConversation =
    conversations.find(
      (conversation) => conversation.id === activeConversationId,
    ) ?? null;

  useEffect(() => {
    const element = messagesRef.current;
    if (element) element.scrollTop = element.scrollHeight;
  }, [activeConversation?.messages, isSending]);

  useEffect(() => {
    setError("");
  }, [activeConversationId]);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();

    const text = input.trim();
    if (!text || isSending || !connected) return;

    const context = useBookContext ? readingContext : null;
    const baseConversation: ConversationRecord = activeConversation ?? {
      id: createId(),
      title: deriveTitle(text),
      bookId: context?.bookId,
      bookTitle: context?.bookTitle,
      updatedAt: Date.now(),
      messages: [],
    };

    const userMessage: ChatMessage = {
      id: createId(),
      role: "user",
      content: text,
    };
    const messagesWithUser = [...baseConversation.messages, userMessage];
    const conversationWithUser: ConversationRecord = {
      ...baseConversation,
      bookId: context?.bookId ?? baseConversation.bookId,
      bookTitle: context?.bookTitle ?? baseConversation.bookTitle,
      updatedAt: Date.now(),
      messages: messagesWithUser,
    };

    setError("");
    setIsSending(true);

    try {
      const answer = await sendChat(messagesWithUser, settings, context);
      setInput("");
      const assistantMessage: ChatMessage = {
        id: createId(),
        role: "assistant",
        content: answer,
      };

      onSaveConversation({
        ...conversationWithUser,
        updatedAt: Date.now(),
        messages: [...messagesWithUser, assistantMessage],
      });
    } catch (sendError) {
      setError(sarvamError(sendError));
    } finally {
      setIsSending(false);
    }
  }

  function startNewConversation() {
    onSelectConversation(null);
    setError("");
    setInput("");
  }

  const contextSummary = readingContext
    ? `${readingContext.bookTitle} · ${readingContext.chapterTitle}${
        readingContext.selectedText ? " · selected passage" : ""
      }`
    : "Open a book in Reader to attach actual chapter context.";

  return (
    <div className="chat-layout">
      <aside className="conversation-sidebar">
        <div className="conversation-sidebar-header">
          <span className="section-label">Conversations</span>
          <button
            type="button"
            className="button-secondary button-small"
            disabled={isSending}
            onClick={startNewConversation}
          >
            New chat
          </button>
        </div>

        <div className="conversation-list">
          {conversations.length === 0 ? (
            <p className="conversation-empty">No conversations yet.</p>
          ) : (
            conversations.map((conversation) => (
              <div
                key={conversation.id}
                className={`conversation-item${conversation.id === activeConversationId ? " conversation-item-active" : ""}`}
              >
                <button
                  type="button"
                  className="conversation-open"
                  disabled={isSending}
                  onClick={() => onSelectConversation(conversation.id)}
                >
                  <span className="conversation-title">
                    {conversation.title}
                  </span>
                  {conversation.bookTitle && (
                    <span className="conversation-book">
                      {conversation.bookTitle}
                    </span>
                  )}
                  <span className="conversation-meta">
                    {formatConversationTime(conversation.updatedAt)}
                  </span>
                </button>
                <button
                  type="button"
                  className="conversation-delete"
                  disabled={isSending}
                  aria-label={`Delete conversation ${conversation.title}`}
                  title="Delete conversation"
                  onClick={() => onDeleteConversation(conversation.id)}
                >
                  ×
                </button>
              </div>
            ))
          )}
        </div>
      </aside>

      <section className="chat-main">
        <header className="chat-header">
          <div className="chat-header-title">
            <h1 className="page-title">Chat</h1>
            <span className="page-description">
              Sarvam AI receives your message and up to 19 previous messages
              when you send.
            </span>
          </div>

          <button
            className="button-secondary button-small"
            onClick={onOpenSettings}
            disabled={isSending}
          >
            {connected ? "Settings" : "Connect Sarvam AI"}
          </button>
        </header>

        <div className="chat-messages" ref={messagesRef}>
          {!activeConversation || activeConversation.messages.length === 0
            ? !isSending && (
                <div className="chat-empty">
                  <strong>Ask about what you are reading</strong>
                  <p>
                    {connected
                      ? "Share a chapter excerpt and your selection by turning on reading context below."
                      : "Connect Sarvam AI in Settings to send a message. Saved chats are available offline."}
                  </p>
                </div>
              )
            : activeConversation.messages.map((message) => (
                <div
                  key={message.id}
                  className={`chat-message chat-message-${message.role}`}
                >
                  <div className="chat-role">
                    {message.role === "user" ? "You" : "Grace"}
                  </div>
                  {message.role === "assistant" ? (
                    <div className="chat-markdown">
                      <ReactMarkdown
                        remarkPlugins={[remarkGfm]}
                        disallowedElements={["img"]}
                      >
                        {message.content}
                      </ReactMarkdown>
                    </div>
                  ) : (
                    <p className="chat-plain">{message.content}</p>
                  )}
                </div>
              ))}

          {isSending && (
            <>
              <div className="chat-message chat-message-user">
                <div className="chat-role">You</div>
                <p className="chat-plain">{input}</p>
              </div>
              <div className="chat-message chat-message-assistant">
                <div className="chat-role">Grace</div>
                <p className="chat-plain chat-thinking">Waiting for Sarvam…</p>
              </div>
            </>
          )}
        </div>

        {error && (
          <div className="notice notice-error chat-notice" role="alert">
            <span>{error}</span>
            <button
              type="button"
              className="text-button"
              onClick={() => setError("")}
            >
              Dismiss
            </button>
          </div>
        )}

        <div className="chat-context-bar">
          <label className="check-row">
            <input
              type="checkbox"
              checked={useBookContext}
              disabled={!connected || !readingContext || isSending}
              onChange={(event) => setUseBookContext(event.target.checked)}
            />
            Share reading context
          </label>
          <span
            className={`chat-context-summary${readingContext ? "" : " muted"}`}
            title={
              readingContext?.selectedText ||
              readingContext?.chapterText ||
              contextSummary
            }
          >
            {contextSummary}
          </span>
        </div>

        <form
          className="chat-form"
          onSubmit={(event) => void handleSubmit(event)}
        >
          <label className="sr-only" htmlFor="chat-input">
            Message Grace
          </label>
          <textarea
            id="chat-input"
            className="chat-input"
            value={input}
            onChange={(event) => setInput(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.shiftKey) {
                event.preventDefault();
                event.currentTarget.form?.requestSubmit();
              }
            }}
            placeholder="Ask about the book or your reading…"
            rows={2}
            disabled={isSending || !connected}
          />
          <button
            type="submit"
            className="button-primary"
            disabled={isSending || !input.trim() || !connected}
          >
            {isSending ? "Sending…" : "Send"}
          </button>
        </form>
      </section>
    </div>
  );
}
