import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { bargeInVoice, getVoiceState, stopVoice, SUPPORTED_VOICE_LANGUAGES,
  synthesizeVoiceAudio, type VoiceTelemetry } from "./voice";

const preference = "graceread.voice.language";
function savedLanguage(): string {
  try {
    const code = localStorage.getItem(preference);
    if (SUPPORTED_VOICE_LANGUAGES.some(language => language.code === code)) return code!;
  } catch { /* Private sessions can still narrate. */ }
  return "en-IN";
}

function message(error: unknown) {
  const detail = typeof error === "object" && error && "message" in error ? error.message : error;
  return typeof detail === "string" && detail.trim() ? detail : "Narration failed. Try again.";
}

type Mode = "idle" | "loading" | "playing" | "paused" | "conversation" | "error";

export function VoiceCapsule({edition, beat, prose, paused, track, onActive}: {
  edition: string; beat: string; prose: string; paused: boolean;
  track: (id: string | null) => void; onActive: (active: boolean) => void;
}) {
  const [language, setLanguage] = useState(savedLanguage);
  const [mode, setMode] = useState<Mode>("idle");
  const [status, setStatus] = useState("");
  const sequence = useRef(0);
  const player = useRef<HTMLAudioElement | null>(null);
  const context = useRef<AudioContext | null>(null);
  const meter = useRef<HTMLSpanElement>(null);
  const frame = useRef(0);
  const conversation = useRef(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const group = useRef<HTMLDivElement>(null);
  const restoreFocus = useRef(false);

  const stop = useCallback(() => {
    ++sequence.current;
    cancelAnimationFrame(frame.current);
    const audio = player.current;
    if (audio) {
      audio.onended = audio.onerror = audio.onplaying = null;
      audio.pause();
      audio.removeAttribute("src");
      audio.load();
      player.current = null;
    }
    if (context.current) void context.current.close().catch(() => {});
    context.current = null;
    if (conversation.current) void stopVoice().catch(() => {});
    conversation.current = false;
    restoreFocus.current = !!group.current?.contains(document.activeElement);
    setMode("idle");
    setStatus("");
    track(null);
    onActive(false);
  }, [track, onActive]);

  useLayoutEffect(() => stop, [beat, edition, paused, stop]);
  useLayoutEffect(() => {
    if (restoreFocus.current && mode === "idle") trigger.current?.focus({preventScroll: true});
    restoreFocus.current = false;
  }, [mode]);

  const fail = useCallback((token: number, error: unknown) => {
    if (sequence.current !== token) return;
    stop();
    setMode("error");
    setStatus(message(error));
    onActive(true);
  }, [stop, onActive]);

  function level(value: number) {
    if (meter.current) meter.current.style.transform = "scaleX(" + Math.min(1, Math.max(0, value)) + ")";
  }

  async function narrate(code: string) {
    stop();
    const token = sequence.current;
    setMode("loading");
    setStatus("Preparing…");
    onActive(true);
    // Unlock Web Audio during the click. Playback also works without a meter
    // on hosts that only expose HTMLAudioElement.
    try {
      context.current = new AudioContext();
      void context.current.resume().catch(() => {});
    } catch { /* Use the native audio output. */ }
    try {
      const res = await synthesizeVoiceAudio(prose, code);
      if (sequence.current !== token) return;
      const audio = new Audio(`data:${res.mimeType};base64,${res.audioBase64}`);
      player.current = audio;
      const ctx = context.current;
      if (ctx?.state === "running") {
        const analyser = ctx.createAnalyser();
        analyser.fftSize = 1024;
        ctx.createMediaElementSource(audio).connect(analyser).connect(ctx.destination);
        const samples = new Float32Array(analyser.fftSize);
        const measure = () => {
          analyser.getFloatTimeDomainData(samples);
          let sum = 0;
          for (const sample of samples) sum += sample * sample;
          level(Math.sqrt(sum / samples.length) * 5);
          frame.current = requestAnimationFrame(measure);
        };
        measure();
      }
      audio.onplaying = () => {
        setMode("playing");
        setStatus("");
        track(beat);
      };
      audio.onended = stop;
      audio.onerror = () => fail(token, audio.error?.message || "Could not play this audio.");
      await audio.play();
    } catch (error) { fail(token, error); }
  }

  function pauseOrResume() {
    const audio = player.current;
    if (!audio) return;
    if (audio.paused) {
      const token = sequence.current;
      void audio.play().catch(error => fail(token, error));
    } else {
      audio.pause();
      track(null);
      setMode("paused");
    }
  }

  const speak = useCallback(async () => {
    stop();
    const token = sequence.current;
    conversation.current = true;
    onActive(true);
    setStatus("Connecting…");
    setMode("conversation");
    try {
      let state: VoiceTelemetry = await bargeInVoice(edition, beat);
      while (sequence.current === token) {
        if (state.state === "idle") return stop();
        if (state.state === "error") return fail(token, "Voice input failed. Check microphone access.");
        setStatus(state.state);
        track(state.active_spoken_beat_id);
        level(state.mic_amplitude);
        await new Promise(resolve => window.setTimeout(resolve, 150));
        if (sequence.current !== token) return;
        state = await getVoiceState();
      }
    } catch (error) { fail(token, error); }
  }, [edition, beat, track, stop, onActive, fail]);

  useEffect(() => {
    function shortcut(event: KeyboardEvent) {
      if (paused || event.repeat || !event.altKey || event.code !== "KeyV") return;
      event.preventDefault();
      void speak();
    }
    window.addEventListener("keydown", shortcut);
    return () => window.removeEventListener("keydown", shortcut);
  }, [speak, paused]);

  const expanded = mode !== "idle" && mode !== "error";
  return <div className="voice" role="group" aria-label="Voice and thinking" ref={group}>
    {!expanded && <button ref={trigger} disabled={paused || !prose.trim()} title="Narrate this beat · Alt+V to speak"
      onClick={() => void narrate(language)}>Narrate</button>}
    {expanded && <>
      {mode !== "conversation" && <select aria-label="Narration language" value={language}
        onChange={event => {
          const code = event.target.value;
          setLanguage(code);
          try { localStorage.setItem(preference, code); } catch { /* Session only. */ }
          void narrate(code);
        }}>
        {SUPPORTED_VOICE_LANGUAGES.map(({code, shortLabel, label}) =>
          <option value={code} key={code} aria-label={label} title={label}>{shortLabel}</option>)}
      </select>}
      <span className="amplitude" aria-hidden="true"><span ref={meter} /></span>
      {(mode === "playing" || mode === "paused") &&
        <button onClick={pauseOrResume}>{mode === "paused" ? "Resume" : "Pause"}</button>}
      {mode !== "conversation" && <button title="Interrupt and speak · Alt+V" aria-keyshortcuts="Alt+V"
        onClick={() => void speak()}>Speak</button>}
      <button onClick={stop}>Stop</button>
    </>}
    {status && <small role="status" title={status}>{status}</small>}
    {mode === "error" && <button aria-label="Dismiss narration error" onClick={stop}>×</button>}
  </div>;
}
