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
