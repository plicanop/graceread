//! Tauri commands for the T09 in-memory voice session.
//!
//! The session is managed as a single `Mutex<VoiceSession>`. These commands
//! perform no live provider calls and own no audio devices; they expose the
//! deterministic narration, barge-in and amplitude state machine to the UI.

use crate::ipc::CommandError;
use crate::voice::{BeatCursor, VoiceError, VoiceSession, VoiceTelemetry};
use std::sync::{Mutex, MutexGuard};
use tauri::State;

#[derive(Default)]
pub struct VoiceRuntime(Mutex<VoiceSession>);

impl VoiceRuntime {
    fn lock(&self) -> Result<MutexGuard<'_, VoiceSession>, CommandError> {
        self.0.lock().map_err(|_| voice_storage_error())
    }

    pub fn cancel(&self) {
        if let Ok(mut session) = self.0.lock() {
            session.cancel();
        }
    }
}

fn voice_storage_error() -> CommandError {
    CommandError::new(
        "sessionUnavailable",
        "The voice session is unavailable. Retry after reopening the edition.",
    )
}

fn voice_error(error: VoiceError) -> CommandError {
    CommandError::new(error.code(), error.message())
}

fn get_state(runtime: &VoiceRuntime) -> Result<VoiceTelemetry, CommandError> {
    let session = runtime.lock()?;
    Ok(session.telemetry())
}

fn start_narration(
    runtime: &VoiceRuntime,
    edition_id: String,
    beat_id: String,
) -> Result<VoiceTelemetry, CommandError> {
    let cursor = BeatCursor::new(edition_id, beat_id).map_err(voice_error)?;
    let mut session = runtime.lock()?;
    session.switch_cursor(cursor);
    session.start_narration().map_err(voice_error)?;
    Ok(session.telemetry())
}

fn barge_in(
    runtime: &VoiceRuntime,
    edition_id: String,
    beat_id: String,
) -> Result<VoiceTelemetry, CommandError> {
    let cursor = BeatCursor::new(edition_id, beat_id).map_err(voice_error)?;
    let mut session = runtime.lock()?;
    if session.cursor() != Some(&cursor) {
        return Err(voice_error(VoiceError::InvalidCursor));
    }
    session.barge_in().map_err(voice_error)?;
    Ok(session.telemetry())
}

fn set_amplitude(runtime: &VoiceRuntime, level: f32) -> Result<VoiceTelemetry, CommandError> {
    let mut session = runtime.lock()?;
    let token = session
        .active_capture_token()
        .ok_or_else(|| voice_error(VoiceError::CaptureInactive))?;
    session
        .set_mic_amplitude(token, level)
        .map_err(voice_error)?;
    Ok(session.telemetry())
}

fn stop(runtime: &VoiceRuntime) -> Result<VoiceTelemetry, CommandError> {
    let mut session = runtime.lock()?;
    session.cancel();
    Ok(session.telemetry())
}

#[tauri::command]
pub fn voice_get_state(runtime: State<'_, VoiceRuntime>) -> Result<VoiceTelemetry, CommandError> {
    get_state(runtime.inner())
}

#[tauri::command]
pub fn voice_start_narration(
    runtime: State<'_, VoiceRuntime>,
    edition_id: String,
    beat_id: String,
) -> Result<VoiceTelemetry, CommandError> {
    start_narration(runtime.inner(), edition_id, beat_id)
}

#[tauri::command]
pub fn voice_barge_in(
    runtime: State<'_, VoiceRuntime>,
    edition_id: String,
    beat_id: String,
) -> Result<VoiceTelemetry, CommandError> {
    barge_in(runtime.inner(), edition_id, beat_id)
}

#[tauri::command]
pub fn voice_set_amplitude(
    runtime: State<'_, VoiceRuntime>,
    level: f32,
) -> Result<VoiceTelemetry, CommandError> {
    set_amplitude(runtime.inner(), level)
}

#[tauri::command]
pub fn voice_stop(runtime: State<'_, VoiceRuntime>) -> Result<VoiceTelemetry, CommandError> {
    stop(runtime.inner())
}

#[tauri::command]
pub async fn voice_synthesize_beat(
    app: tauri::AppHandle,
    text: String,
    language_code: String,
) -> std::result::Result<crate::sarvam::voice::SynthesizedVoiceAudio, &'static str> {
    crate::sarvam::voice::synthesize_beat(&app, &text, &language_code).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::{InterruptedPlayback, VoiceState};

    #[test]
    fn commands_drive_narration_barge_in_amplitude_and_stop() {
        let runtime = VoiceRuntime::default();
        assert_eq!(get_state(&runtime).unwrap().state, VoiceState::Idle);

        let started = start_narration(&runtime, "edition-1".into(), "beat-1".into()).unwrap();
        assert_eq!(started.state, VoiceState::Narrating);
        assert_eq!(started.cursor.unwrap().edition_id, "edition-1");

        assert_eq!(
            barge_in(&runtime, "edition-1".into(), "beat-2".into())
                .unwrap_err()
                .code,
            "invalid_cursor"
        );
        let interrupted = barge_in(&runtime, "edition-1".into(), "beat-1".into()).unwrap();
        assert_eq!(interrupted.state, VoiceState::Listening);
        assert!(interrupted.capture_active);
        assert!(matches!(
            interrupted.interrupted,
            Some(InterruptedPlayback {
                from_state: VoiceState::Narrating,
                ..
            })
        ));

        let amplified = set_amplitude(&runtime, 0.5).unwrap();
        assert_eq!(amplified.mic_amplitude, 0.5);
        assert_eq!(
            set_amplitude(&runtime, 1.5).unwrap_err().code,
            "invalid_amplitude"
        );
        assert_eq!(get_state(&runtime).unwrap().mic_amplitude, 0.5);

        let stopped = stop(&runtime).unwrap();
        assert_eq!(stopped.state, VoiceState::Idle);
        assert!(!stopped.capture_active);
        assert_eq!(stopped.mic_amplitude, 0.0);
        assert_eq!(
            set_amplitude(&runtime, 0.2).unwrap_err().code,
            "capture_inactive"
        );
        assert_eq!(
            barge_in(&runtime, "edition-1".into(), "beat-1".into())
                .unwrap_err()
                .code,
            "invalid_transition"
        );
    }
}
