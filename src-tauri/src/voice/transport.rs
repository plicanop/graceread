//! Bounded Sarvam speech transport contract.
//!
//! Pure framing and validation only: no sockets, no HTTP client execution,
//! no retries and no provider payload echoing. All Sarvam speech endpoints
//! are charged turns, so every framed request carries a single-attempt policy
//! and every error is a fixed, redacted message.

use base64::prelude::*;
use serde_json::{Value, json};
use std::fmt;

pub const SARVAM_HOST: &str = "api.sarvam.ai";
pub const MAX_HTTP_TIMEOUT_MS: u32 = 60_000;
pub const MAX_REQUEST_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_STT_AUDIO_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_STT_DURATION_MS: u32 = 120_000;
pub const MAX_TTS_TEXT_CHARS: usize = 2000;
pub const MAX_TTS_AUDIO_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TTS_DURATION_MS: u32 = 80_000;
pub const MAX_TTS_REQUEST_BYTES: usize = 64 * 1024;
pub const MAX_THINKING_QUERY_BYTES: usize = 4096;
pub const MAX_THINKING_CONTEXT_BYTES: usize = 32 * 1024;
pub const MAX_THINKING_REQUEST_BYTES: usize = 48 * 1024;
pub const MAX_THINKING_DURATION_MS: u32 = 60_000;
pub const MAX_THINKING_RESPONSE_BYTES: usize = 16 * 1024;
pub const MAX_TRANSCRIPT_BYTES: usize = 16 * 1024;

const TTS_SAMPLE_RATE: u32 = 24_000;
const MAX_SPEAKER_BYTES: usize = 80;
const MAX_ID_BYTES: usize = 256;
const MAX_OUTPUT_TOKENS: u32 = 2048;

const SUPPORTED_LANGUAGES: &[&str] = &[
    "en-IN", "hi-IN", "bn-IN", "gu-IN", "kn-IN", "ml-IN", "mr-IN", "od-IN", "or-IN", "pa-IN",
    "ta-IN", "te-IN", "ur-IN", "ne-IN", "kok-IN", "ks-IN", "sd-IN", "sa-IN", "sat-IN", "mni-IN",
    "brx-IN", "mai-IN", "doi-IN", "as-IN",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeechEndpoint {
    SpeechToText,
    TextToSpeech,
    ThinkingTurn,
}

impl SpeechEndpoint {
    pub fn path(self) -> &'static str {
        match self {
            Self::SpeechToText => "speech-to-text",
            Self::TextToSpeech => "text-to-speech",
            Self::ThinkingTurn => "v2/chat/completions",
        }
    }

    pub fn url(self) -> &'static str {
        match self {
            Self::SpeechToText => "https://api.sarvam.ai/speech-to-text",
            Self::TextToSpeech => "https://api.sarvam.ai/text-to-speech",
            Self::ThinkingTurn => "https://api.sarvam.ai/v2/chat/completions",
        }
    }

    pub fn is_charged(self) -> bool {
        match self {
            Self::SpeechToText | Self::TextToSpeech | Self::ThinkingTurn => true,
        }
    }
}

pub fn validate_endpoint_url(endpoint: SpeechEndpoint, url: &str) -> Result<(), SpeechError> {
    let parsed = reqwest::Url::parse(url).map_err(|_| SpeechError::InvalidEndpoint)?;
    let expected_path = format!("/{}", endpoint.path());
    if parsed.scheme() != "https"
        || parsed.host_str() != Some(SARVAM_HOST)
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some_and(|port| port != 443)
        || parsed.path() != expected_path
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(SpeechError::InvalidEndpoint);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeechError {
    InvalidEndpoint,
    InvalidRequest,
    PayloadTooLarge,
    DurationExceeded,
    UnsupportedLanguage,
    InvalidVoice,
    InvalidPace,
    Unauthorized,
    Forbidden,
    CreditsExhausted,
    RateLimited,
    Timeout,
    Unavailable,
    InvalidResponse,
}

impl SpeechError {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidEndpoint => "invalid_endpoint",
            Self::InvalidRequest => "invalid_request",
            Self::PayloadTooLarge => "payload_too_large",
            Self::DurationExceeded => "duration_exceeded",
            Self::UnsupportedLanguage => "unsupported_language",
            Self::InvalidVoice => "invalid_voice",
            Self::InvalidPace => "invalid_pace",
            Self::Unauthorized => "unauthorized",
            Self::Forbidden => "forbidden",
            Self::CreditsExhausted => "credits_exhausted",
            Self::RateLimited => "rate_limited",
            Self::Timeout => "timeout",
            Self::Unavailable => "unavailable",
            Self::InvalidResponse => "invalid_response",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidEndpoint => "The speech endpoint is not allowed.",
            Self::InvalidRequest => "The speech request is invalid.",
            Self::PayloadTooLarge => "The speech payload exceeds the allowed size.",
            Self::DurationExceeded => "The speech duration exceeds the allowed limit.",
            Self::UnsupportedLanguage => "Choose a supported speech language.",
            Self::InvalidVoice => "Choose a supported voice.",
            Self::InvalidPace => "Choose a supported speaking speed.",
            Self::Unauthorized => "Sarvam rejected the API key.",
            Self::Forbidden => "Sarvam denied this speech request.",
            Self::CreditsExhausted => "Sarvam credits are exhausted.",
            Self::RateLimited => "Sarvam is throttling speech requests. Try again later.",
            Self::Timeout => "Sarvam speech timed out. Try again.",
            Self::Unavailable => "Sarvam is temporarily unavailable. Try again later.",
            Self::InvalidResponse => "Sarvam returned an unreadable speech response.",
        }
    }
}

impl fmt::Display for SpeechError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for SpeechError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportFailure {
    Timeout,
    Network,
    RateLimited,
    Unavailable,
    InvalidResponse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryDirective {
    Never,
}

/// Every Sarvam speech endpoint is a charged turn. Never retry silently.
pub fn retry_directive(endpoint: SpeechEndpoint, failure: TransportFailure) -> RetryDirective {
    let _ = (endpoint.is_charged(), failure);
    RetryDirective::Never
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpMethod {
    Post,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpeechBody {
    Json(Vec<u8>),
    Audio {
        metadata_json: Vec<u8>,
        audio: Vec<u8>,
    },
}

impl SpeechBody {
    pub fn byte_len(&self) -> usize {
        match self {
            Self::Json(bytes) => bytes.len(),
            Self::Audio {
                metadata_json,
                audio,
            } => metadata_json.len().saturating_add(audio.len()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeechRequest {
    pub endpoint: SpeechEndpoint,
    pub method: HttpMethod,
    pub url: String,
    pub body: SpeechBody,
    pub timeout_ms: u32,
    pub max_response_bytes: usize,
    pub retry: RetryDirective,
}

impl SpeechRequest {
    pub fn validate(&self) -> Result<(), SpeechError> {
        validate_endpoint_url(self.endpoint, &self.url)?;
        match self.method {
            HttpMethod::Post => {}
        }
        let bytes = self.body.byte_len();
        if bytes == 0 || bytes > MAX_REQUEST_BYTES {
            return Err(SpeechError::PayloadTooLarge);
        }
        if self.timeout_ms == 0 || self.timeout_ms > MAX_HTTP_TIMEOUT_MS {
            return Err(SpeechError::DurationExceeded);
        }
        if self.max_response_bytes == 0 || self.max_response_bytes > MAX_RESPONSE_BYTES {
            return Err(SpeechError::InvalidRequest);
        }
        match self.retry {
            RetryDirective::Never => {}
        }
        Ok(())
    }
}

fn validate_language(language: &str, allow_auto: bool) -> Result<(), SpeechError> {
    if (allow_auto && language == "auto") || SUPPORTED_LANGUAGES.contains(&language) {
        return Ok(());
    }
    Err(SpeechError::UnsupportedLanguage)
}

fn validate_id(value: &str) -> Result<(), SpeechError> {
    if value.trim().is_empty() || value.len() > MAX_ID_BYTES || value.chars().any(char::is_control)
    {
        return Err(SpeechError::InvalidRequest);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SttMode {
    Transcribe,
    Codemix,
}

impl SttMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Transcribe => "transcribe",
            Self::Codemix => "codemix",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SttPayload {
    pub language: String,
    pub mode: SttMode,
    pub audio: Vec<u8>,
    pub duration_ms: u32,
}

pub fn frame_stt(payload: &SttPayload) -> Result<SpeechRequest, SpeechError> {
    validate_language(&payload.language, true)?;
    if payload.audio.is_empty() {
        return Err(SpeechError::InvalidRequest);
    }
    if payload.audio.len() > MAX_STT_AUDIO_BYTES {
        return Err(SpeechError::PayloadTooLarge);
    }
    if payload.duration_ms == 0 || payload.duration_ms > MAX_STT_DURATION_MS {
        return Err(SpeechError::DurationExceeded);
    }
    let metadata = serde_json::to_vec(&json!({
        "model": "saaras:v4",
        "language_code": payload.language,
        "mode": payload.mode.as_str(),
        "encoding": "linear16",
        "sample_rate": 16_000,
        "duration_ms": payload.duration_ms,
    }))
    .map_err(|_| SpeechError::InvalidRequest)?;
    let request = SpeechRequest {
        endpoint: SpeechEndpoint::SpeechToText,
        method: HttpMethod::Post,
        url: SpeechEndpoint::SpeechToText.url().to_owned(),
        body: SpeechBody::Audio {
            metadata_json: metadata,
            audio: payload.audio.clone(),
        },
        timeout_ms: MAX_HTTP_TIMEOUT_MS,
        max_response_bytes: MAX_RESPONSE_BYTES,
        retry: RetryDirective::Never,
    };
    request.validate()?;
    Ok(request)
}

#[derive(Clone, Debug, PartialEq)]
pub struct TtsPayload {
    pub text: String,
    pub language: String,
    pub speaker: String,
    pub pace: f32,
}

pub fn frame_tts(payload: &TtsPayload) -> Result<SpeechRequest, SpeechError> {
    validate_language(&payload.language, false)?;
    let text = payload.text.trim();
    if text.is_empty() {
        return Err(SpeechError::InvalidRequest);
    }
    if text.chars().count() > MAX_TTS_TEXT_CHARS {
        return Err(SpeechError::PayloadTooLarge);
    }
    if payload.speaker.is_empty()
        || payload.speaker.len() > MAX_SPEAKER_BYTES
        || !payload
            .speaker
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
    {
        return Err(SpeechError::InvalidVoice);
    }
    if !payload.pace.is_finite() || !(0.5..=2.0).contains(&payload.pace) {
        return Err(SpeechError::InvalidPace);
    }
    let body = serde_json::to_vec(&json!({
        "model": "bulbul:v4-flash",
        "text": text,
        "language_code": payload.language,
        "speaker": payload.speaker,
        "pace": payload.pace,
        "speech_sample_rate": TTS_SAMPLE_RATE,
        "output_audio_codec": "linear16",
    }))
    .map_err(|_| SpeechError::InvalidRequest)?;
    if body.len() > MAX_TTS_REQUEST_BYTES {
        return Err(SpeechError::PayloadTooLarge);
    }
    let request = SpeechRequest {
        endpoint: SpeechEndpoint::TextToSpeech,
        method: HttpMethod::Post,
        url: SpeechEndpoint::TextToSpeech.url().to_owned(),
        body: SpeechBody::Json(body),
        timeout_ms: MAX_HTTP_TIMEOUT_MS,
        max_response_bytes: MAX_RESPONSE_BYTES,
        retry: RetryDirective::Never,
    };
    request.validate()?;
    Ok(request)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThinkingTurnPayload {
    pub edition_id: String,
    pub beat_id: String,
    pub query: String,
    pub selected_text: Option<String>,
    pub language: String,
    pub max_output_tokens: u32,
    pub timeout_ms: u32,
}

pub fn frame_thinking_turn(payload: &ThinkingTurnPayload) -> Result<SpeechRequest, SpeechError> {
    validate_id(&payload.edition_id)?;
    validate_id(&payload.beat_id)?;
    validate_language(&payload.language, false)?;
    let query = payload.query.trim();
    if query.is_empty() {
        return Err(SpeechError::InvalidRequest);
    }
    if query.len() > MAX_THINKING_QUERY_BYTES {
        return Err(SpeechError::PayloadTooLarge);
    }
    let selected = payload.selected_text.as_deref().map(str::trim);
    if let Some(selected) = selected {
        if selected.is_empty() {
            return Err(SpeechError::InvalidRequest);
        }
        if selected.len() > MAX_THINKING_CONTEXT_BYTES {
            return Err(SpeechError::PayloadTooLarge);
        }
    }
    if payload.max_output_tokens == 0 || payload.max_output_tokens > MAX_OUTPUT_TOKENS {
        return Err(SpeechError::InvalidRequest);
    }
    if payload.timeout_ms == 0 || payload.timeout_ms > MAX_THINKING_DURATION_MS {
        return Err(SpeechError::DurationExceeded);
    }
    let body = serde_json::to_vec(&json!({
        "model": "sarvam-105b",
        "max_tokens": payload.max_output_tokens,
        "metadata": {
            "edition_id": payload.edition_id,
            "beat_id": payload.beat_id,
            "language_code": payload.language,
        },
        "query": query,
        "selected_text": selected,
    }))
    .map_err(|_| SpeechError::InvalidRequest)?;
    if body.len() > MAX_THINKING_REQUEST_BYTES {
        return Err(SpeechError::PayloadTooLarge);
    }
    let request = SpeechRequest {
        endpoint: SpeechEndpoint::ThinkingTurn,
        method: HttpMethod::Post,
        url: SpeechEndpoint::ThinkingTurn.url().to_owned(),
        body: SpeechBody::Json(body),
        timeout_ms: payload.timeout_ms,
        max_response_bytes: MAX_RESPONSE_BYTES,
        retry: RetryDirective::Never,
    };
    request.validate()?;
    Ok(request)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpeechReply {
    Transcript(String),
    Audio(Vec<u8>),
    Text(String),
}

fn status_error(status: u16) -> SpeechError {
    match status {
        401 => SpeechError::Unauthorized,
        402 => SpeechError::CreditsExhausted,
        403 => SpeechError::Forbidden,
        408 => SpeechError::Timeout,
        413 => SpeechError::PayloadTooLarge,
        429 => SpeechError::RateLimited,
        500..=599 => SpeechError::Unavailable,
        _ => SpeechError::InvalidRequest,
    }
}

fn contains_secret(bytes: &[u8], secret: &str) -> bool {
    let needle = secret.as_bytes();
    !needle.is_empty() && bytes.windows(needle.len()).any(|window| window == needle)
}

pub fn decode_response(
    endpoint: SpeechEndpoint,
    status: u16,
    body: &[u8],
    secret: &str,
) -> Result<SpeechReply, SpeechError> {
    if !(200..=299).contains(&status) {
        return Err(status_error(status));
    }
    if body.is_empty() || body.len() > MAX_RESPONSE_BYTES {
        return Err(SpeechError::PayloadTooLarge);
    }
    if contains_secret(body, secret) {
        return Err(SpeechError::InvalidResponse);
    }
    let value: Value = serde_json::from_slice(body).map_err(|_| SpeechError::InvalidResponse)?;
    match endpoint {
        SpeechEndpoint::SpeechToText => {
            let transcript = value
                .get("transcript")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .ok_or(SpeechError::InvalidResponse)?;
            if transcript.len() > MAX_TRANSCRIPT_BYTES {
                return Err(SpeechError::PayloadTooLarge);
            }
            Ok(SpeechReply::Transcript(transcript.to_owned()))
        }
        SpeechEndpoint::TextToSpeech => {
            let encoded = value
                .get("audios")
                .and_then(Value::as_array)
                .and_then(|audios| audios.first())
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
                .ok_or(SpeechError::InvalidResponse)?;
            let audio = BASE64_STANDARD
                .decode(encoded)
                .map_err(|_| SpeechError::InvalidResponse)?;
            if audio.is_empty() || audio.len() % 2 != 0 || audio.starts_with(b"RIFF") {
                return Err(SpeechError::InvalidResponse);
            }
            if audio.len() > MAX_TTS_AUDIO_BYTES {
                return Err(SpeechError::PayloadTooLarge);
            }
            let bytes_per_ms = 2 * (u64::from(TTS_SAMPLE_RATE) / 1000);
            let duration_ms = audio.len() as u64 / bytes_per_ms;
            if duration_ms > u64::from(MAX_TTS_DURATION_MS) {
                return Err(SpeechError::DurationExceeded);
            }
            Ok(SpeechReply::Audio(audio))
        }
        SpeechEndpoint::ThinkingTurn => {
            let content = value
                .pointer("/choices/0/message/content")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .ok_or(SpeechError::InvalidResponse)?;
            if content.len() > MAX_THINKING_RESPONSE_BYTES {
                return Err(SpeechError::PayloadTooLarge);
            }
            Ok(SpeechReply::Text(content.to_owned()))
        }
    }
}
