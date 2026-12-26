use super::{Control, Event, Result, microphone::Microphone, socket::Socket};
use std::time::Duration;
use tauri::ipc::Channel;
use tokio::{
    sync::watch,
    time::{sleep, timeout},
};

pub async fn connect(key: &str, language: &str, mode: &str) -> Result<Socket> {
    if !matches!(mode, "transcribe" | "codemix")
        || !matches!(
            language,
            "auto"
                | "en-IN"
                | "hi-IN"
                | "bn-IN"
                | "kn-IN"
                | "ml-IN"
                | "mr-IN"
                | "or-IN"
                | "pa-IN"
                | "ta-IN"
                | "te-IN"
                | "gu-IN"
                | "ur-IN"
                | "ne-IN"
                | "kok-IN"
                | "ks-IN"
                | "sd-IN"
                | "sa-IN"
                | "sat-IN"
                | "mni-IN"
                | "brx-IN"
                | "mai-IN"
                | "doi-IN"
                | "as-IN"
        )
    {
        return Err("Choose a supported dictation language and mode.");
    }
    let path = format!(
        "speech-to-text-realtime/ws?model=saaras:v4&language_code={language}&mode={mode}&stream_type=balanced&encoding=linear16&sample_rate=16000&endpointing=vad"
    );
    let mut socket = Socket::connect(&path, key).await?;
    let begin = timeout(Duration::from_secs(10), socket.receive())
        .await
        .map_err(|_| "Saaras did not start. Please retry.")??;
    if begin["event"] != "session.begin" {
        return Err("Saaras could not start dictation.");
    }
    Ok(socket)
}

#[derive(Default)]
pub struct Transcript {
    last_final: Option<u64>,
}

impl Transcript {
    pub fn accept(&mut self, frame: &serde_json::Value) -> Option<Event> {
        let text = frame["text"].as_str()?.trim();
        let index = frame["utterance_idx"].as_u64();
        if index
            .zip(self.last_final)
            .is_some_and(|(current, last)| current <= last)
        {
            return None;
        }
        match frame["event"].as_str()? {
            "transcript.partial" => Some(Event::Partial(text.to_owned())),
            "transcript.final" => {
                self.last_final = index;
                Some(Event::Final(text.to_owned()))
            }
            _ => None,
        }
    }
}

async fn stopping(control: &mut watch::Receiver<Control>) {
    let _ = control.wait_for(|state| *state == Control::Finish).await;
}

pub async fn dictate(
    key: &str,
    language: &str,
    mode: &str,
    events: &Channel<Event>,
    control: &mut watch::Receiver<Control>,
) -> Result<()> {
    let mut socket = tokio::select! {
        biased;
        _ = stopping(control) => return Ok(()),
        result = connect(key, language, mode) => result?,
    };
    let mut mic = Microphone::open()?;
    events
        .send(Event::Listening)
        .map_err(|_| "Chat is closed.")?;
    let mut transcript = Transcript::default();
    let receive = |transcript: &mut Transcript, frame: serde_json::Value| -> Result<()> {
        if let Some(event) = transcript.accept(&frame) {
            events.send(event).map_err(|_| "Chat is closed.")?;
        }
        Ok(())
    };
    let limit = sleep(Duration::from_secs(300));
    tokio::pin!(limit);
    loop {
        tokio::select! {
            _ = &mut limit => break,
            _ = stopping(control) => break,
            block = mic.next() => socket.send(block?).await?,
            frame = socket.receive() => {
                let frame = frame?;
                if frame["event"] == "session.end" { socket.close().await; return Ok(()); }
                receive(&mut transcript, frame)?;
            }
        }
    }
    for bytes in mic.finish()? {
        socket.send(bytes).await?;
    }
    socket.send(r#"{"event":"end"}"#).await?;
    timeout(Duration::from_secs(10), async {
        loop {
            let frame = socket.receive().await?;
            if frame["event"] == "session.end" {
                socket.close().await;
                return Ok(());
            }
            receive(&mut transcript, frame)?;
        }
    })
    .await
    .map_err(|_| "Saaras timed out while finalising speech.")?
}
