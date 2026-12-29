#[path = "../src/voice/mod.rs"]
mod voice;

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use voice::{
    BeatCursor, CaptureToken, HttpMethod, InterruptedPlayback, MAX_HTTP_TIMEOUT_MS, MAX_ID_BYTES,
    MAX_PLAYBACK_OFFSET_MS, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, MAX_STT_AUDIO_BYTES,
    MAX_STT_DURATION_MS, MAX_THINKING_CONTEXT_BYTES, MAX_THINKING_DURATION_MS,
    MAX_THINKING_QUERY_BYTES, MAX_THINKING_REQUEST_BYTES, MAX_THINKING_RESPONSE_BYTES,
    MAX_TRANSCRIPT_BYTES, MAX_TRANSCRIPT_TURNS, MAX_TTS_AUDIO_BYTES, MAX_TTS_DURATION_MS,
    MAX_TTS_REQUEST_BYTES, MAX_TTS_TEXT_CHARS, MAX_TURN_TEXT_BYTES, PlaybackPosition,
    PlaybackToken, RetryDirective, SARVAM_HOST, SpeechBody, SpeechEndpoint, SpeechError,
    SpeechReply, SpeechRequest, SttMode, SttPayload, ThinkingTurnPayload, TranscriptTurn,
    TransportFailure, TtsPayload, TurnSpeaker, VoiceError, VoiceFailure, VoiceSession, VoiceState,
    VoiceTelemetry, decode_response, frame_stt, frame_thinking_turn, frame_tts, retry_directive,
    validate_endpoint_url,
};

fn cursor(edition_id: &str, beat_id: &str) -> BeatCursor {
    BeatCursor::new(edition_id, beat_id).unwrap()
}

fn new_session() -> VoiceSession {
    VoiceSession::new(cursor("edition-1", "beat-1"))
}

fn listen(session: &mut VoiceSession) -> CaptureToken {
    session.start_listening().unwrap()
}

#[test]
fn valid_state_transitions_and_cursor_binding() {
    let mut session = new_session();
    let telemetry: VoiceTelemetry = session.telemetry();
    assert_eq!(telemetry.state, VoiceState::Idle);
    assert_eq!(session.cursor(), Some(&cursor("edition-1", "beat-1")));
    assert!(!session.capture_active());
    assert_eq!(session.mic_amplitude(), 0.0);
    assert!(session.active_playback_token().is_none());
    assert!(session.active_capture_token().is_none());

    let narration = session.start_narration().unwrap();
    assert_eq!(session.state(), VoiceState::Narrating);
    assert!(!session.capture_active());
    let position: PlaybackPosition = session.report_playback_position(narration, 2, 450).unwrap();
    assert_eq!(
        position,
        PlaybackPosition {
            beat_id: "beat-1".into(),
            segment: 2,
            offset_ms: 450,
        }
    );
    let telemetry = session.telemetry();
    assert_eq!(telemetry.active_spoken_beat_id.as_deref(), Some("beat-1"));
    assert_eq!(telemetry.playback_position, Some(position.clone()));

    session.pause().unwrap();
    assert_eq!(session.state(), VoiceState::Paused);
    assert!(session.active_playback_token().is_none());
    assert_eq!(
        session.on_playback_completed(narration),
        Err(VoiceError::StalePlayback)
    );
    session.resume().unwrap();
    assert_eq!(session.state(), VoiceState::Narrating);
    let resumed = session.active_playback_token().unwrap();
    assert_ne!(resumed, narration);
    assert_eq!(session.playback_position(), Some(&position));
    session.on_playback_completed(resumed).unwrap();
    assert_eq!(session.state(), VoiceState::Idle);
    assert!(session.playback_position().is_none());

    let capture = listen(&mut session);
    assert_eq!(session.state(), VoiceState::Listening);
    assert!(session.capture_active());
    assert_eq!(session.active_capture_token(), Some(capture));
    session.set_mic_amplitude(capture, 0.5).unwrap();
    assert_eq!(session.mic_amplitude(), 0.5);
    session
        .on_partial_transcript(capture, "  partial question ")
        .unwrap();
    assert_eq!(
        session.telemetry().partial_transcript.as_deref(),
        Some("partial question")
    );
    let sequence = session
        .on_transcript_final(capture, "  What is the claim?  ")
        .unwrap();
    assert!(sequence > 0);
    assert_eq!(session.state(), VoiceState::Thinking);
    assert!(!session.capture_active());
    assert_eq!(session.mic_amplitude(), 0.0);
    assert!(session.telemetry().partial_transcript.is_none());
    let turns: Vec<TranscriptTurn> = session.telemetry().turns;
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].speaker, TurnSpeaker::Reader);
    assert_eq!(turns[0].text, "What is the claim?");
    assert_eq!(turns[0].cursor, cursor("edition-1", "beat-1"));

    let speaking = session.begin_speaking("It is a claim.").unwrap();
    assert_eq!(session.state(), VoiceState::Speaking);
    assert_eq!(
        session.telemetry().active_spoken_beat_id.as_deref(),
        Some("beat-1")
    );
    let turns = session.telemetry().turns;
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[1].speaker, TurnSpeaker::GraceRead);
    session.on_playback_completed(speaking).unwrap();
    assert_eq!(session.state(), VoiceState::Idle);

    // Text access works without opening the microphone.
    session.submit_reader_turn("text turn from idle").unwrap();
    assert_eq!(session.state(), VoiceState::Thinking);
    assert!(!session.capture_active());
    session.pause().unwrap();
    assert_eq!(session.state(), VoiceState::Paused);
    session.resume().unwrap();
    assert_eq!(session.state(), VoiceState::Thinking);
    let speaking = session.begin_speaking("reply").unwrap();
    session.pause().unwrap();
    session.resume().unwrap();
    assert_eq!(session.state(), VoiceState::Speaking);
    let resumed_speaking = session.active_playback_token().unwrap();
    assert_ne!(resumed_speaking, speaking);
    assert_eq!(
        session.on_playback_completed(speaking),
        Err(VoiceError::StalePlayback)
    );
    session.on_playback_completed(resumed_speaking).unwrap();

    // Pausing listening tears capture down; resume is a new explicit opt-in.
    let capture = listen(&mut session);
    session.set_mic_amplitude(capture, 0.25).unwrap();
    session.pause().unwrap();
    assert_eq!(session.state(), VoiceState::Paused);
    assert!(!session.capture_active());
    assert_eq!(session.mic_amplitude(), 0.0);
    assert_eq!(
        session.set_mic_amplitude(capture, 0.5),
        Err(VoiceError::StaleCapture)
    );
    session.resume().unwrap();
    assert_eq!(session.state(), VoiceState::Listening);
    assert!(session.capture_active());
    let resumed_capture = session.active_capture_token().unwrap();
    assert_ne!(resumed_capture, capture);
    session.stop_listening().unwrap();
    assert_eq!(session.state(), VoiceState::Idle);
    assert!(!session.capture_active());

    session.fail(VoiceFailure::Speech);
    assert_eq!(session.state(), VoiceState::Error);
    assert_eq!(session.failure(), Some(VoiceFailure::Speech));
    assert_eq!(session.failure().unwrap().code(), "speech");
    assert!(!session.failure().unwrap().message().is_empty());
    assert_eq!(
        format!("{}", VoiceError::NoEdition),
        VoiceError::NoEdition.message()
    );
    assert_eq!(VoiceError::InvalidTransition.code(), "invalid_transition");
    session.clear_error().unwrap();
    assert_eq!(session.state(), VoiceState::Idle);
    assert_eq!(session.failure(), None);

    let token = session.start_narration().unwrap();
    session
        .on_playback_failed(token, VoiceFailure::Playback)
        .unwrap();
    assert_eq!(session.state(), VoiceState::Error);
    assert_eq!(session.failure(), Some(VoiceFailure::Playback));
    session.clear_error().unwrap();

    let _capture = listen(&mut session);
    session.submit_reader_turn("ephemeral turn").unwrap();
    assert!(!session.telemetry().turns.is_empty());
    session.cancel();
    assert_eq!(session.state(), VoiceState::Idle);
    assert!(!session.capture_active());
    assert!(session.telemetry().turns.is_empty());
    assert!(session.interrupted().is_none());

    session.close_edition();
    assert_eq!(session.cursor(), None);
    assert_eq!(session.state(), VoiceState::Idle);
    assert_eq!(session.start_narration(), Err(VoiceError::NoEdition));
}

#[test]
fn invalid_state_transitions_are_rejected_without_mutation() {
    let mut session = new_session();

    // Obtain real tokens for stale-callback checks, then return to Idle.
    let stale_playback: PlaybackToken = session.start_narration().unwrap();
    session.cancel();
    let stale_capture: CaptureToken = listen(&mut session);
    session.stop_listening().unwrap();

    assert_eq!(session.state(), VoiceState::Idle);
    assert_eq!(session.pause(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.resume(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.stop_listening(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.clear_error(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.barge_in(), Err(VoiceError::InvalidTransition));
    assert_eq!(
        session.begin_speaking("not thinking"),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(
        session.on_playback_completed(stale_playback),
        Err(VoiceError::StalePlayback)
    );
    assert_eq!(
        session.report_playback_position(stale_playback, 0, 0),
        Err(VoiceError::StalePlayback)
    );
    assert_eq!(
        session.on_playback_failed(stale_playback, VoiceFailure::Playback),
        Err(VoiceError::StalePlayback)
    );
    assert_eq!(
        session.set_mic_amplitude(stale_capture, 0.5),
        Err(VoiceError::StaleCapture)
    );
    assert_eq!(
        session.on_partial_transcript(stale_capture, "late"),
        Err(VoiceError::StaleCapture)
    );
    assert_eq!(
        session.on_transcript_final(stale_capture, "late"),
        Err(VoiceError::StaleCapture)
    );
    assert_eq!(session.state(), VoiceState::Idle);

    // Listening rejects narration, duplicate listening, barge-in and turns.
    let capture = listen(&mut session);
    assert_eq!(
        session.start_narration(),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(
        session.start_listening(),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(
        session.begin_speaking("not thinking"),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(session.resume(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.clear_error(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.barge_in(), Err(VoiceError::InvalidTransition));
    assert_eq!(
        session.on_transcript_final(stale_capture, "wrong token"),
        Err(VoiceError::StaleCapture)
    );
    assert_eq!(
        session.report_playback_position(stale_playback, 0, 0),
        Err(VoiceError::StalePlayback)
    );
    assert_eq!(session.state(), VoiceState::Listening);
    assert_eq!(session.active_capture_token(), Some(capture));

    // Thinking rejects narration, listening, stop, barge-in and stale playback.
    session.submit_reader_turn("question").unwrap();
    assert_eq!(session.state(), VoiceState::Thinking);
    assert_eq!(
        session.start_narration(),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(
        session.start_listening(),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(session.stop_listening(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.barge_in(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.resume(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.clear_error(), Err(VoiceError::InvalidTransition));
    assert_eq!(
        session.on_playback_completed(stale_playback),
        Err(VoiceError::StalePlayback)
    );
    assert_eq!(session.state(), VoiceState::Thinking);

    // Narrating rejects listening, turn submission, resume and invalid positions.
    let token = session.begin_speaking("answer").unwrap();
    session.on_playback_completed(token).unwrap();
    let narration = session.start_narration().unwrap();
    assert_eq!(
        session.start_listening(),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(session.stop_listening(), Err(VoiceError::InvalidTransition));
    assert_eq!(
        session.submit_reader_turn("not listening"),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(
        session.begin_speaking("not thinking"),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(session.resume(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.clear_error(), Err(VoiceError::InvalidTransition));
    assert_eq!(
        session.report_playback_position(narration, 0, MAX_PLAYBACK_OFFSET_MS + 1),
        Err(VoiceError::InvalidPosition)
    );
    assert_eq!(session.state(), VoiceState::Narrating);
    assert_eq!(session.playback_position().unwrap().offset_ms, 0);
    session.cancel();

    // Speaking rejects starting another session or submitting a raw turn.
    let _ = listen(&mut session);
    session.submit_reader_turn("question").unwrap();
    let speaking = session.begin_speaking("answer").unwrap();
    assert_eq!(
        session.start_narration(),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(
        session.start_listening(),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(session.stop_listening(), Err(VoiceError::InvalidTransition));
    assert_eq!(
        session.submit_reader_turn("not listening"),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(
        session.begin_speaking("duplicate"),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(session.resume(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.clear_error(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.state(), VoiceState::Speaking);

    // Paused rejects everything except resume.
    session.pause().unwrap();
    assert_eq!(session.state(), VoiceState::Paused);
    assert_eq!(
        session.start_narration(),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(
        session.start_listening(),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(session.stop_listening(), Err(VoiceError::InvalidTransition));
    assert_eq!(
        session.submit_reader_turn("not listening"),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(
        session.begin_speaking("not thinking"),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(session.barge_in(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.pause(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.clear_error(), Err(VoiceError::InvalidTransition));
    assert_eq!(
        session.on_playback_completed(speaking),
        Err(VoiceError::StalePlayback)
    );
    session.resume().unwrap();
    assert_eq!(session.state(), VoiceState::Speaking);
    session.cancel();

    // Error rejects active actions and only accepts clear_error.
    session.fail(VoiceFailure::Session);
    assert_eq!(session.state(), VoiceState::Error);
    assert_eq!(
        session.start_narration(),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(
        session.start_listening(),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(session.stop_listening(), Err(VoiceError::InvalidTransition));
    assert_eq!(
        session.submit_reader_turn("no"),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(
        session.begin_speaking("no"),
        Err(VoiceError::InvalidTransition)
    );
    assert_eq!(session.barge_in(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.pause(), Err(VoiceError::InvalidTransition));
    assert_eq!(session.resume(), Err(VoiceError::InvalidTransition));
    session.clear_error().unwrap();
    assert_eq!(session.state(), VoiceState::Idle);

    // Cursor validation and unbound sessions.
    assert_eq!(BeatCursor::new("", "b"), Err(VoiceError::InvalidCursor));
    assert_eq!(BeatCursor::new("e", "  "), Err(VoiceError::InvalidCursor));
    assert_eq!(
        BeatCursor::new("e", "b\ncontrol"),
        Err(VoiceError::InvalidCursor)
    );
    assert_eq!(
        BeatCursor::new("e", "b".repeat(MAX_ID_BYTES + 1)),
        Err(VoiceError::InvalidCursor)
    );
    let mut unbound = VoiceSession::default();
    assert_eq!(unbound.start_narration(), Err(VoiceError::NoEdition));
    assert_eq!(unbound.start_listening(), Err(VoiceError::NoEdition));
    assert_eq!(
        unbound.submit_reader_turn("text"),
        Err(VoiceError::NoEdition)
    );
    assert_eq!(unbound.switch_beat("beat-2"), Err(VoiceError::NoEdition));
    unbound.open_edition(cursor("edition-1", "beat-1"));
    assert_eq!(unbound.switch_beat(""), Err(VoiceError::InvalidCursor));
    assert_eq!(unbound.state(), VoiceState::Idle);
    assert_eq!(unbound.cursor(), Some(&cursor("edition-1", "beat-1")));
}

#[test]
fn instant_barge_in_cancels_playback_and_rejects_stale_callbacks() {
    let mut session = new_session();
    let _ = listen(&mut session);
    session.submit_reader_turn("question").unwrap();
    let token = session.begin_speaking("answer").unwrap();
    session.report_playback_position(token, 1, 250).unwrap();
    let interrupted: InterruptedPlayback = session.barge_in().unwrap();
    assert_eq!(interrupted.cursor, cursor("edition-1", "beat-1"));
    assert_eq!(
        interrupted.position,
        PlaybackPosition {
            beat_id: "beat-1".into(),
            segment: 1,
            offset_ms: 250,
        }
    );
    assert_eq!(interrupted.from_state, VoiceState::Speaking);
    assert_eq!(session.state(), VoiceState::Listening);
    assert!(session.capture_active());
    assert!(session.active_playback_token().is_none());
    assert!(session.playback_position().is_none());
    assert_eq!(session.telemetry().active_spoken_beat_id, None);
    assert_eq!(session.interrupted(), Some(&interrupted));
    let capture = session.active_capture_token().unwrap();
    assert_eq!(
        session.on_playback_completed(token),
        Err(VoiceError::StalePlayback)
    );
    assert_eq!(
        session.report_playback_position(token, 2, 300),
        Err(VoiceError::StalePlayback)
    );
    assert_eq!(
        session.on_playback_failed(token, VoiceFailure::Playback),
        Err(VoiceError::StalePlayback)
    );
    assert_eq!(session.state(), VoiceState::Listening);
    assert!(session.capture_active());
    assert_eq!(session.active_capture_token(), Some(capture));
    let turns_before = session.telemetry().turns.len();
    assert_eq!(
        session.on_playback_completed(token),
        Err(VoiceError::StalePlayback)
    );
    assert_eq!(session.telemetry().turns.len(), turns_before);
    session.set_mic_amplitude(capture, 0.75).unwrap();
    session.on_transcript_final(capture, "follow up").unwrap();
    assert_eq!(session.state(), VoiceState::Thinking);
    assert_eq!(
        session.on_transcript_final(capture, "late duplicate"),
        Err(VoiceError::StaleCapture)
    );

    // Barge-in during narration records the interrupted segment and yields.
    let mut session = VoiceSession::new(cursor("edition-2", "beat-2"));
    let token = session.start_narration().unwrap();
    session.report_playback_position(token, 3, 900).unwrap();
    let interrupted = session.barge_in().unwrap();
    assert_eq!(interrupted.from_state, VoiceState::Narrating);
    assert_eq!(interrupted.position.beat_id, "beat-2");
    assert_eq!(interrupted.position.segment, 3);
    assert_eq!(interrupted.position.offset_ms, 900);
    assert_eq!(session.state(), VoiceState::Listening);
    assert!(session.capture_active());
    assert_eq!(
        session.on_playback_completed(token),
        Err(VoiceError::StalePlayback)
    );
    assert_eq!(session.state(), VoiceState::Listening);
    assert!(session.capture_active());

    // Barge-in before any position report records the beat start.
    let mut session = new_session();
    let _ = listen(&mut session);
    session.submit_reader_turn("question").unwrap();
    let token = session.begin_speaking("answer").unwrap();
    let interrupted = session.barge_in().unwrap();
    assert_eq!(
        interrupted.position,
        PlaybackPosition {
            beat_id: "beat-1".into(),
            segment: 0,
            offset_ms: 0,
        }
    );
    assert_eq!(
        session.on_playback_completed(token),
        Err(VoiceError::StalePlayback)
    );
    assert_eq!(session.state(), VoiceState::Listening);
}

#[test]
fn edition_and_beat_switch_tears_down_capture_and_playback() {
    let mut session = new_session();
    let capture = listen(&mut session);
    session.set_mic_amplitude(capture, 0.6).unwrap();
    session.on_partial_transcript(capture, "draft").unwrap();
    session.submit_reader_turn("question").unwrap();
    let playback = session.begin_speaking("answer").unwrap();
    session.switch_beat("beat-2").unwrap();
    assert_eq!(session.state(), VoiceState::Idle);
    assert_eq!(session.cursor(), Some(&cursor("edition-1", "beat-2")));
    assert!(!session.capture_active());
    assert_eq!(session.mic_amplitude(), 0.0);
    assert!(session.active_playback_token().is_none());
    assert!(session.telemetry().turns.is_empty());
    assert!(session.telemetry().partial_transcript.is_none());
    assert_eq!(
        session.on_playback_completed(playback),
        Err(VoiceError::StalePlayback)
    );
    assert_eq!(
        session.on_transcript_final(capture, "late"),
        Err(VoiceError::StaleCapture)
    );
    assert_eq!(
        session.set_mic_amplitude(capture, 0.2),
        Err(VoiceError::StaleCapture)
    );

    // Beat switch during active listening tears the microphone down immediately.
    let mut session = new_session();
    let capture = listen(&mut session);
    session.set_mic_amplitude(capture, 0.4).unwrap();
    session.switch_beat("beat-9").unwrap();
    assert_eq!(session.cursor(), Some(&cursor("edition-1", "beat-9")));
    assert_eq!(session.state(), VoiceState::Idle);
    assert!(!session.capture_active());
    assert_eq!(session.mic_amplitude(), 0.0);
    assert!(session.active_capture_token().is_none());
    assert_eq!(
        session.on_partial_transcript(capture, "late"),
        Err(VoiceError::StaleCapture)
    );

    // Switching edition tears down an active session.
    let mut session = new_session();
    let capture = listen(&mut session);
    session.set_mic_amplitude(capture, 0.5).unwrap();
    session.open_edition(cursor("edition-2", "beat-7"));
    assert_eq!(session.cursor(), Some(&cursor("edition-2", "beat-7")));
    assert_eq!(session.state(), VoiceState::Idle);
    assert!(!session.capture_active());
    assert_eq!(session.mic_amplitude(), 0.0);
    assert_eq!(
        session.on_partial_transcript(capture, "late"),
        Err(VoiceError::StaleCapture)
    );

    let mut session = new_session();
    let capture = listen(&mut session);
    session.switch_cursor(cursor("edition-1", "beat-3"));
    assert_eq!(session.cursor(), Some(&cursor("edition-1", "beat-3")));
    assert!(!session.capture_active());
    assert_eq!(
        session.on_transcript_final(capture, "late"),
        Err(VoiceError::StaleCapture)
    );

    // Closing the edition removes the cursor and all capture state.
    let mut session = new_session();
    let capture = listen(&mut session);
    session.close_edition();
    assert_eq!(session.cursor(), None);
    assert_eq!(session.state(), VoiceState::Idle);
    assert!(!session.capture_active());
    assert!(session.active_capture_token().is_none());
    assert_eq!(
        session.on_transcript_final(capture, "late"),
        Err(VoiceError::StaleCapture)
    );
    assert_eq!(session.start_listening(), Err(VoiceError::NoEdition));
}

#[test]
fn zero_ambient_capture_is_enforced_across_states() {
    let mut session = new_session();
    assert!(!session.capture_active());
    assert!(session.active_capture_token().is_none());

    let capture = listen(&mut session);
    session.set_mic_amplitude(capture, 0.9).unwrap();
    assert!(session.capture_active());
    session.stop_listening().unwrap();
    assert!(!session.capture_active());
    assert_eq!(session.mic_amplitude(), 0.0);
    assert!(session.active_capture_token().is_none());
    assert_eq!(
        session.set_mic_amplitude(capture, 0.5),
        Err(VoiceError::StaleCapture)
    );
    assert_eq!(
        session.on_partial_transcript(capture, "late"),
        Err(VoiceError::StaleCapture)
    );
    assert_eq!(
        session.on_transcript_final(capture, "late"),
        Err(VoiceError::StaleCapture)
    );

    let _narration = session.start_narration().unwrap();
    assert!(!session.capture_active());
    assert_eq!(
        session.set_mic_amplitude(capture, 0.5),
        Err(VoiceError::StaleCapture)
    );
    session.pause().unwrap();
    assert!(!session.capture_active());
    session.resume().unwrap();
    let resumed = session.active_playback_token().unwrap();
    session.on_playback_completed(resumed).unwrap();

    session.submit_reader_turn("text").unwrap();
    assert!(!session.capture_active());
    let _speaking = session.begin_speaking("reply").unwrap();
    assert!(!session.capture_active());
    session.pause().unwrap();
    assert!(!session.capture_active());
    session.resume().unwrap();
    assert!(!session.capture_active());

    session.fail(VoiceFailure::Microphone);
    assert!(!session.capture_active());
    assert_eq!(session.mic_amplitude(), 0.0);
    session.cancel();
    assert!(!session.capture_active());
    assert_eq!(session.mic_amplitude(), 0.0);

    // A stale capture token from an earlier opt-in cannot inject amplitude or text.
    let mut session = new_session();
    let stale = listen(&mut session);
    session.stop_listening().unwrap();
    let capture = listen(&mut session);
    assert_ne!(stale, capture);
    assert_eq!(
        session.set_mic_amplitude(stale, 0.7),
        Err(VoiceError::StaleCapture)
    );
    assert_eq!(session.mic_amplitude(), 0.0);
    assert_eq!(
        session.on_partial_transcript(stale, "foreign"),
        Err(VoiceError::StaleCapture)
    );
    assert_eq!(
        session.on_transcript_final(stale, "foreign"),
        Err(VoiceError::StaleCapture)
    );
    assert_eq!(session.state(), VoiceState::Listening);
    assert!(session.capture_active());
    assert_eq!(session.active_capture_token(), Some(capture));
    assert!(session.telemetry().turns.is_empty());
}

#[test]
fn mic_amplitude_validates_finite_normalized_bounds() {
    let mut session = new_session();
    let capture = listen(&mut session);
    for value in [0.0_f32, 0.25, 0.5, 1.0] {
        session.set_mic_amplitude(capture, value).unwrap();
        assert_eq!(session.mic_amplitude(), value);
        assert_eq!(session.telemetry().mic_amplitude, value);
        assert!(session.mic_amplitude().is_finite());
        assert!((0.0..=1.0).contains(&session.mic_amplitude()));
    }
    session.set_mic_amplitude(capture, 0.5).unwrap();
    for invalid in [
        -0.001_f32,
        1.001,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        assert_eq!(
            session.set_mic_amplitude(capture, invalid),
            Err(VoiceError::InvalidAmplitude)
        );
        assert_eq!(session.mic_amplitude(), 0.5);
        assert_eq!(session.telemetry().mic_amplitude, 0.5);
    }
}

#[test]
fn transcript_history_and_turn_text_are_bounded() {
    let mut session = new_session();
    for index in 0..MAX_TRANSCRIPT_TURNS {
        let capture = listen(&mut session);
        session
            .on_transcript_final(capture, &format!("question {index}"))
            .unwrap();
        let token = session.begin_speaking(&format!("answer {index}")).unwrap();
        session.on_playback_completed(token).unwrap();
    }
    let turns = session.telemetry().turns;
    assert_eq!(turns.len(), MAX_TRANSCRIPT_TURNS);
    assert!(
        turns
            .windows(2)
            .all(|pair| pair[0].sequence < pair[1].sequence)
    );
    let expected = format!("answer {}", MAX_TRANSCRIPT_TURNS - 1);
    assert!(turns.iter().any(|turn| turn.text == expected));
    assert!(
        turns
            .iter()
            .all(|turn| turn.cursor == cursor("edition-1", "beat-1"))
    );

    assert_eq!(
        session.submit_reader_turn("   "),
        Err(VoiceError::InvalidText)
    );
    assert_eq!(
        session.submit_reader_turn(&"x".repeat(MAX_TURN_TEXT_BYTES + 1)),
        Err(VoiceError::InvalidText)
    );
    assert_eq!(
        session.submit_reader_turn("bad\0text"),
        Err(VoiceError::InvalidText)
    );
    assert_eq!(session.state(), VoiceState::Idle);

    let sequence = session.submit_reader_turn("  trimmed  ").unwrap();
    assert!(sequence > 0);
    let turns = session.telemetry().turns;
    assert_eq!(turns.len(), MAX_TRANSCRIPT_TURNS);
    assert_eq!(turns.last().unwrap().text, "trimmed");
    assert_eq!(turns.last().unwrap().speaker, TurnSpeaker::Reader);
    assert_eq!(session.begin_speaking("  "), Err(VoiceError::InvalidText));
    assert_eq!(
        session.begin_speaking(&"y".repeat(MAX_TURN_TEXT_BYTES + 1)),
        Err(VoiceError::InvalidText)
    );
    assert_eq!(session.state(), VoiceState::Thinking);
    let token = session.begin_speaking("ok").unwrap();
    assert_eq!(session.state(), VoiceState::Speaking);
    session.cancel();
    assert!(session.telemetry().turns.is_empty());
    assert_eq!(session.state(), VoiceState::Idle);
    let _ = token;
}

#[test]
fn https_allowlist_rejects_unsafe_urls() {
    for endpoint in [
        SpeechEndpoint::SpeechToText,
        SpeechEndpoint::TextToSpeech,
        SpeechEndpoint::ThinkingTurn,
    ] {
        let url = endpoint.url();
        assert!(url.starts_with(&format!("https://{SARVAM_HOST}/")));
        validate_endpoint_url(endpoint, url).unwrap();
    }
    let stt = SpeechEndpoint::SpeechToText;
    for bad in [
        "http://api.sarvam.ai/speech-to-text",
        "wss://api.sarvam.ai/speech-to-text",
        "https://api.sarvam.ai.evil.example/speech-to-text",
        "https://evil.example/speech-to-text",
        "https://api.sarvam.ai@evil.example/speech-to-text",
        "https://user:pass@api.sarvam.ai/speech-to-text",
        "https://api.sarvam.ai:8443/speech-to-text",
        "https://api.sarvam.ai/speech-to-text/../x",
        "https://api.sarvam.ai/speech-to-text?x=1",
        "https://api.sarvam.ai/speech-to-text#fragment",
        "https://api.sarvam.ai/",
        "https://api.sarvam.ai/v2/chat/completions",
        "not a url",
    ] {
        assert_eq!(
            validate_endpoint_url(stt, bad),
            Err(SpeechError::InvalidEndpoint),
            "{bad}"
        );
    }
    assert_eq!(
        validate_endpoint_url(
            SpeechEndpoint::TextToSpeech,
            SpeechEndpoint::SpeechToText.url()
        ),
        Err(SpeechError::InvalidEndpoint)
    );
    assert_eq!(
        validate_endpoint_url(
            SpeechEndpoint::ThinkingTurn,
            SpeechEndpoint::TextToSpeech.url()
        ),
        Err(SpeechError::InvalidEndpoint)
    );
}

#[test]
fn stt_tts_and_thinking_payload_ceilings() {
    let stt_payload = SttPayload {
        language: "auto".into(),
        mode: SttMode::Codemix,
        audio: vec![0u8; 320],
        duration_ms: 10,
    };
    let request: SpeechRequest = frame_stt(&stt_payload).unwrap();
    assert_eq!(request.endpoint, SpeechEndpoint::SpeechToText);
    assert_eq!(request.method, HttpMethod::Post);
    assert_eq!(request.url, "https://api.sarvam.ai/speech-to-text");
    assert_eq!(request.timeout_ms, MAX_HTTP_TIMEOUT_MS);
    assert_eq!(request.retry, RetryDirective::Never);
    assert_eq!(request.max_response_bytes, MAX_RESPONSE_BYTES);
    match &request.body {
        SpeechBody::Audio {
            metadata_json,
            audio,
        } => {
            assert_eq!(audio, &stt_payload.audio);
            let metadata: serde_json::Value = serde_json::from_slice(metadata_json).unwrap();
            assert_eq!(metadata["language_code"], "auto");
            assert_eq!(metadata["mode"], "codemix");
            assert_eq!(metadata["duration_ms"], 10);
        }
        SpeechBody::Json(_) => panic!("STT must frame audio separately"),
    }
    assert!(request.body.byte_len() <= MAX_REQUEST_BYTES);

    let mut payload = stt_payload.clone();
    payload.audio = Vec::new();
    assert_eq!(frame_stt(&payload), Err(SpeechError::InvalidRequest));
    let mut payload = stt_payload.clone();
    payload.audio = vec![0u8; MAX_STT_AUDIO_BYTES + 1];
    assert_eq!(frame_stt(&payload), Err(SpeechError::PayloadTooLarge));
    let mut payload = stt_payload.clone();
    payload.duration_ms = 0;
    assert_eq!(frame_stt(&payload), Err(SpeechError::DurationExceeded));
    let mut payload = stt_payload.clone();
    payload.duration_ms = MAX_STT_DURATION_MS + 1;
    assert_eq!(frame_stt(&payload), Err(SpeechError::DurationExceeded));
    let mut payload = stt_payload.clone();
    payload.language = "xx-IN".into();
    assert_eq!(frame_stt(&payload), Err(SpeechError::UnsupportedLanguage));
    let mut payload = stt_payload;
    payload.mode = SttMode::Transcribe;
    assert_eq!(
        frame_stt(&payload).unwrap().endpoint,
        SpeechEndpoint::SpeechToText
    );

    let tts_payload = TtsPayload {
        text: "A concise spoken answer.".into(),
        language: "en-IN".into(),
        speaker: "anushka".into(),
        pace: 1.0,
    };
    let request = frame_tts(&tts_payload).unwrap();
    assert_eq!(request.endpoint, SpeechEndpoint::TextToSpeech);
    assert_eq!(request.url, "https://api.sarvam.ai/text-to-speech");
    assert_eq!(request.method, HttpMethod::Post);
    assert_eq!(request.retry, RetryDirective::Never);
    assert!(request.body.byte_len() <= MAX_TTS_REQUEST_BYTES);
    match &request.body {
        SpeechBody::Json(bytes) => {
            let value: serde_json::Value = serde_json::from_slice(bytes).unwrap();
            assert_eq!(value["text"], "A concise spoken answer.");
            assert_eq!(value["language_code"], "en-IN");
            assert_eq!(value["speaker"], "anushka");
            assert_eq!(value["speech_sample_rate"], 24_000);
        }
        SpeechBody::Audio { .. } => panic!("TTS must frame JSON"),
    }
    let mut max_payload = tts_payload.clone();
    max_payload.text = "a".repeat(MAX_TTS_TEXT_CHARS);
    assert!(frame_tts(&max_payload).is_ok());
    let mut too_long = tts_payload.clone();
    too_long.text = "a".repeat(MAX_TTS_TEXT_CHARS + 1);
    assert_eq!(frame_tts(&too_long), Err(SpeechError::PayloadTooLarge));
    let mut empty = tts_payload.clone();
    empty.text = "   ".into();
    assert_eq!(frame_tts(&empty), Err(SpeechError::InvalidRequest));
    let mut bad_language = tts_payload.clone();
    bad_language.language = "auto".into();
    assert_eq!(
        frame_tts(&bad_language),
        Err(SpeechError::UnsupportedLanguage)
    );
    let mut bad_voice = tts_payload.clone();
    bad_voice.speaker = "Anushka".into();
    assert_eq!(frame_tts(&bad_voice), Err(SpeechError::InvalidVoice));
    let mut empty_voice = tts_payload.clone();
    empty_voice.speaker = String::new();
    assert_eq!(frame_tts(&empty_voice), Err(SpeechError::InvalidVoice));
    for bad_pace in [0.49_f32, 2.01, f32::NAN, f32::INFINITY] {
        let mut bad = tts_payload.clone();
        bad.pace = bad_pace;
        assert_eq!(frame_tts(&bad), Err(SpeechError::InvalidPace));
    }

    let thinking_payload = ThinkingTurnPayload {
        edition_id: "edition-1".into(),
        beat_id: "beat-1".into(),
        query: "Why does this step follow?".into(),
        selected_text: Some("relevant passage".into()),
        language: "en-IN".into(),
        max_output_tokens: 256,
        timeout_ms: 10_000,
    };
    let request = frame_thinking_turn(&thinking_payload).unwrap();
    assert_eq!(request.endpoint, SpeechEndpoint::ThinkingTurn);
    assert_eq!(request.url, "https://api.sarvam.ai/v2/chat/completions");
    assert_eq!(request.method, HttpMethod::Post);
    assert_eq!(request.timeout_ms, 10_000);
    assert_eq!(request.retry, RetryDirective::Never);
    assert!(request.body.byte_len() <= MAX_THINKING_REQUEST_BYTES);
    match &request.body {
        SpeechBody::Json(bytes) => {
            let value: serde_json::Value = serde_json::from_slice(bytes).unwrap();
            assert_eq!(value["metadata"]["edition_id"], "edition-1");
            assert_eq!(value["metadata"]["beat_id"], "beat-1");
            assert_eq!(value["metadata"]["language_code"], "en-IN");
            assert_eq!(value["query"], "Why does this step follow?");
            assert_eq!(value["selected_text"], "relevant passage");
            assert_eq!(value["max_tokens"], 256);
        }
        SpeechBody::Audio { .. } => panic!("Thinking turn must frame JSON"),
    }
    let mut payload = thinking_payload.clone();
    payload.query = "  ".into();
    assert_eq!(
        frame_thinking_turn(&payload),
        Err(SpeechError::InvalidRequest)
    );
    let mut payload = thinking_payload.clone();
    payload.query = "q".repeat(MAX_THINKING_QUERY_BYTES + 1);
    assert_eq!(
        frame_thinking_turn(&payload),
        Err(SpeechError::PayloadTooLarge)
    );
    let mut payload = thinking_payload.clone();
    payload.selected_text = Some("s".repeat(MAX_THINKING_CONTEXT_BYTES + 1));
    assert_eq!(
        frame_thinking_turn(&payload),
        Err(SpeechError::PayloadTooLarge)
    );
    let mut payload = thinking_payload.clone();
    payload.selected_text = Some("  ".into());
    assert_eq!(
        frame_thinking_turn(&payload),
        Err(SpeechError::InvalidRequest)
    );
    let mut payload = thinking_payload.clone();
    payload.edition_id = String::new();
    assert_eq!(
        frame_thinking_turn(&payload),
        Err(SpeechError::InvalidRequest)
    );
    let mut payload = thinking_payload.clone();
    payload.beat_id = "b".repeat(MAX_ID_BYTES + 1);
    assert_eq!(
        frame_thinking_turn(&payload),
        Err(SpeechError::InvalidRequest)
    );
    let mut payload = thinking_payload.clone();
    payload.language = "xx".into();
    assert_eq!(
        frame_thinking_turn(&payload),
        Err(SpeechError::UnsupportedLanguage)
    );
    let mut payload = thinking_payload.clone();
    payload.max_output_tokens = 0;
    assert_eq!(
        frame_thinking_turn(&payload),
        Err(SpeechError::InvalidRequest)
    );
    let mut payload = thinking_payload.clone();
    payload.timeout_ms = 0;
    assert_eq!(
        frame_thinking_turn(&payload),
        Err(SpeechError::DurationExceeded)
    );
    let mut payload = thinking_payload.clone();
    payload.timeout_ms = MAX_THINKING_DURATION_MS + 1;
    assert_eq!(
        frame_thinking_turn(&payload),
        Err(SpeechError::DurationExceeded)
    );
    let mut payload = thinking_payload;
    payload.query = "\"".repeat(MAX_THINKING_QUERY_BYTES);
    payload.selected_text = Some("\"".repeat(MAX_THINKING_CONTEXT_BYTES));
    assert_eq!(
        frame_thinking_turn(&payload),
        Err(SpeechError::PayloadTooLarge)
    );

    let mut request = frame_tts(&tts_payload).unwrap();
    request.url = "http://api.sarvam.ai/text-to-speech".into();
    assert_eq!(request.validate(), Err(SpeechError::InvalidEndpoint));
    let mut request = frame_tts(&tts_payload).unwrap();
    request.timeout_ms = 0;
    assert_eq!(request.validate(), Err(SpeechError::DurationExceeded));
    let mut request = frame_tts(&tts_payload).unwrap();
    request.timeout_ms = MAX_HTTP_TIMEOUT_MS + 1;
    assert_eq!(request.validate(), Err(SpeechError::DurationExceeded));
    let mut request = frame_tts(&tts_payload).unwrap();
    request.body = SpeechBody::Json(vec![0u8; MAX_REQUEST_BYTES + 1]);
    assert_eq!(request.validate(), Err(SpeechError::PayloadTooLarge));
    let mut request = frame_tts(&tts_payload).unwrap();
    request.body = SpeechBody::Json(Vec::new());
    assert_eq!(request.validate(), Err(SpeechError::PayloadTooLarge));
    let mut request = frame_tts(&tts_payload).unwrap();
    request.max_response_bytes = MAX_RESPONSE_BYTES + 1;
    assert_eq!(request.validate(), Err(SpeechError::InvalidRequest));
}

#[test]
fn response_framing_is_bounded_and_redacted() {
    let secret = "sk-test-secret-123";

    let reply = decode_response(
        SpeechEndpoint::SpeechToText,
        200,
        br#"{"transcript":" hello world "}"#,
        secret,
    )
    .unwrap();
    assert_eq!(reply, SpeechReply::Transcript("hello world".into()));
    assert_eq!(
        decode_response(
            SpeechEndpoint::SpeechToText,
            200,
            br#"{"transcript":"   "}"#,
            secret
        ),
        Err(SpeechError::InvalidResponse)
    );
    let oversized_transcript = serde_json::to_vec(
        &serde_json::json!({"transcript": "a".repeat(MAX_TRANSCRIPT_BYTES + 1)}),
    )
    .unwrap();
    assert_eq!(
        decode_response(
            SpeechEndpoint::SpeechToText,
            200,
            &oversized_transcript,
            secret
        ),
        Err(SpeechError::PayloadTooLarge)
    );
    assert_eq!(
        decode_response(SpeechEndpoint::SpeechToText, 200, b"not json", secret),
        Err(SpeechError::InvalidResponse)
    );

    let reply = decode_response(
        SpeechEndpoint::TextToSpeech,
        200,
        br#"{"audios":["AAA="]}"#,
        secret,
    )
    .unwrap();
    assert_eq!(reply, SpeechReply::Audio(vec![0, 0]));
    assert_eq!(
        decode_response(
            SpeechEndpoint::TextToSpeech,
            200,
            br#"{"audios":["AA=="]}"#,
            secret
        ),
        Err(SpeechError::InvalidResponse)
    );
    assert_eq!(
        decode_response(
            SpeechEndpoint::TextToSpeech,
            200,
            br#"{"audios":["UklGRg=="]}"#,
            secret
        ),
        Err(SpeechError::InvalidResponse)
    );
    assert_eq!(
        decode_response(
            SpeechEndpoint::TextToSpeech,
            200,
            br#"{"audios":[]}"#,
            secret
        ),
        Err(SpeechError::InvalidResponse)
    );

    let too_long_audio = vec![0u8; MAX_TTS_DURATION_MS as usize * 48 + 48];
    let encoded = BASE64_STANDARD.encode(&too_long_audio);
    let body = serde_json::to_vec(&serde_json::json!({"audios": [encoded]})).unwrap();
    assert!(body.len() <= MAX_RESPONSE_BYTES);
    assert_eq!(
        decode_response(SpeechEndpoint::TextToSpeech, 200, &body, secret),
        Err(SpeechError::DurationExceeded)
    );

    let too_big_audio = vec![0u8; MAX_TTS_AUDIO_BYTES + 2];
    let encoded = BASE64_STANDARD.encode(&too_big_audio);
    let body = serde_json::to_vec(&serde_json::json!({"audios": [encoded]})).unwrap();
    assert!(body.len() <= MAX_RESPONSE_BYTES);
    assert_eq!(
        decode_response(SpeechEndpoint::TextToSpeech, 200, &body, secret),
        Err(SpeechError::PayloadTooLarge)
    );

    let reply = decode_response(
        SpeechEndpoint::ThinkingTurn,
        200,
        br#"{"choices":[{"message":{"content":" short answer "}}]}"#,
        secret,
    )
    .unwrap();
    assert_eq!(reply, SpeechReply::Text("short answer".into()));
    assert_eq!(
        decode_response(
            SpeechEndpoint::ThinkingTurn,
            200,
            br#"{"choices":[]}"#,
            secret
        ),
        Err(SpeechError::InvalidResponse)
    );
    let oversized = serde_json::to_vec(&serde_json::json!({
        "choices": [{"message": {"content": "a".repeat(MAX_THINKING_RESPONSE_BYTES + 1)}}]
    }))
    .unwrap();
    assert_eq!(
        decode_response(SpeechEndpoint::ThinkingTurn, 200, &oversized, secret),
        Err(SpeechError::PayloadTooLarge)
    );

    let huge = vec![b' '; MAX_RESPONSE_BYTES + 1];
    assert_eq!(
        decode_response(SpeechEndpoint::ThinkingTurn, 200, &huge, secret),
        Err(SpeechError::PayloadTooLarge)
    );
    assert_eq!(
        decode_response(
            SpeechEndpoint::SpeechToText,
            200,
            br#"{"transcript":"sk-test-secret-123"}"#,
            secret
        ),
        Err(SpeechError::InvalidResponse)
    );

    for (status, expected) in [
        (400, SpeechError::InvalidRequest),
        (401, SpeechError::Unauthorized),
        (402, SpeechError::CreditsExhausted),
        (403, SpeechError::Forbidden),
        (408, SpeechError::Timeout),
        (413, SpeechError::PayloadTooLarge),
        (429, SpeechError::RateLimited),
        (500, SpeechError::Unavailable),
        (503, SpeechError::Unavailable),
    ] {
        let provider_body =
            format!(r#"{{"error":{{"message":"private document text {secret}"}}}}"#);
        let error = decode_response(
            SpeechEndpoint::ThinkingTurn,
            status,
            provider_body.as_bytes(),
            secret,
        )
        .unwrap_err();
        assert_eq!(error, expected);
        let rendered = format!("{error} {:?}", error.code());
        assert!(!rendered.contains(secret));
        assert!(!rendered.contains("private document text"));
        assert!(!rendered.contains("error"));
        assert_eq!(error.message(), expected.message());
        assert_eq!(format!("{error}"), error.message());
    }
}

#[test]
fn charged_turns_never_retry_silently() {
    let failures = [
        TransportFailure::Timeout,
        TransportFailure::Network,
        TransportFailure::RateLimited,
        TransportFailure::Unavailable,
        TransportFailure::InvalidResponse,
    ];
    for endpoint in [
        SpeechEndpoint::SpeechToText,
        SpeechEndpoint::TextToSpeech,
        SpeechEndpoint::ThinkingTurn,
    ] {
        assert!(endpoint.is_charged());
        assert_eq!(
            endpoint.path(),
            endpoint
                .url()
                .strip_prefix(&format!("https://{SARVAM_HOST}/"))
                .unwrap()
        );
        for failure in failures {
            assert_eq!(retry_directive(endpoint, failure), RetryDirective::Never);
        }
    }
}
