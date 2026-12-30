import { invoke } from "@tauri-apps/api/core";

export type VoiceState =
  | "idle"
  | "narrating"
  | "listening"
  | "thinking"
  | "speaking"
  | "paused"
  | "error";

export type TurnSpeaker = "reader" | "graceRead";

export type BeatCursor = {
  edition_id: string;
  beat_id: string;
};

export type TranscriptTurn = {
  speaker: TurnSpeaker;
  text: string;
  cursor: BeatCursor;
  sequence: number;
};

export type PlaybackPosition = {
  beat_id: string;
  segment: number;
  offset_ms: number;
};

export type InterruptedPlayback = {
  cursor: BeatCursor;
  position: PlaybackPosition;
  from_state: VoiceState;
};

export type VoiceTelemetry = {
  state: VoiceState;
  cursor: BeatCursor | null;
  mic_amplitude: number;
  capture_active: boolean;
  active_spoken_beat_id: string | null;
  playback_position: PlaybackPosition | null;
  interrupted: InterruptedPlayback | null;
  partial_transcript: string | null;
  turns: TranscriptTurn[];
};

export type VoiceCommandError = {
  code: string;
  message: string;
};

export const SUPPORTED_VOICE_LANGUAGES = [
  { code: "en-IN", shortLabel: "EN", label: "English" },
  { code: "hi-IN", shortLabel: "HI", label: "Hindi" },
  { code: "gu-IN", shortLabel: "GU", label: "Gujarati" },
  { code: "ta-IN", shortLabel: "TA", label: "Tamil" },
  { code: "te-IN", shortLabel: "TE", label: "Telugu" },
  { code: "bn-IN", shortLabel: "BN", label: "Bengali" },
  { code: "mr-IN", shortLabel: "MR", label: "Marathi" },
  { code: "kn-IN", shortLabel: "KN", label: "Kannada" },
  { code: "ml-IN", shortLabel: "ML", label: "Malayalam" },
  { code: "pa-IN", shortLabel: "PA", label: "Punjabi" },
  { code: "od-IN", shortLabel: "OD", label: "Odia" },
] as const;

export type VoiceLanguageCode = (typeof SUPPORTED_VOICE_LANGUAGES)[number]["code"];

export type SynthesizedVoiceAudio = {
  audioBase64: string;
  mimeType: string;
  languageCode: string;
};

export const synthesizeVoiceAudio = (text: string, languageCode: string) =>
  invoke<SynthesizedVoiceAudio>("voice_synthesize_beat", { text, languageCode });

export const getVoiceState = () =>
  invoke<VoiceTelemetry>("voice_get_state");

export const startVoiceNarration = (editionId: string, beatId: string) =>
  invoke<VoiceTelemetry>("voice_start_narration", { editionId, beatId });

export const bargeInVoice = (editionId: string, beatId: string) =>
  invoke<VoiceTelemetry>("voice_barge_in", { editionId, beatId });

export const setVoiceAmplitude = (level: number) =>
  invoke<VoiceTelemetry>("voice_set_amplitude", { level });

export const stopVoice = () => invoke<VoiceTelemetry>("voice_stop");

export const BROWSER_VOICE_FALLBACK_NOTE =
  "Browser voice fallback (English) · 11-language Sarvam Bulbul v3 runs in the Linux AppImage";

const BROWSER_SPEECH_UNAVAILABLE =
  "Browser speech is unavailable in this browser. 11-language Sarvam Bulbul v3 runs in the Linux AppImage.";
const BROWSER_NO_VOICES =
  "No browser voices are available on this system. 11-language Sarvam Bulbul v3 runs in the Linux AppImage.";

export type BrowserNarrationHandlers = {
  onStart: (fallback: boolean) => void;
  onEnd: () => void;
  onError: (message: string) => void;
};

export type BrowserNarrationOutcome =
  | { ok: true; fallback: boolean }
  | { ok: false; message: string };

let browserVoicesPreloaded = false;
let activeUtterance: SpeechSynthesisUtterance | null = null;
let activeHandlers: BrowserNarrationHandlers | null = null;

function browserSpeechSynthesis(): SpeechSynthesis | null {
  if (typeof window === "undefined") return null;
  try {
    return window.speechSynthesis ?? null;
  } catch {
    return null;
  }
}

function browserUtteranceConstructor(): typeof SpeechSynthesisUtterance | null {
  try {
    if (typeof window !== "undefined" && "SpeechSynthesisUtterance" in window) {
      const fromWindow = (window as unknown as { SpeechSynthesisUtterance?: typeof SpeechSynthesisUtterance }).SpeechSynthesisUtterance;
      if (typeof fromWindow === "function") return fromWindow;
    }
    return typeof SpeechSynthesisUtterance === "function" ? SpeechSynthesisUtterance : null;
  } catch {
    return null;
  }
}

function normalizeLanguageTag(value: string): string {
  return (value || "").trim().toLowerCase().replace(/_/g, "-");
}

function baseLanguage(value: string): string {
  const base = normalizeLanguageTag(value).split("-")[0] ?? "";
  return base === "od" ? "or" : base;
}

function pickBrowserVoice(
  voices: SpeechSynthesisVoice[],
  languageCode: string,
): { voice: SpeechSynthesisVoice | null; fallback: boolean } {
  const target = normalizeLanguageTag(languageCode);
  const targetBase = baseLanguage(target);
  const usable = voices.filter((voice): voice is SpeechSynthesisVoice => !!voice && typeof voice.lang === "string");
  let voice = usable.find((item) => normalizeLanguageTag(item.lang) === target);
  if (!voice) {
    const sameLanguage = usable.filter((item) => baseLanguage(item.lang) === targetBase);
    voice = sameLanguage.find((item) => item.default) ?? sameLanguage.find((item) => item.localService) ?? sameLanguage[0];
  }
  if (!voice) {
    if (targetBase !== "en") {
      const english = usable.filter((item) => baseLanguage(item.lang) === "en");
      voice = english.find((item) => normalizeLanguageTag(item.lang) === "en-in")
        ?? english.find((item) => normalizeLanguageTag(item.lang) === "en-gb")
        ?? english.find((item) => normalizeLanguageTag(item.lang) === "en-us")
        ?? english.find((item) => item.default)
        ?? english.find((item) => item.localService)
        ?? english[0]
        ?? usable.find((item) => item.default)
        ?? usable[0];
    } else {
      voice = usable.find((item) => item.default) ?? usable[0];
    }
  }
  if (!voice) return { voice: null, fallback: false };
  const selectedBase = baseLanguage(voice.lang);
  return { voice, fallback: targetBase !== "en" && selectedBase !== targetBase };
}

function detachUtterance(utterance: SpeechSynthesisUtterance): void {
  utterance.onstart = null;
  utterance.onend = null;
  utterance.onerror = null;
}

function browserSpeechErrorMessage(event: SpeechSynthesisErrorEvent): string {
  switch (event.error) {
    case "not-allowed":
      return "The browser blocked speech playback. Click Narrate again to allow audio.";
    case "language-unavailable":
    case "voice-unavailable":
      return "No matching browser voice is available on this system. 11-language Sarvam Bulbul v3 runs in the Linux AppImage.";
    case "synthesis-unavailable":
    case "synthesis-failed":
      return "Browser speech synthesis failed on this system. 11-language Sarvam Bulbul v3 runs in the Linux AppImage.";
    default:
      return "Browser speech could not play on this system. 11-language Sarvam Bulbul v3 runs in the Linux AppImage.";
  }
}

export function preloadBrowserSpeechVoices(): void {
  const synth = browserSpeechSynthesis();
  if (!synth) return;
  const load = () => {
    try {
      synth.getVoices();
    } catch {
      // Voice enumeration is best effort across browser engines.
    }
  };
  load();
  if (browserVoicesPreloaded) return;
  browserVoicesPreloaded = true;
  try {
    if (typeof synth.addEventListener === "function") synth.addEventListener("voiceschanged", load);
    else synth.onvoiceschanged = load;
  } catch {
    // Some minimal speech implementations do not expose events.
  }
}

export function speakBrowserNarration(
  text: string,
  languageCode: string,
  handlers: BrowserNarrationHandlers,
): BrowserNarrationOutcome {
  const synth = browserSpeechSynthesis();
  const Utterance = browserUtteranceConstructor();
  if (!synth || !Utterance) {
    return { ok: false, message: BROWSER_SPEECH_UNAVAILABLE };
  }
  const content = text.trim();
  if (!content) return { ok: false, message: "There is no text to narrate for this beat." };
  let voices: SpeechSynthesisVoice[] = [];
  try {
    voices = synth.getVoices() ?? [];
  } catch {
    voices = [];
  }
  if (!voices.length) return { ok: false, message: BROWSER_NO_VOICES };
  const { voice, fallback } = pickBrowserVoice(voices, languageCode);
  cancelBrowserNarration();
  const utterance = new Utterance(content);
  utterance.lang = voice?.lang || languageCode || "en-IN";
  if (voice) utterance.voice = voice;
  activeUtterance = utterance;
  activeHandlers = handlers;
  utterance.onstart = () => {
    if (activeUtterance !== utterance) return;
    activeHandlers?.onStart(fallback);
  };
  utterance.onend = () => {
    if (activeUtterance !== utterance) return;
    activeUtterance = null;
    const done = activeHandlers;
    activeHandlers = null;
    detachUtterance(utterance);
    done?.onEnd();
  };
  utterance.onerror = (event) => {
    if (activeUtterance !== utterance) return;
    activeUtterance = null;
    const failed = activeHandlers;
    activeHandlers = null;
    detachUtterance(utterance);
    failed?.onError(browserSpeechErrorMessage(event));
  };
  try {
    synth.speak(utterance);
  } catch {
    activeUtterance = null;
    activeHandlers = null;
    detachUtterance(utterance);
    return { ok: false, message: BROWSER_SPEECH_UNAVAILABLE };
  }
  return { ok: true, fallback };
}

export function pauseBrowserNarration(): void {
  const synth = browserSpeechSynthesis();
  if (!synth) return;
  try {
    synth.pause();
  } catch {
    // Ignore hosts that reject pause before speech starts.
  }
}

export function resumeBrowserNarration(): void {
  const synth = browserSpeechSynthesis();
  if (!synth) return;
  try {
    synth.resume();
  } catch {
    // Ignore hosts that reject resume when nothing is paused.
  }
}

export function cancelBrowserNarration(): void {
  const synth = browserSpeechSynthesis();
  const utterance = activeUtterance;
  activeUtterance = null;
  activeHandlers = null;
  if (utterance) detachUtterance(utterance);
  if (!synth) return;
  try {
    if (utterance || synth.speaking || synth.pending || synth.paused) synth.cancel();
  } catch {
    // Cancellation is best effort on minimal speech implementations.
  }
}
