import { removeMemories } from "./services/memory";
import { useCallback, useEffect, useMemo, useState } from "react";

import Sidebar from "./components/Sidebar";
import Chat from "./pages/Chat";
import Library from "./pages/Library";
import Reader from "./pages/Reader";
import Settings from "./pages/Settings";
import {
  deleteBook,
  importEpubFile,
  listBooks,
  updateBookProgress,
} from "./services/library";
import { Setup } from "./components/SarvamConnection";
import { useSarvamConnection } from "./hooks/useSarvamConnection";
import {
  loadConversations,
  loadLastBookId,
  loadSarvamPreferences,
  loadReaderPreferences,
  saveConversations,
  saveLastBookId,
  saveSarvamPreferences,
  saveReaderPreferences,
} from "./services/storage";
import type {
  BookMeta,
  BookProgress,
  ConversationRecord,
  SarvamPreferences,
  PageId,
  ReaderPreferences,
  ReadingContext,
} from "./types";

import "./App.css";

function sortBooks(books: BookMeta[]): BookMeta[] {
  return [...books].sort(
    (a, b) => (b.lastOpenedAt ?? b.addedAt) - (a.lastOpenedAt ?? a.addedAt),
  );
}

export default function App() {
  const [activePage, setActivePage] = useState<PageId>("reader");
  const [books, setBooks] = useState<BookMeta[]>([]);
  const [libraryLoading, setLibraryLoading] = useState(true);
  const [libraryError, setLibraryError] = useState("");
  const [activeBookId, setActiveBookId] = useState<string | null>(null);
  const [readerPreferences, setReaderPreferences] = useState<ReaderPreferences>(
    loadReaderPreferences,
  );
  const [readingContext, setReadingContext] = useState<ReadingContext | null>(
    null,
  );
  const connection = useSarvamConnection();
  const [settings, setSettings] = useState<SarvamPreferences>(
    loadSarvamPreferences,
  );
  const [conversations, setConversations] =
    useState<ConversationRecord[]>(loadConversations);
  const [activeConversationId, setActiveConversationId] = useState<
    string | null
  >(null);

  useEffect(() => {
    let cancelled = false;

    listBooks()
      .then((loadedBooks) => {
        if (cancelled) return;

        setBooks(loadedBooks);
        setLibraryLoading(false);

        const lastBookId = loadLastBookId();
        const initialBook =
          loadedBooks.find((book) => book.id === lastBookId) ??
          loadedBooks[0] ??
          null;

        setActiveBookId((current) => current ?? initialBook?.id ?? null);
        if (!lastBookId && initialBook) {
          saveLastBookId(initialBook.id);
        }
      })
      .catch((error) => {
        if (cancelled) return;
        console.error("Could not load library:", error);
        setLibraryError(
          error instanceof Error
            ? error.message
            : "Could not load the local library.",
        );
        setLibraryLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    saveReaderPreferences(readerPreferences);
  }, [readerPreferences]);

  useEffect(() => {
    saveSarvamPreferences(settings);
  }, [settings]);

  useEffect(() => {
    saveConversations(conversations);
  }, [conversations]);

  const activeBook = useMemo(
    () => books.find((book) => book.id === activeBookId) ?? null,
    [books, activeBookId],
  );

  useEffect(() => {
    // Keep the last reading context across page switches so Chat can use it,
    // but never show context from a book that is no longer open.
    setReadingContext((current) =>
      current && current.bookId !== activeBookId ? null : current,
    );
  }, [activeBookId]);

  useEffect(() => {
    document.title = activeBook
      ? `${activeBook.title} — GraceRead`
      : "GraceRead";
  }, [activeBook]);

  const openBook = useCallback((bookId: string) => {
    setActiveBookId(bookId);
    saveLastBookId(bookId);
    setActivePage("reader");
  }, []);

  async function handleImportFile(file: File) {
    const meta = await importEpubFile(file);
    setBooks((current) => {
      const exists = current.some((book) => book.id === meta.id);
      const next = exists
        ? current.map((book) => (book.id === meta.id ? meta : book))
        : [meta, ...current];
      return sortBooks(next);
    });
    setLibraryError("");
    openBook(meta.id);
  }

  async function handleDeleteBook(bookId: string) {
    await deleteBook(bookId);
    removeMemories(bookId);
    setBooks((current) => current.filter((book) => book.id !== bookId));

    if (activeBookId === bookId) {
      setActiveBookId(null);
      setReadingContext(null);
      saveLastBookId(null);
    }
  }

  const handleProgress = useCallback(
    async (bookId: string, progress: BookProgress) => {
      try {
        const updated = await updateBookProgress(bookId, progress);
        if (!updated) return;
        setBooks((current) =>
          current.map((book) => (book.id === bookId ? updated : book)),
        );
      } catch (error) {
        console.error("Could not save reading progress:", error);
      }
    },
    [],
  );

  const handleSaveConversation = useCallback(
    (conversation: ConversationRecord) => {
      setConversations((current) => {
        const exists = current.some((item) => item.id === conversation.id);
        const next = exists
          ? current.map((item) =>
              item.id === conversation.id ? conversation : item,
            )
          : [conversation, ...current];
        return next.sort((a, b) => b.updatedAt - a.updatedAt).slice(0, 30);
      });
      setActiveConversationId(conversation.id);
    },
    [],
  );

  const handleDeleteConversation = useCallback((conversationId: string) => {
    setConversations((current) =>
      current.filter((item) => item.id !== conversationId),
    );
    setActiveConversationId((current) =>
      current === conversationId ? null : current,
    );
  }, []);

  if (connection.setup) return <Setup connection={connection} />;

  return (
    <div className="app-shell">
      <Sidebar activePage={activePage} onNavigate={setActivePage} />

      <main
        className={`workspace${
          activePage === "reader" ? " workspace-reader" : ""
        }${activePage === "chat" ? " workspace-chat" : ""}`}
      >
        {activePage === "library" && (
          <Library
            settings={settings}
            connected={connection.saved}
            books={books}
            loading={libraryLoading}
            loadError={libraryError}
            activeBookId={activeBookId}
            onImportFile={handleImportFile}
            onOpenBook={openBook}
            onDeleteBook={handleDeleteBook}
          />
        )}

        {activePage === "reader" && (
          <Reader
            book={activeBook}
            companion={{
              settings,
              update: setSettings,
              connected: connection.saved,
              saveConversation: handleSaveConversation,
            }}
            preferences={readerPreferences}
            onPreferencesChange={setReaderPreferences}
            onOpenLibrary={() => setActivePage("library")}
            onContextChange={setReadingContext}
            onProgress={handleProgress}
          />
        )}

        {activePage === "chat" && (
          <Chat
            readingContext={readingContext}
            conversations={conversations}
            activeConversationId={activeConversationId}
            onSelectConversation={setActiveConversationId}
            onSaveConversation={handleSaveConversation}
            onDeleteConversation={handleDeleteConversation}
            settings={settings}
            connected={connection.saved}
            onOpenSettings={() => setActivePage("settings")}
          />
        )}

        {activePage === "settings" && (
          <Settings
            connection={connection}
            settings={settings}
            onSettingsChange={setSettings}
          />
        )}
      </main>
    </div>
  );
}
