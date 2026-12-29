//! Deterministic narration and thinking-session state machine.
//!
//! The session is a pure value type: it performs no I/O, spawns no tasks and
//! owns no audio devices. Every callback carries a token from the state entry
//! that produced it, so callbacks arriving after barge-in, pause, cancel,
//! edition switch or beat switch are rejected as stale instead of re-entering
//! a newer state.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fmt;

pub const MAX_ID_BYTES: usize = 256;
pub const MAX_TURN_TEXT_BYTES: usize = 8 * 1024;
pub const MAX_TRANSCRIPT_TURNS: usize = 12;
pub const MAX_PLAYBACK_OFFSET_MS: u32 = 24 * 60 * 60 * 1000;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BeatCursor {
    pub edition_id: String,
    pub beat_id: String,
}

impl BeatCursor {
    pub fn new(
        edition_id: impl Into<String>,
        beat_id: impl Into<String>,
    ) -> Result<Self, VoiceError> {
        let edition_id = edition_id.into();
        let beat_id = beat_id.into();
        validate_id(&edition_id)?;
        validate_id(&beat_id)?;
        Ok(Self {
            edition_id,
            beat_id,
        })
    }
}

fn validate_id(value: &str) -> Result<(), VoiceError> {
    if value.trim().is_empty() || value.len() > MAX_ID_BYTES || value.chars().any(char::is_control)
    {
        return Err(VoiceError::InvalidCursor);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceState {
    Idle,
    Narrating,
    Listening,
    Thinking,
    Speaking,
    Paused,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TurnSpeaker {
    Reader,
    GraceRead,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranscriptTurn {
    pub speaker: TurnSpeaker,
    pub text: String,
    pub cursor: BeatCursor,
    pub sequence: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybackPosition {
    pub beat_id: String,
    pub segment: u32,
    pub offset_ms: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlaybackToken(pub(crate) u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CaptureToken(pub(crate) u64);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterruptedPlayback {
    pub cursor: BeatCursor,
    pub position: PlaybackPosition,
    pub from_state: VoiceState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceFailure {
    Playback,
    Microphone,
    Speech,
    Session,
}

impl VoiceFailure {
    pub fn code(self) -> &'static str {
        match self {
            Self::Playback => "playback",
            Self::Microphone => "microphone",
            Self::Speech => "speech",
            Self::Session => "session",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::Playback => "Audio playback stopped unexpectedly.",
            Self::Microphone => "The microphone is unavailable.",
            Self::Speech => "Sarvam speech could not complete.",
            Self::Session => "The voice session stopped unexpectedly.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VoiceError {
    InvalidTransition,
    NoEdition,
    InvalidCursor,
    InvalidText,
    StalePlayback,
    StaleCapture,
    CaptureInactive,
    InvalidAmplitude,
    InvalidPosition,
    NoPlayback,
    NotPaused,
}

impl VoiceError {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidTransition => "invalid_transition",
            Self::NoEdition => "no_edition",
            Self::InvalidCursor => "invalid_cursor",
            Self::InvalidText => "invalid_text",
            Self::StalePlayback => "stale_playback",
            Self::StaleCapture => "stale_capture",
            Self::CaptureInactive => "capture_inactive",
            Self::InvalidAmplitude => "invalid_amplitude",
            Self::InvalidPosition => "invalid_position",
            Self::NoPlayback => "no_playback",
            Self::NotPaused => "not_paused",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidTransition => "That voice action is not available now.",
            Self::NoEdition => "Open an edition and beat before using voice.",
            Self::InvalidCursor => "The edition or beat reference is invalid.",
            Self::InvalidText => "The voice text is empty or too long.",
            Self::StalePlayback => "This playback callback belongs to an earlier turn.",
            Self::StaleCapture => "This microphone callback belongs to an earlier session.",
            Self::CaptureInactive => "The microphone is not active.",
            Self::InvalidAmplitude => "The microphone amplitude is out of range.",
            Self::InvalidPosition => "The playback position is out of range.",
            Self::NoPlayback => "There is no active playback.",
            Self::NotPaused => "The voice session is not paused.",
        }
    }
}

impl fmt::Display for VoiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for VoiceError {}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct VoiceTelemetry {
    pub state: VoiceState,
    pub cursor: Option<BeatCursor>,
    pub mic_amplitude: f32,
    pub capture_active: bool,
    pub active_spoken_beat_id: Option<String>,
    pub playback_position: Option<PlaybackPosition>,
    pub interrupted: Option<InterruptedPlayback>,
    pub partial_transcript: Option<String>,
    pub turns: Vec<TranscriptTurn>,
}

struct ActivePlayback {
    token: PlaybackToken,
    position: PlaybackPosition,
}

pub struct VoiceSession {
    state: VoiceState,
    cursor: Option<BeatCursor>,
    mic_amplitude: f32,
    capture_active: bool,
    capture_token: Option<CaptureToken>,
    playback: Option<ActivePlayback>,
    paused_from: Option<VoiceState>,
    paused_playback: Option<PlaybackPosition>,
    interrupted: Option<InterruptedPlayback>,
    partial_transcript: Option<String>,
    turns: VecDeque<TranscriptTurn>,
    next_sequence: u64,
    generation: u64,
    failure: Option<VoiceFailure>,
}

impl Default for VoiceSession {
    fn default() -> Self {
        Self {
            state: VoiceState::Idle,
            cursor: None,
            mic_amplitude: 0.0,
            capture_active: false,
            capture_token: None,
            playback: None,
            paused_from: None,
            paused_playback: None,
            interrupted: None,
            partial_transcript: None,
            turns: VecDeque::new(),
            next_sequence: 0,
            generation: 0,
            failure: None,
        }
    }
}

impl VoiceSession {
    pub fn new(cursor: BeatCursor) -> Self {
        Self {
            cursor: Some(cursor),
            ..Self::default()
        }
    }

    pub fn state(&self) -> VoiceState {
        self.state
    }

    pub fn cursor(&self) -> Option<&BeatCursor> {
        self.cursor.as_ref()
    }

    pub fn capture_active(&self) -> bool {
        self.capture_active
    }

    pub fn mic_amplitude(&self) -> f32 {
        self.mic_amplitude
    }

    pub fn failure(&self) -> Option<VoiceFailure> {
        self.failure
    }

    pub fn interrupted(&self) -> Option<&InterruptedPlayback> {
        self.interrupted.as_ref()
    }

    pub fn playback_position(&self) -> Option<&PlaybackPosition> {
        self.playback.as_ref().map(|playback| &playback.position)
    }

    pub fn active_playback_token(&self) -> Option<PlaybackToken> {
        self.playback.as_ref().map(|playback| playback.token)
    }

    pub fn active_capture_token(&self) -> Option<CaptureToken> {
        self.capture_token
    }

    pub fn telemetry(&self) -> VoiceTelemetry {
        VoiceTelemetry {
            state: self.state,
            cursor: self.cursor.clone(),
            mic_amplitude: self.mic_amplitude,
            capture_active: self.capture_active,
            active_spoken_beat_id: self
                .playback
                .as_ref()
                .map(|playback| playback.position.beat_id.clone()),
            playback_position: self
                .playback
                .as_ref()
                .map(|playback| playback.position.clone()),
            interrupted: self.interrupted.clone(),
            partial_transcript: self.partial_transcript.clone(),
            turns: self.turns.iter().cloned().collect(),
        }
    }

    fn bump(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.generation
    }

    fn require_cursor(&self) -> Result<&BeatCursor, VoiceError> {
        self.cursor.as_ref().ok_or(VoiceError::NoEdition)
    }

    fn teardown(&mut self) {
        self.playback = None;
        self.capture_active = false;
        self.capture_token = None;
        self.mic_amplitude = 0.0;
        self.partial_transcript = None;
        self.paused_from = None;
        self.paused_playback = None;
        self.bump();
    }

    fn push_turn(&mut self, speaker: TurnSpeaker, text: &str) -> Result<u64, VoiceError> {
        let cursor = self.require_cursor()?.clone();
        if self.turns.len() >= MAX_TRANSCRIPT_TURNS {
            self.turns.pop_front();
        }
        self.next_sequence = self.next_sequence.wrapping_add(1);
        let sequence = self.next_sequence;
        self.turns.push_back(TranscriptTurn {
            speaker,
            text: text.to_owned(),
            cursor,
            sequence,
        });
        Ok(sequence)
    }

    fn enter_listening(&mut self) -> CaptureToken {
        self.state = VoiceState::Listening;
        self.playback = None;
        self.paused_from = None;
        self.paused_playback = None;
        self.capture_active = true;
        self.mic_amplitude = 0.0;
        self.partial_transcript = None;
        let token = CaptureToken(self.bump());
        self.capture_token = Some(token);
        token
    }

    fn start_playback(&mut self, state: VoiceState, position: PlaybackPosition) -> PlaybackToken {
        self.state = state;
        self.capture_active = false;
        self.capture_token = None;
        self.mic_amplitude = 0.0;
        self.partial_transcript = None;
        self.paused_from = None;
        self.paused_playback = None;
        let token = PlaybackToken(self.bump());
        self.playback = Some(ActivePlayback { token, position });
        token
    }

    /// Explicitly open or switch the edition/beat cursor. Any active capture
    /// or playback is torn down before the new cursor takes effect.
    pub fn open_edition(&mut self, cursor: BeatCursor) {
        self.teardown();
        self.cursor = Some(cursor);
        self.state = VoiceState::Idle;
        self.interrupted = None;
        self.turns.clear();
        self.failure = None;
    }

    /// Switch to a new beat in the current edition. Active narration,
    /// listening, thinking and playback are torn down immediately.
    pub fn switch_beat(&mut self, beat_id: &str) -> Result<(), VoiceError> {
        let edition_id = self.require_cursor()?.edition_id.clone();
        let cursor = BeatCursor::new(edition_id, beat_id)?;
        self.switch_cursor(cursor);
        Ok(())
    }

    pub fn switch_cursor(&mut self, cursor: BeatCursor) {
        if self.cursor.as_ref() == Some(&cursor) {
            return;
        }
        self.open_edition(cursor);
    }

    /// Close the current edition and discard ephemeral session state.
    pub fn close_edition(&mut self) {
        self.teardown();
        self.cursor = None;
        self.state = VoiceState::Idle;
        self.interrupted = None;
        self.turns.clear();
        self.failure = None;
    }

    /// Cancel the active turn or session, retaining only the reading cursor.
    pub fn cancel(&mut self) {
        self.teardown();
        self.state = VoiceState::Idle;
        self.interrupted = None;
        self.turns.clear();
        self.failure = None;
    }

    pub fn start_narration(&mut self) -> Result<PlaybackToken, VoiceError> {
        let cursor = self.require_cursor()?.clone();
        if self.state != VoiceState::Idle {
            return Err(VoiceError::InvalidTransition);
        }
        self.interrupted = None;
        self.failure = None;
        Ok(self.start_playback(
            VoiceState::Narrating,
            PlaybackPosition {
                beat_id: cursor.beat_id,
                segment: 0,
                offset_ms: 0,
            },
        ))
    }

    /// Explicit reader opt-in to microphone capture.
    pub fn start_listening(&mut self) -> Result<CaptureToken, VoiceError> {
        self.require_cursor()?;
        if self.state != VoiceState::Idle {
            return Err(VoiceError::InvalidTransition);
        }
        self.interrupted = None;
        self.failure = None;
        Ok(self.enter_listening())
    }

    pub fn stop_listening(&mut self) -> Result<(), VoiceError> {
        if self.state != VoiceState::Listening {
            return Err(VoiceError::InvalidTransition);
        }
        self.teardown();
        self.state = VoiceState::Idle;
        Ok(())
    }

    /// Instant barge-in: cancel active narration or answer playback, record
    /// the interrupted beat/segment offset and begin explicit listening.
    pub fn barge_in(&mut self) -> Result<InterruptedPlayback, VoiceError> {
        if !matches!(self.state, VoiceState::Narrating | VoiceState::Speaking) {
            return Err(VoiceError::InvalidTransition);
        }
        let playback = self.playback.as_ref().ok_or(VoiceError::NoPlayback)?;
        let cursor = self.require_cursor()?.clone();
        let interrupted = InterruptedPlayback {
            cursor,
            position: playback.position.clone(),
            from_state: self.state,
        };
        self.interrupted = Some(interrupted.clone());
        self.enter_listening();
        Ok(interrupted)
    }

    pub fn pause(&mut self) -> Result<(), VoiceError> {
        let paused_from = self.state;
        if !matches!(
            paused_from,
            VoiceState::Narrating
                | VoiceState::Listening
                | VoiceState::Thinking
                | VoiceState::Speaking
        ) {
            return Err(VoiceError::InvalidTransition);
        }
        let paused_playback = self.playback.as_ref().map(|p| p.position.clone());
        self.teardown();
        self.paused_from = Some(paused_from);
        self.paused_playback = paused_playback;
        self.state = VoiceState::Paused;
        Ok(())
    }

    pub fn resume(&mut self) -> Result<(), VoiceError> {
        if self.state != VoiceState::Paused {
            return Err(VoiceError::InvalidTransition);
        }
        let previous = self.paused_from.ok_or(VoiceError::NotPaused)?;
        self.require_cursor()?;
        match previous {
            VoiceState::Narrating | VoiceState::Speaking => {
                let cursor = self.require_cursor()?.clone();
                let position = self.paused_playback.clone().unwrap_or(PlaybackPosition {
                    beat_id: cursor.beat_id,
                    segment: 0,
                    offset_ms: 0,
                });
                self.start_playback(previous, position);
            }
            VoiceState::Listening => {
                self.enter_listening();
            }
            VoiceState::Thinking => {
                self.teardown();
                self.state = VoiceState::Thinking;
            }
            _ => return Err(VoiceError::NotPaused),
        }
        Ok(())
    }

    pub fn submit_reader_turn(&mut self, text: &str) -> Result<u64, VoiceError> {
        if !matches!(self.state, VoiceState::Idle | VoiceState::Listening) {
            return Err(VoiceError::InvalidTransition);
        }
        self.require_cursor()?;
        let text = validate_turn_text(text)?;
        self.teardown();
        self.state = VoiceState::Thinking;
        self.push_turn(TurnSpeaker::Reader, &text)
    }

    pub fn on_partial_transcript(
        &mut self,
        token: CaptureToken,
        text: &str,
    ) -> Result<(), VoiceError> {
        if self.state != VoiceState::Listening || self.capture_token != Some(token) {
            return Err(VoiceError::StaleCapture);
        }
        let trimmed = text.trim();
        if trimmed.is_empty() {
            self.partial_transcript = None;
            return Ok(());
        }
        if trimmed.len() > MAX_TURN_TEXT_BYTES {
            return Err(VoiceError::InvalidText);
        }
        self.partial_transcript = Some(trimmed.to_owned());
        Ok(())
    }

    pub fn on_transcript_final(
        &mut self,
        token: CaptureToken,
        text: &str,
    ) -> Result<u64, VoiceError> {
        if self.state != VoiceState::Listening || self.capture_token != Some(token) {
            return Err(VoiceError::StaleCapture);
        }
        self.submit_reader_turn(text)
    }

    pub fn set_mic_amplitude(
        &mut self,
        token: CaptureToken,
        amplitude: f32,
    ) -> Result<(), VoiceError> {
        if self.state != VoiceState::Listening || self.capture_token != Some(token) {
            return Err(VoiceError::StaleCapture);
        }
        if !self.capture_active {
            return Err(VoiceError::CaptureInactive);
        }
        if !amplitude.is_finite() || !(0.0..=1.0).contains(&amplitude) {
            return Err(VoiceError::InvalidAmplitude);
        }
        self.mic_amplitude = amplitude;
        Ok(())
    }

    pub fn begin_speaking(&mut self, text: &str) -> Result<PlaybackToken, VoiceError> {
        if self.state != VoiceState::Thinking {
            return Err(VoiceError::InvalidTransition);
        }
        let cursor = self.require_cursor()?.clone();
        let text = validate_turn_text(text)?;
        self.interrupted = None;
        let token = self.start_playback(
            VoiceState::Speaking,
            PlaybackPosition {
                beat_id: cursor.beat_id,
                segment: 0,
                offset_ms: 0,
            },
        );
        self.push_turn(TurnSpeaker::GraceRead, &text)?;
        Ok(token)
    }

    pub fn report_playback_position(
        &mut self,
        token: PlaybackToken,
        segment: u32,
        offset_ms: u32,
    ) -> Result<PlaybackPosition, VoiceError> {
        if !matches!(self.state, VoiceState::Narrating | VoiceState::Speaking)
            || self.playback.as_ref().map(|p| p.token) != Some(token)
        {
            return Err(VoiceError::StalePlayback);
        }
        if offset_ms > MAX_PLAYBACK_OFFSET_MS {
            return Err(VoiceError::InvalidPosition);
        }
        let cursor = self.require_cursor()?.clone();
        let position = PlaybackPosition {
            beat_id: cursor.beat_id,
            segment,
            offset_ms,
        };
        if let Some(playback) = self.playback.as_mut() {
            playback.position = position.clone();
        }
        Ok(position)
    }

    pub fn on_playback_completed(&mut self, token: PlaybackToken) -> Result<(), VoiceError> {
        if !matches!(self.state, VoiceState::Narrating | VoiceState::Speaking)
            || self.playback.as_ref().map(|p| p.token) != Some(token)
        {
            return Err(VoiceError::StalePlayback);
        }
        self.teardown();
        self.state = VoiceState::Idle;
        Ok(())
    }

    pub fn on_playback_failed(
        &mut self,
        token: PlaybackToken,
        failure: VoiceFailure,
    ) -> Result<(), VoiceError> {
        if !matches!(self.state, VoiceState::Narrating | VoiceState::Speaking)
            || self.playback.as_ref().map(|p| p.token) != Some(token)
        {
            return Err(VoiceError::StalePlayback);
        }
        self.fail(failure);
        Ok(())
    }

    pub fn fail(&mut self, failure: VoiceFailure) {
        self.teardown();
        self.state = VoiceState::Error;
        self.failure = Some(failure);
    }

    pub fn clear_error(&mut self) -> Result<(), VoiceError> {
        if self.state != VoiceState::Error {
            return Err(VoiceError::InvalidTransition);
        }
        self.teardown();
        self.state = VoiceState::Idle;
        self.failure = None;
        Ok(())
    }
}

fn validate_turn_text(text: &str) -> Result<String, VoiceError> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_TURN_TEXT_BYTES || trimmed.contains('\0') {
        return Err(VoiceError::InvalidText);
    }
    Ok(trimmed.to_owned())
}
