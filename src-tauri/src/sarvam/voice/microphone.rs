use super::Result;
use cpal::{
    Device, Sample, SampleFormat, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};
use std::collections::VecDeque;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::sync::mpsc;

const UNAVAILABLE: &str =
    "Cannot use the microphone. Check your input device and microphone permissions.";
const FORMAT: &str = "Unsupported microphone format. Try a different input device.";

pub struct Microphone {
    _stream: Stream,
    input: mpsc::Receiver<Vec<f32>>,
    encoder: Encoder,
    frames: VecDeque<f32>,
    count: usize,
    overrun: Arc<AtomicBool>,
}

impl Microphone {
    pub fn open() -> Result<Self> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or(UNAVAILABLE)?;
        let supported = device.default_input_config().map_err(|_| UNAVAILABLE)?;
        let config = supported.config();
        let encoder = Encoder::new(config.sample_rate.0)?;
        let (tx, input) = mpsc::channel(128);
        let overrun = Arc::new(AtomicBool::new(false));
        let stream = match supported.sample_format() {
            SampleFormat::F32 => capture::<f32>(&device, &config, tx, overrun.clone()),
            SampleFormat::I16 => capture::<i16>(&device, &config, tx, overrun.clone()),
            SampleFormat::U16 => capture::<u16>(&device, &config, tx, overrun.clone()),
            SampleFormat::I32 => capture::<i32>(&device, &config, tx, overrun.clone()),
            _ => Err(FORMAT),
        }?;
        stream.play().map_err(|_| UNAVAILABLE)?;
        Ok(Self {
            _stream: stream,
            input,
            overrun,
            encoder,
            frames: VecDeque::new(),
            count: config.sample_rate.0 as usize / 10,
        })
    }

    pub async fn next(&mut self) -> Result<Vec<u8>> {
        if self.overrun.load(Ordering::Relaxed) {
            return Err("The connection fell behind the microphone. Check your network and retry.");
        }
        // Keep partially assembled blocks here so a simultaneous server event
        // can cancel next() without dropping any of the recorded samples.
        while self.frames.len() < self.count {
            let block = tokio::time::timeout(std::time::Duration::from_secs(4), self.input.recv())
                .await
                .map_err(|_| UNAVAILABLE)?
                .ok_or(UNAVAILABLE)?;
            if block.is_empty() {
                return Err(UNAVAILABLE);
            }
            self.frames.extend(block);
        }
        self.encoder
            .encode(&self.frames.drain(..self.count).collect::<Vec<_>>())
    }

    pub fn finish(mut self) -> Result<Vec<Vec<u8>>> {
        drop(self._stream);
        let mut tail = Vec::new();
        while let Ok(frames) = self.input.try_recv() {
            self.frames.extend(frames);
        }
        // Preserve the last syllable on a mid-block stop and drain the resampler.
        self.frames.resize(self.frames.len() + self.count, 0.);
        for block in self.frames.make_contiguous().chunks(self.count) {
            let mut padded = block.to_vec();
            padded.resize(self.count, 0.);
            tail.push(self.encoder.encode(&padded)?);
        }
        Ok(tail)
    }
}

fn capture<T: cpal::SizedSample>(
    device: &Device,
    config: &StreamConfig,
    tx: mpsc::Sender<Vec<f32>>,
    overrun: Arc<AtomicBool>,
) -> Result<Stream>
where
    f32: cpal::FromSample<T>,
{
    let channels = config.channels as usize;
    let errors = tx.clone();
    device
        .build_input_stream(
            config,
            move |samples: &[T], _| {
                let mono = samples
                    .chunks_exact(channels)
                    .map(|frame| {
                        frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32
                    })
                    .collect();
                if tx.try_send(mono).is_err() {
                    overrun.store(true, Ordering::Relaxed);
                }
            },
            move |_| {
                let _ = errors.try_send(vec![]);
            },
            None,
        )
        .map_err(|_| UNAVAILABLE)
}

// Downsample outside the audio callback. Saaras accepts mono signed PCM at 16 kHz.
pub struct Encoder(Option<SincFixedIn<f32>>);
impl Encoder {
    pub fn new(rate: u32) -> Result<Self> {
        if rate == 16000 {
            return Ok(Self(None));
        }
        let params = SincInterpolationParameters {
            sinc_len: 128,
            f_cutoff: 0.92,
            interpolation: SincInterpolationType::Linear,
            oversampling_factor: 128,
            window: WindowFunction::BlackmanHarris2,
        };
        let resampler = SincFixedIn::new(
            16000.0 / f64::from(rate),
            1.0,
            params,
            rate as usize / 10,
            1,
        )
        .map_err(|_| FORMAT)?;
        Ok(Self(Some(resampler)))
    }

    pub fn encode(&mut self, frames: &[f32]) -> Result<Vec<u8>> {
        let converted;
        let mono = match &mut self.0 {
            Some(resampler) => {
                converted = resampler.process(&[frames], None).map_err(|_| FORMAT)?;
                &converted[0][..]
            }
            None => frames,
        };
        Ok(mono
            .iter()
            .flat_map(|sample| sample.to_sample::<i16>().to_le_bytes())
            .collect())
    }
}
