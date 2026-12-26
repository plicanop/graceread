import { invoke } from "@tauri-apps/api/core";
import type {
  ChatMessage,
  SarvamPreferences,
  SarvamReadingContextPayload,
} from "../types";

export function sarvamError(error: unknown): string {
  return typeof error === "string"
    ? error
    : "Could not contact the desktop app. Try again.";
}

// The key is entered in an OS dialog. Only status and results cross this bridge.
export const hasSavedKey = () => invoke<boolean>("sarvam_status");
export const connect = () => invoke<boolean>("sarvam_connect");
export const testConnection = () => invoke<void>("sarvam_test");
export const disconnect = () => invoke<void>("sarvam_disconnect");

export function sendChat(
  messages: ChatMessage[],
  settings: SarvamPreferences,
  context: SarvamReadingContextPayload | null,
) {
  return invoke<string>("sarvam_chat", {
    request: {
      messages: messages
        .slice(-20)
        .map(({ role, content }) => ({ role, content })),
      temperature: settings.chatTemperature,
      maxTokens: settings.chatMaxTokens,
      context: context && {
        bookTitle: context.bookTitle,
        chapterTitle: context.chapterTitle,
        chapterText: context.chapterText,
        selectedText: context.selectedText,
      },
    },
  });
}
