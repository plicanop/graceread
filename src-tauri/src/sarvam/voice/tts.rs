use super::{super::client, Result, socket::Socket};
use base64::prelude::*;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::timeout;

pub const RATE: u32 = 24000;
const INVALID: &str = "Bulbul returned unreadable audio.";
const MODEL: &str = "bulbul:v4-flash";

pub struct Voice(Value);

impl Voice {
    pub fn new(language: &str, speaker: &str, pace: f32) -> Result<Self> {
        if !(0.5..=2.0).contains(&pace)
            || !matches!(
                language,
                "en-IN"
                    | "hi-IN"
                    | "bn-IN"
                    | "gu-IN"
                    | "kn-IN"
                    | "ml-IN"
                    | "mr-IN"
                    | "od-IN"
                    | "pa-IN"
                    | "ta-IN"
                    | "te-IN"
            )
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
}
