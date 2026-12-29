//! T09 pure-Rust Voice Narration and Thinking Sessions foundation.
//!
//! This module deliberately excludes Tauri commands, OS audio device capture
//! (`cpal`/PipeWire), live HTTP execution and any live Sarvam calls. It owns
//! the deterministic session state machine, the capsule telemetry readout
//! model and the bounded Sarvam speech transport contract that T09 integration
//! will wire into the desktop shell.

mod session;
mod transport;

pub use session::{
    BeatCursor, CaptureToken, InterruptedPlayback, MAX_ID_BYTES, MAX_PLAYBACK_OFFSET_MS,
    MAX_TRANSCRIPT_TURNS, MAX_TURN_TEXT_BYTES, PlaybackPosition, PlaybackToken, TranscriptTurn,
    TurnSpeaker, VoiceError, VoiceFailure, VoiceSession, VoiceState, VoiceTelemetry,
};
pub use transport::{
    HttpMethod, MAX_HTTP_TIMEOUT_MS, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, MAX_STT_AUDIO_BYTES,
    MAX_STT_DURATION_MS, MAX_THINKING_CONTEXT_BYTES, MAX_THINKING_DURATION_MS,
    MAX_THINKING_QUERY_BYTES, MAX_THINKING_REQUEST_BYTES, MAX_THINKING_RESPONSE_BYTES,
    MAX_TRANSCRIPT_BYTES, MAX_TTS_AUDIO_BYTES, MAX_TTS_DURATION_MS, MAX_TTS_REQUEST_BYTES,
    MAX_TTS_TEXT_CHARS, RetryDirective, SARVAM_HOST, SpeechBody, SpeechEndpoint, SpeechError,
    SpeechReply, SpeechRequest, SttMode, SttPayload, ThinkingTurnPayload, TransportFailure,
    TtsPayload, decode_response, frame_stt, frame_thinking_turn, frame_tts, retry_directive,
    validate_endpoint_url,
};
