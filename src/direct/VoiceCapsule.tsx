import { useCallback, useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { isWebDemoMode } from "./webDemo";
import { completeStep } from "./demo/demoState";
import { bargeInVoice, BROWSER_VOICE_FALLBACK_NOTE, cancelBrowserNarration, getVoiceState,
  pauseBrowserNarration, resumeBrowserNarration, speakBrowserNarration, stopVoice,
  SUPPORTED_VOICE_LANGUAGES, synthesizeVoiceAudio, type VoiceTelemetry } from "./voice";

function message(error: unknown) {
  const detail = typeof error === "object" && error && "message" in error ? error.message : error;
  return typeof detail === "string" && detail.trim() ? detail : "Narration failed. Try again.";
}

type Mode = "idle" | "loading" | "playing" | "paused" | "conversation" | "error";

export function VoiceCapsule({edition, beat, prose, paused, track, onActive, trigger, language, changeLanguage}: {
  trigger: RefObject<HTMLButtonElement | null>;
  language: string; changeLanguage: (language: string) => void;
  edition: string; beat: string; prose: string; paused: boolean;
  track: (id: string | null) => void; onActive: (active: boolean) => void;
}) {
  const [mode, setMode] = useState<Mode>("idle");
  const [status, setStatus] = useState("");
  const sequence = useRef(0);
  const player = useRef<HTMLAudioElement | null>(null);
  const context = useRef<AudioContext | null>(null);
  const meter = useRef<HTMLSpanElement>(null);
  const frame = useRef(0);
  const conversation = useRef(false);
  const hold = useRef(false);
  const group = useRef<HTMLDivElement>(null);
  const restoreFocus = useRef(false);
  const browserNote = useRef("");
  const browserPaused = useRef(false);

  const stop = useCallback(() => {
    ++sequence.current;
    if (isWebDemoMode()) {
      cancelBrowserNarration();
      browserNote.current = "";
      browserPaused.current = false;
    }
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
    hold.current = false;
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
  }, [mode, trigger]);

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

  function narrateBrowser(code: string) {
    stop();
    const token = sequence.current;
    onActive(true);
    setMode("loading");
    setStatus("Starting browser voice…");
    let started = false;
    const outcome = speakBrowserNarration(prose, code, {
      onStart: (fallback) => {
        started = true;
        if (sequence.current !== token) return;
        completeStep("understanding");
        const note = fallback ? BROWSER_VOICE_FALLBACK_NOTE : "";
        browserNote.current = note;
        setMode(browserPaused.current ? "paused" : "playing");
        setStatus(note);
        track(browserPaused.current ? null : beat);
      },
      onEnd: () => {
        if (sequence.current !== token) return;
        stop();
      },
      onError: (errorMessage) => {
        if (sequence.current !== token) return;
        stop();
        setMode("error");
        setStatus(errorMessage);
        onActive(true);
      },
    });
    if (!outcome.ok) {
      fail(token, outcome.message);
      return;
    }
    browserNote.current = outcome.fallback ? BROWSER_VOICE_FALLBACK_NOTE : "";
    if (!started && outcome.fallback) setStatus(BROWSER_VOICE_FALLBACK_NOTE);
  }

  async function narrate(code: string) {
    if (isWebDemoMode()) {
      narrateBrowser(code);
      return;
    }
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
        if (hold.current || token !== sequence.current) return;
        setMode("playing");
        setStatus("");
        track(beat);
      };
      audio.onended = stop;
      audio.onerror = () => fail(token, audio.error?.message || "Could not play this audio.");
      if (!hold.current) await audio.play();
    } catch (error) {
      if (!hold.current || !player.current) fail(token, error);
    }
  }

  function pauseOrResume() {
    if (isWebDemoMode()) {
      const pausing = mode !== "paused";
      browserPaused.current = pausing;
      if (pausing) {
        pauseBrowserNarration();
        setMode("paused");
        setStatus(browserNote.current);
        track(null);
      } else {
        resumeBrowserNarration();
        setMode("playing");
        setStatus(browserNote.current);
        track(beat);
      }
      return;
    }
    const audio = player.current;
    hold.current = mode !== "paused";
    if (!audio) {
      setMode(hold.current ? "paused" : "loading");
      setStatus(hold.current ? "" : "Preparing…");
      return;
    }
    if (!hold.current) {
      const token = sequence.current;
      void audio.play().catch(error => fail(token, error));
    } else {
      audio.pause();
      setStatus("");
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
    if (isWebDemoMode()) return;
    function shortcut(event: KeyboardEvent) {
      if (paused || event.repeat || !event.altKey || event.code !== "KeyV") return;
      event.preventDefault();
      void speak();
    }
    window.addEventListener("keydown", shortcut);
    return () => window.removeEventListener("keydown", shortcut);
  }, [speak, paused]);

  useEffect(() => {
    if (!isWebDemoMode()) return;
    return () => {
      cancelBrowserNarration();
      browserNote.current = "";
      browserPaused.current = false;
    };
  }, []);

  const expanded = mode !== "idle" && mode !== "error";
  const demo = isWebDemoMode();
  return <div className="voice" role="group" aria-label={demo ? "Browser narration" : "Voice and thinking"} ref={group} data-expanded={expanded}>
    {!expanded && <button ref={trigger} disabled={paused || !prose.trim()}
      title={demo ? "Narrate this beat with a browser voice" : "Narrate this beat · Alt+V to speak"}
      onClick={() => void narrate(language)}>Narrate</button>}
    {mode !== "conversation" && <label className="voice-language">
      <select aria-label={demo ? "Browser voice language" : "Narration language"} value={language} disabled={paused}
        onChange={event => {
          const code = event.target.value;
          changeLanguage(code);
          if (expanded) void narrate(code);
        }}>
        {SUPPORTED_VOICE_LANGUAGES.map(({code, shortLabel, label}) =>
          <option value={code} key={code} aria-label={label} title={label}>{demo ? label : shortLabel}</option>)}
      </select>
    </label>}
    {expanded && <>
      {!demo && <span className="amplitude" aria-hidden="true"><span ref={meter} /></span>}
      {mode !== "conversation" && <button onClick={pauseOrResume}>
        {mode === "paused" ? "Resume" : "Pause"}
      </button>}
      <button title={demo ? "Stop narration" : "Stop immediately · Alt+V to speak"} onClick={stop}>Stop</button>
    </>}
    {status && <div className="voice-status glass" role="status">
      <span>{status}</span>
      {mode === "error" && <button aria-label="Dismiss narration error" onClick={stop}>×</button>}
    </div>}
  </div>;
}
