use super::{Control, Event, Result, tts};
use rodio::{OutputStreamBuilder, Sink, buffer::SamplesBuffer};
use std::time::Duration;
use tauri::ipc::Channel;
use tokio::{
    sync::{oneshot, watch},
    time::sleep,
};

const OUTPUT: &str = "Could not play audio. Check your sound output device.";

pub async fn play(
    key: &str,
    voice: &tts::Voice,
    text: &str,
    events: &Channel<Event>,
    control: &mut watch::Receiver<Control>,
) -> Result<()> {
    let text = text.trim();
    if text.is_empty() {
        return Err("There is no text to read.");
    }
    let (tx, mut failed) = oneshot::channel();
    let mut failure = Some(tx);
    let mut stream = OutputStreamBuilder::from_default_device()
        .map_err(|_| OUTPUT)?
        .with_error_callback(move |_| {
            if let Some(tx) = failure.take() {
                let _ = tx.send(());
            }
        })
        .open_stream()
        .map_err(|_| OUTPUT)?;
    stream.log_on_drop(false);
    let sink = Sink::connect_new(stream.mixer());
    let mut started = false;
    let mut append = |samples| {
        sink.append(SamplesBuffer::new(1, tts::RATE, samples));
        if !started {
            events.send(Event::Playing).map_err(|_| "Chat is closed.")?;
            started = true;
        }
        Ok(())
    };
    let playback = async {
        if text.chars().count() <= 180 {
            append(tts::short(key, voice, text).await?)?;
        } else {
            tts::stream(key, voice, text, append).await?;
        }
        while !sink.empty() {
            sleep(Duration::from_millis(50)).await;
        }
        Ok(())
    };
    tokio::pin!(playback);
    loop {
        tokio::select! {
            _ = &mut failed => return Err(OUTPUT),
            result = &mut playback => return result,
            update = control.changed() => {
                if update.is_err() { return Ok(()); }
                match *control.borrow_and_update() {
                    Control::Pause => sink.pause(),
                    Control::Resume => sink.play(),
                    _ => return Ok(()),
                }
            }
        }
    }
}
