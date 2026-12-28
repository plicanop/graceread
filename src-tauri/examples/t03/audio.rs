// Reuse the actual local microphone path without linking any provider or credential code.
type Result<T> = std::result::Result<T, &'static str>;
#[path = "../../src/sarvam/voice/microphone.rs"]
mod microphone;

use rodio::{OutputStreamBuilder, Sink, Source, buffer::SamplesBuffer, source::SineWave};
use std::time::Duration;

pub fn playback() -> super::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()?;
    let mut out = OutputStreamBuilder::from_default_device()?.open_stream()?;
    out.log_on_drop(false);
    let sink = Sink::connect_new(out.mixer());
    sink.append(
        SineWave::new(440.)
            .take_duration(Duration::from_millis(200))
            .amplify(0.06),
    );
    sink.sleep_until_end();
    let samples = runtime.block_on(async {
        let mut mic = microphone::Microphone::open()?;
        let mut pcm = Vec::new();
        for _ in 0..30 {
            pcm.extend(mic.next().await?);
        }
        pcm.extend(mic.finish()?.into_iter().flatten());
        Ok::<_, &'static str>(
            pcm.as_chunks::<2>()
                .0
                .iter()
                .map(|s| f32::from(i16::from_le_bytes(*s)) / 32768.)
                .collect::<Vec<_>>(),
        )
    })?;
    let peak = samples.iter().map(|v| v.abs()).fold(0f32, f32::max);
    let clipped = samples.iter().filter(|v| v.abs() > 0.999).count();
    println!(
        "16 kHz mono frames={} peak={peak:.4} near-full-scale={clipped}",
        samples.len()
    );
    sink.append(SamplesBuffer::new(1, 16000, samples));
    sink.sleep_until_end();
    Ok(())
}
