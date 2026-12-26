import { Channel, invoke } from "@tauri-apps/api/core";

type SpeechRequest =
  | { type: "dictate"; language: string; mode: "transcribe" | "codemix" }
  | {
      type: "speak";
      text: string;
      language: string;
      speaker: string;
      pace: number;
    };

type SpeechEvent =
  | { type: "listening" | "playing" | "done" }
  | { type: "partial" | "final" | "error"; text: string };

export function startVoice(
  id: string,
  request: SpeechRequest,
  onEvent: (event: SpeechEvent) => void,
) {
  const events = new Channel<SpeechEvent>();
  events.onmessage = onEvent;
  return invoke<void>("start_voice", { id, request, events });
}

export function controlVoice(
  id: string,
  action: "finish" | "pause" | "resume" | "cancel",
) {
  return invoke<void>("control_voice", { id, action });
}
