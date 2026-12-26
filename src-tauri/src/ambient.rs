use rodio::{OutputStreamBuilder, Source, buffer::SamplesBuffer};
use std::sync::{Mutex, mpsc};

#[derive(Default)]
pub struct Ambient(Mutex<Option<mpsc::Sender<()>>>);
impl Ambient {
    pub fn stop(&self) {
        if let Ok(mut sender) = self.0.lock() {
            sender.take();
        }
    }
}

// Dropping the sender also stops sound on a WebView reload.
#[tauri::command]
pub fn ambient(state: tauri::State<Ambient>, enabled: bool) -> Result<(), &'static str> {
    let mut current = state.0.lock().map_err(|_| "Audio is busy.")?;
    current.take();
    if !enabled {
        return Ok(());
    }
    let (stop, wait) = mpsc::channel::<()>();
    let (ready, result) = mpsc::channel();
    std::thread::spawn(move || {
        let Ok(mut stream) = OutputStreamBuilder::open_default_stream() else {
            return;
        };
        stream.log_on_drop(false);
        let mut seed = 427u32;
        let mut previous = 0.0;
        let samples: Vec<f32> = (0..22050 * 12)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                previous = previous * 0.94 + 0.006 * (seed as f32 / u32::MAX as f32 - 0.5);
                previous
            })
            .collect();
        stream
            .mixer()
            .add(SamplesBuffer::new(1, 22050, samples).repeat_infinite());
        let _ = ready.send(());
        let _ = wait.recv();
    });
    result
        .recv_timeout(std::time::Duration::from_secs(3))
        .map_err(|_| "Could not open the audio output.")?;
    *current = Some(stop);
    Ok(())
}
