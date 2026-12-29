use super::{super::client, Result, socket::Socket};
use base64::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::timeout;

pub const RATE: u32 = 24000;
const INVALID: &str = "Bulbul returned unreadable audio.";
const EMPTY: &str = "There is no text to read.";
const TIMEOUT: &str = "Sarvam timed out. Try again.";
const OFFLINE: &str = "Could not reach Sarvam. Check your internet connection.";
const MODEL: &str = "bulbul:v4-flash";
const MAX_AUDIO_BYTES: usize = 8 * 1024 * 1024;
const MAX_RESPONSE_BYTES: usize = 12 * 1024 * 1024;
const MAX_TEXT_CHARS: usize = 1200;
const FALLBACK_TEXT_CHARS: usize = 480;

pub const SUPPORTED_LANGUAGES: [&str; 11] = [
    "en-IN", "hi-IN", "gu-IN", "bn-IN", "kn-IN", "ml-IN", "mr-IN", "od-IN", "pa-IN", "ta-IN",
    "te-IN",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SynthesizedVoiceAudio {
    pub audio_base64: String,
    pub mime_type: String,
    pub language_code: String,
}

pub fn supported_language(language: &str) -> bool {
    SUPPORTED_LANGUAGES.contains(&language)
}

fn bounded_text(text: &str, limit: usize) -> String {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.chars().count() <= limit {
        return normalized;
    }
    let mut out: String = normalized.chars().take(limit).collect();
    if let Some(at) = out.rfind(char::is_whitespace)
        && at > limit / 2
    {
        out.truncate(at);
    }
    out.trim_end().to_owned()
}

pub fn primary_body(text: &str, language: &str) -> Result<Value> {
    if !supported_language(language) {
        return Err("Choose a supported voice, language and speed.");
    }
    let chunk = bounded_text(text, MAX_TEXT_CHARS);
    if chunk.is_empty() {
        return Err(EMPTY);
    }
    Ok(json!({
        "text": chunk,
        "language_code": language,
        "model": "bulbul:v3",
        "speaker": "shubh",
        "output_audio_codec": "wav",
    }))
}

pub fn fallback_body(text: &str, language: &str) -> Result<Value> {
    if !supported_language(language) {
        return Err("Choose a supported voice, language and speed.");
    }
    let chunk = bounded_text(text, FALLBACK_TEXT_CHARS);
    if chunk.is_empty() {
        return Err(EMPTY);
    }
    Ok(json!({
        "inputs": [chunk],
        "target_language_code": language,
        "model": "bulbul:v2",
        "speaker": "anushka",
    }))
}

pub fn extract_audio(value: &Value, language: &str) -> Result<SynthesizedVoiceAudio> {
    let encoded = value
        .get("audios")
        .and_then(Value::as_array)
        .and_then(|audios| audios.first())
        .and_then(Value::as_str)
        .filter(|audio| !audio.is_empty())
        .ok_or(INVALID)?;
    let bytes = BASE64_STANDARD.decode(encoded).map_err(|_| INVALID)?;
    if bytes.is_empty() || bytes.len() > MAX_AUDIO_BYTES {
        return Err(INVALID);
    }
    Ok(SynthesizedVoiceAudio {
        audio_base64: encoded.to_owned(),
        mime_type: "audio/wav".to_owned(),
        language_code: language.to_owned(),
    })
}

fn provider_code(body: &[u8]) -> String {
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return "unknown".to_owned();
    };
    let code = value["error"]["code"]
        .as_str()
        .or_else(|| value["code"].as_str())
        .unwrap_or("unknown");
    if !code.is_empty()
        && code.len() <= 40
        && code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        code.to_owned()
    } else {
        "unknown".to_owned()
    }
}

fn status_error(status: reqwest::StatusCode) -> &'static str {
    match status {
        reqwest::StatusCode::UNAUTHORIZED => {
            "Sarvam rejected the key (HTTP 401). Check your subscription key."
        }
        reqwest::StatusCode::FORBIDDEN => {
            "Sarvam denied access (HTTP 403). Check your key and model permissions."
        }
        reqwest::StatusCode::PAYMENT_REQUIRED => {
            "Check your Sarvam credits and billing settings (HTTP 402)."
        }
        reqwest::StatusCode::TOO_MANY_REQUESTS => {
            "Sarvam's rate limit was reached (HTTP 429). Wait a moment and retry."
        }
        reqwest::StatusCode::BAD_REQUEST => {
            "Sarvam rejected the request (HTTP 400). Check the request and try again."
        }
        reqwest::StatusCode::NOT_FOUND => {
            "Sarvam could not find the requested model or endpoint (HTTP 404)."
        }
        reqwest::StatusCode::REQUEST_TIMEOUT => "Sarvam timed out (HTTP 408). Try again.",
        status if status.is_server_error() => {
            "Sarvam is temporarily unavailable (HTTP 5xx). Try again later."
        }
        _ => "Sarvam could not process the request (HTTP 4xx). Check the request and try again.",
    }
}

async fn send(key: &str, body: &Value) -> Result<reqwest::Response> {
    let request = client::request(reqwest::Method::POST, "text-to-speech", key)?
        .json(body)
        .send()
        .await
        .map_err(|error| if error.is_timeout() { TIMEOUT } else { OFFLINE })?;
    Ok(request)
}

async fn read_bounded(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>> {
    if response
        .content_length()
        .is_some_and(|length| length > limit as u64)
    {
        return Err(INVALID);
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| INVALID)? {
        if data.len().saturating_add(chunk.len()) > limit {
            return Err(INVALID);
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

pub async fn synthesize(key: &str, text: &str, language: &str) -> Result<SynthesizedVoiceAudio> {
    let primary = primary_body(text, language)?;
    let response = send(key, &primary).await?;
    let status = response.status();
    if status.is_success() {
        let bytes = read_bounded(response, MAX_RESPONSE_BYTES).await?;
        let value: Value = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
        return extract_audio(&value, language);
    }
    let body = read_bounded(response, 64 * 1024).await.unwrap_or_default();
    let code = provider_code(&body);
    if status != reqwest::StatusCode::BAD_REQUEST {
        return Err(status_error(status));
    }
    eprintln!("graceread_voice_400 attempt=1 code={code}");
    let fallback = fallback_body(text, language)?;
    let response = send(key, &fallback).await?;
    let status = response.status();
    if status.is_success() {
        let bytes = read_bounded(response, MAX_RESPONSE_BYTES).await?;
        let value: Value = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
        return extract_audio(&value, language);
    }
    let body = read_bounded(response, 64 * 1024).await.unwrap_or_default();
    let code = provider_code(&body);
    eprintln!("graceread_voice_400 attempt=2 code={code}");
    Err(status_error(status))
}

pub struct Voice(Value);

impl Voice {
    pub fn new(language: &str, speaker: &str, pace: f32) -> Result<Self> {
        if !(0.5..=2.0).contains(&pace)
            || !supported_language(language)
            || speaker.is_empty()
            || speaker.len() > 80
            || !speaker.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        {
            return Err("Choose a supported voice, language and speed.");
        }
        Ok(Self(json!({
            "language_code":language, "speaker":speaker, "pace":pace,
            "speech_sample_rate": RATE, "output_audio_codec":"linear16",
        })))
    }
}

fn audio(encoded: &Value) -> Result<Vec<f32>> {
    let bytes = BASE64_STANDARD
        .decode(encoded.as_str().ok_or(INVALID)?)
        .map_err(|_| INVALID)?;
    if bytes.is_empty() || bytes.len() % 2 != 0 || bytes.starts_with(b"RIFF") {
        return Err(INVALID);
    }
    Ok(bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b) as f32 / 32768.0)
        .collect())
}

pub async fn short(key: &str, voice: &Voice, text: &str) -> Result<Vec<f32>> {
    let mut body = voice.0.clone();
    body["model"] = json!(MODEL);
    body["text"] = json!(text);
    let response = client::post("text-to-speech", key, &body).await?;
    let response = response.json::<Value>().await.map_err(|_| INVALID)?;
    audio(&response["audios"][0])
}

fn split(text: &str) -> (&str, &str) {
    let Some((end, _)) = text.char_indices().nth(2000) else {
        return (text, "");
    };
    let prefix = &text[..end];
    let at = prefix
        .rfind(char::is_whitespace)
        .filter(|i| *i > 0)
        .unwrap_or(end);
    text.split_at(at)
}

pub async fn stream(
    key: &str,
    voice: &Voice,
    mut text: &str,
    mut push: impl FnMut(Vec<f32>) -> Result<()>,
) -> Result<()> {
    let path = format!("text-to-speech/ws?model={MODEL}&send_completion_event=true");
    let mut socket = Socket::connect(&path, key).await?;
    socket
        .send(json!({"type":"config", "data":voice.0}).to_string())
        .await?;
    while !text.is_empty() {
        let (part, rest) = split(text);
        text = rest.trim_start();
        socket
            .send(json!({"type":"text", "data":{"text":part}}).to_string())
            .await?;
        socket.send(r#"{"type":"flush"}"#).await?;
        let mut received = false;
        loop {
            let frame = timeout(Duration::from_secs(25), socket.receive())
                .await
                .map_err(|_| "Bulbul timed out. Try again.")??;
            match frame["type"].as_str() {
                Some("audio") => {
                    push(audio(&frame["data"]["audio"])?)?;
                    received = true;
                }
                Some("event") if frame["data"]["event_type"] == "final" => break,
                _ => (),
            }
        }
        if !received {
            return Err(INVALID);
        }
    }
    socket.close().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_passages_split_at_utf8_boundaries_without_loss() {
        for passage in ["पुस्तक ".repeat(850), "தமிழ்".repeat(950)] {
            let mut remaining = passage.as_str();
            let mut reconstructed = String::new();
            while !remaining.is_empty() {
                let (chunk, rest) = split(remaining);
                assert!((1..=2000).contains(&chunk.chars().count()));
                reconstructed.push_str(chunk);
                remaining = rest;
            }
            assert_eq!(passage, reconstructed);
        }
    }

    #[test]
    fn primary_payload_uses_current_rest_schema() {
        let body = primary_body("  Hello   world  ", "en-IN").unwrap();
        assert_eq!(body["language_code"], "en-IN");
        assert_eq!(body["text"], "Hello world");
        assert_eq!(body["model"], "bulbul:v3");
        assert_eq!(body["speaker"], "shubh");
        assert_eq!(body["output_audio_codec"], "wav");
        assert!(body.get("target_language_code").is_none());
    }

    #[test]
    fn supports_all_eleven_official_languages() {
        for language in SUPPORTED_LANGUAGES {
            assert!(supported_language(language));
            assert!(primary_body("Hello", language).is_ok());
        }
        for language in ["or-IN", "ur-IN", "fr-FR", ""] {
            assert!(!supported_language(language));
            assert!(primary_body("Hello", language).is_err());
        }
    }

    #[test]
    fn fallback_payload_is_legacy_v2_with_inputs() {
        let body = fallback_body("Hello world", "hi-IN").unwrap();
        assert_eq!(body["inputs"], json!(["Hello world"]));
        assert_eq!(body["target_language_code"], "hi-IN");
        assert_eq!(body["model"], "bulbul:v2");
        assert_eq!(body["speaker"], "anushka");
    }

    #[test]
    fn extracts_first_audio_bounded_to_eight_mebibytes() {
        let encoded = BASE64_STANDARD.encode(b"RIFFfakewav");
        let value = json!({"audios": [encoded]});
        let audio = extract_audio(&value, "ta-IN").unwrap();
        assert_eq!(audio.audio_base64, encoded);
        assert_eq!(audio.mime_type, "audio/wav");
        assert_eq!(audio.language_code, "ta-IN");
        assert!(extract_audio(&json!({"audios": []}), "en-IN").is_err());
        let oversized = BASE64_STANDARD.encode(vec![0_u8; MAX_AUDIO_BYTES + 1]);
        assert!(extract_audio(&json!({"audios": [oversized]}), "en-IN").is_err());
    }

    #[test]
    fn text_is_bounded_for_primary_and_fallback() {
        let long = "word ".repeat(400);
        let body = primary_body(&long, "en-IN").unwrap();
        assert!(body["text"].as_str().unwrap().chars().count() <= 1200);
        let fallback = fallback_body(&long, "en-IN").unwrap();
        assert!(fallback["inputs"][0].as_str().unwrap().chars().count() <= 480);
    }
}
