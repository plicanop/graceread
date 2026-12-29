mod microphone;
mod playback;
mod socket;
mod stt;
#[cfg(test)]
mod tests;
mod tts;

pub use tts::SynthesizedVoiceAudio;

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tokio::sync::watch;

type Result<T> = std::result::Result<T, &'static str>;

pub async fn synthesize_beat(
    app: &AppHandle,
    text: &str,
    language: &str,
) -> Result<SynthesizedVoiceAudio> {
    let key = super::saved_key(app).await?;
    tts::synthesize(&key, text, language).await
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Request {
    Dictate {
        language: String,
        mode: String,
    },
    Speak {
        text: String,
        language: String,
        speaker: String,
        pace: f32,
    },
}

#[derive(Serialize)]
#[serde(tag = "type", content = "text", rename_all = "camelCase")]
pub enum Event {
    Listening,
    Partial(String),
    Final(String),
    Playing,
    Done,
    Error(&'static str),
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Control {
    Resume,
    Pause,
    Finish,
    Cancel,
}

#[derive(Default)]
pub struct Session(Mutex<Option<(String, watch::Sender<Control>)>>);

impl Session {
    pub fn cancel(&self) {
        if let Ok(mut active) = self.0.lock() {
            active.take();
        }
    }
}

#[tauri::command]
pub fn control_voice(session: State<Session>, id: String, action: Control) {
    if let Ok(active) = session.0.lock()
        && let Some((current, tx)) = active.as_ref()
        && *current == id
    {
        let _ = tx.send(action);
    }
}

#[tauri::command]
pub fn start_voice(
    app: AppHandle,
    session: State<Session>,
    id: String,
    request: Request,
    events: Channel<Event>,
) -> Result<()> {
    let (tx, mut control) = watch::channel(Control::Resume);
    // Replacing the sender closes the old session. Late commands carry its old id.
    session
        .0
        .lock()
        .map_err(|_| "Speech is unavailable.")?
        .replace((id.clone(), tx));
    tauri::async_runtime::spawn(async move {
        let mut cancel = control.clone();
        let run = async {
            let key = super::saved_key(&app).await?;
            match request {
                Request::Dictate { language, mode } => {
                    stt::dictate(&key, &language, &mode, &events, &mut control).await
                }
                Request::Speak {
                    text,
                    language,
                    speaker,
                    pace,
                } => {
                    let voice = tts::Voice::new(&language, &speaker, pace)?;
                    playback::play(&key, &voice, &text, &events, &mut control).await
                }
            }
        };
        let result = tokio::select! {
            biased;
            _ = cancel.wait_for(|state| *state == Control::Cancel) => Ok(()),
            result = run => result,
        };
        if let Ok(mut active) = app.state::<Session>().0.lock()
            && active.as_ref().is_some_and(|(current, _)| *current == id)
        {
            active.take();
        }
        let _ = events.send(match result {
            Ok(()) => Event::Done,
            Err(error) => Event::Error(error),
        });
    });
    Ok(())
}
