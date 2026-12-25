import { invoke } from "@tauri-apps/api/core";

import type { OllamaOptions } from "../types";

export interface OllamaRequestMessage {
  role: "system" | "user" | "assistant";
  content: string;
}

export function formatOllamaError(error: unknown): string {
  if (typeof error === "string") return error;

  if (error instanceof Error) {
    return error.message;
  }

  try {
    return JSON.stringify(error);
  } catch {
    return "An unknown Ollama error occurred.";
  }
}

export async function listOllamaModels(): Promise<string[]> {
  return invoke<string[]>("list_ollama_models");
}

export async function chatWithOllama(
  messages: OllamaRequestMessage[],
  model: string,
  options: OllamaOptions,
): Promise<string> {
  return invoke<string>("chat_with_ollama", {
    messages,
    model,
    options,
  });
}
