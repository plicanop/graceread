import { useCallback, useEffect, useRef, useState } from "react";
import { bargeInVoice, getVoiceState, startVoiceNarration, stopVoice, type VoiceTelemetry } from "./voice";

export function VoiceCapsule({edition, beat, prose, paused, track}: {
  edition: string; beat: string; prose: string; paused: boolean;
  track: (id: string | null) => void;
}) {
  const [voice, setVoice] = useState<VoiceTelemetry>();
  const [failed, setFailed] = useState(false);
  const sequence = useRef(0);
  const active = useRef(false);
  const accept = useCallback((state: VoiceTelemetry) => {
    active.current = state.state !== "idle";
    setVoice(state);
    track(state.active_spoken_beat_id);
    setFailed(state.state === "error");
  }, [track]);

  const stop = useCallback(() => {
    const token = ++sequence.current;
    if (!active.current) return;
    window.speechSynthesis?.cancel();
    track(null);
    void stopVoice().then(state => {
      if (token === sequence.current) accept(state);
    }, () => { if (token === sequence.current) setFailed(true); });
  }, [accept, track]);

  const start = useCallback(async (speak: boolean) => {
    const token = ++sequence.current;
    if (active.current) window.speechSynthesis?.cancel();
    active.current = true;
    try {
      const next = await (speak ? bargeInVoice : startVoiceNarration)(edition, beat);
      if (token !== sequence.current) return;
      accept(next);
      if (speak || next.state !== "narrating") return;
      const engine = window.speechSynthesis;
      const local = engine?.getVoices().find(v => v.localService);
      if (!local || !window.SpeechSynthesisUtterance) return;
      const utterance = new SpeechSynthesisUtterance(prose);
      utterance.voice = local;
      utterance.onend = utterance.onerror = () => { if (token === sequence.current) stop(); };
      engine.speak(utterance);
    } catch {
      if (token === sequence.current) setFailed(true);
    }
  }, [edition, beat, prose, accept, stop]);

  useEffect(() => {
    return stop;
  }, [beat, paused, stop]);

  useEffect(() => {
    if (!voice || voice.state === "idle") return;
    const token = sequence.current;
    let closed = false;

    async function poll() {
      try {
        const state = await getVoiceState();
        if (closed || token !== sequence.current) return;
        accept(state);
      } catch { if (!closed && token === sequence.current) setFailed(true); }
    }
    const timer = window.setTimeout(poll, 150);
    return () => { closed = true; clearTimeout(timer); };
  }, [voice, accept, beat]);

  useEffect(() => {
    function shortcut(event: KeyboardEvent) {
      if (paused || event.repeat || !event.altKey || event.code !== "KeyV") return;
      event.preventDefault();
      void start(true);
    }
    window.addEventListener("keydown", shortcut);
    return () => window.removeEventListener("keydown", shortcut);
  }, [start, paused]);

  return <div className="glass voice" role="group" aria-label="Voice and thinking">
    <button disabled={paused} aria-pressed={voice?.state === "narrating"} onClick={() => void start(false)}>Narrate</button>
    <button disabled={paused} aria-pressed={voice?.capture_active} title="Interrupt and speak · Alt+V"
      aria-keyshortcuts="Alt+V" onClick={() => void start(true)}>Speak</button>
    <span className="amplitude" aria-hidden="true">
      <span style={{transform: "scaleX(" + Math.min(1, Math.max(0, voice?.mic_amplitude ?? 0)) + ")"}} />
    </span>
    <button onClick={stop}>Stop</button>
    <small role="status">{failed ? "Voice unavailable" : voice && voice.state !== "idle" && voice.state}</small>
  </div>;
}
