import { useEffect, useRef, useState } from "react";
import { controlVoice, startVoice } from "../services/speech";
import { sendChat, sarvamError } from "../services/sarvam";
import type {
  ChatMessage,
  ConversationRecord,
  ReadingContext,
  SarvamPreferences,
} from "../types";

type Phase =
  | "Connecting"
  | "Listening"
  | "Thinking"
  | "Preparing audio"
  | "Speaking";
type Turn = { phase: Phase; words: string };

export function useVoiceConversation(
  settings: SarvamPreferences,
  context: ReadingContext | null,
  save: (record: ConversationRecord) => void,
  error: (message: string) => void,
) {
  const [turn, setTurn] = useState<Turn | null>(null);
  const token = useRef<string | null>(null);
  const thread = useRef<ConversationRecord | null>(null);

  function invalidate() {
    const id = token.current;
    token.current = null;
    if (id) void controlVoice(id, "cancel").catch(() => {});
  }
  useEffect(() => () => invalidate(), []);

  function stop() {
    invalidate();
    setTurn(null);
  }
  function fail(id: string, reason: unknown) {
    if (token.current !== id) return;
    stop();
    error(sarvamError(reason));
  }

  // Each listening, thinking and playback step owns a fresh token. Late
  // events or responses from an interrupted step cannot advance the turn.
  function listen() {
    invalidate();
    const id = crypto.randomUUID();
    token.current = id;
    setTurn({ phase: "Connecting", words: "" });
    void startVoice(
      id,
      {
        type: "dictate",
        language: settings.sttLanguage,
        mode: settings.sttMode,
      },
      (event) => {
        if (token.current !== id) return;
        switch (event.type) {
          case "listening":
            setTurn({ phase: "Listening", words: "" });
            break;
          case "partial":
            setTurn({ phase: "Listening", words: event.text });
            break;
          case "final":
            if (event.text.trim()) void answer(event.text);
            break;
          case "done":
            stop();
            break;
          case "error":
            fail(id, event.text);
        }
      },
    ).catch((e) => fail(id, e));
  }

  async function answer(words: string) {
    invalidate();
    const id = crypto.randomUUID();
    token.current = id;
    setTurn({ phase: "Thinking", words });
    const current: ConversationRecord = thread.current ?? {
      id: crypto.randomUUID(),
      bookId: context?.bookId,
      bookTitle: context?.bookTitle,
      title: words.slice(0, 58),
      updatedAt: Date.now(),
      messages: [],
    };
    const messages: ChatMessage[] = [
      ...current.messages,
      { id: crypto.randomUUID(), role: "user", content: words },
    ];
    try {
      const text = await sendChat(
        messages,
        { ...settings, chatMaxTokens: Math.min(settings.chatMaxTokens, 350) },
        context,
      );
      if (token.current !== id) return;
      messages.push({
        id: crypto.randomUUID(),
        role: "assistant",
        content: text,
      });
      thread.current = { ...current, messages, updatedAt: Date.now() };
      save(thread.current);
      setTurn({ phase: "Preparing audio", words: "" });
      await startVoice(
        id,
        {
          type: "speak",
          text,
          language: settings.ttsLanguage,
          speaker: settings.ttsSpeaker,
          pace: settings.ttsPace,
        },
        (event) => {
          if (token.current !== id) return;
          if (event.type === "playing")
            setTurn({ phase: "Speaking", words: "" });
          if (event.type === "done") listen();
          if (event.type === "error") fail(id, event.text);
        },
      );
    } catch (e) {
      fail(id, e);
    }
  }

  function start(record: ConversationRecord | null) {
    if (token.current) return;
    error("");
    thread.current = record;
    listen();
  }
  return { turn, start, stop, interrupt: listen };
}
