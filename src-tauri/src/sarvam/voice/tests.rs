use super::{Event, microphone::Encoder, stt, tts};
use std::time::Duration;
use tokio::time::{sleep, timeout};

#[test]
fn converts_device_rates_to_mono_pcm() {
    for rate in [16000, 24000, 44100, 48000] {
        let mut encoder = Encoder::new(rate).unwrap();
        let block = vec![0.2; rate as usize / 10];
        let mut count = 0;
        for _ in 0..10 {
            let bytes = encoder.encode(&block).unwrap();
            assert!(bytes.len() < 4000);
            count += bytes.len();
        }
        assert!((31700..=32000).contains(&count));
    }
}

#[test]
#[ignore = "uses the saved GraceRead key and live Sarvam credits for a fixed speech sample"]
fn live_voice_roundtrip() {
    tauri::async_runtime::block_on(async {
        let key = super::super::credentials::load("com.graceread.app".to_owned())
            .await
            .unwrap()
            .expect("Connect through GraceRead first");
        let voice = tts::Voice::new("en-IN", "shubh_en_narration", 1.0).unwrap();
        let short = tts::short(&key, &voice, "Welcome to the library.")
            .await
            .unwrap();
        assert!(short.len() > 6000);
        let mut samples = Vec::new();
        let mut chunks = 0;
        tts::stream(&key, &voice, "A good book can open a window into another world. Today we are reading the first chapter together.", |mut data| {
            chunks += 1;
            samples.append(&mut data);
            Ok(())
        }).await.unwrap();
        assert!(chunks > 1);
        let mut encoder = Encoder::new(tts::RATE).unwrap();
        let mut socket = stt::connect(&key, "auto", "transcribe").await.unwrap();
        samples.resize(samples.len() + 24000, 0.0);
        for block in samples.as_chunks::<2400>().0 {
            socket.send(encoder.encode(block).unwrap()).await.unwrap();
            sleep(Duration::from_millis(100)).await;
        }
        socket.send(r#"{"event":"end"}"#).await.unwrap();
        let mut transcript = stt::Transcript::default();
        let mut partial = false;
        let mut final_text = String::new();
        loop {
            let frame = timeout(Duration::from_secs(15), socket.receive())
                .await
                .unwrap()
                .unwrap();
            if frame["event"] == "session.end" {
                break;
            }
            match transcript.accept(&frame) {
                Some(Event::Partial(text)) if !text.is_empty() => partial = true,
                Some(Event::Final(text)) => final_text.push_str(&text),
                _ => {}
            }
        }
        assert!(partial, "No interim transcription");
        assert!(
            final_text.to_lowercase().contains("book"),
            "Expected 'book' in final transcription"
        );
    });
}
