import { useEffect, useRef, useState } from "react";
import type { Dispatch, SetStateAction } from "react";
import { controlVoice, startVoice } from "../services/speech";
import { sarvamError } from "../services/sarvam";
import type { SarvamPreferences } from "../types";

type Activity =
  | {
      type: "dictate";
      phase: "starting" | "listening" | "finishing";
      partial: string;
    }
  | {
      type: "speak";
      phase: "loading" | "playing" | "paused";
      messageId: string;
    };

export function useSpeech(
  settings: SarvamPreferences,
  setInput: Dispatch<SetStateAction<string>>,
  setError: (error: string) => void,
) {
  const [activity, setActivity] = useState<Activity | null>(null);
  const active = useRef<string | null>(null);
  const dictated = useRef(false);

  useEffect(
    () => () => {
      const id = active.current;
      active.current = null;
      if (id) void controlVoice(id, "cancel").catch(() => {});
    },
    [],
  );

  function stop() {
    const id = active.current;
    active.current = null;
    setActivity(null);
    if (id)
      void controlVoice(id, "cancel").catch((reason) =>
        setError(sarvamError(reason)),
      );
  }

  function start(request: Parameters<typeof startVoice>[1], state: Activity) {
    const id = crypto.randomUUID();
    active.current = id;
    setActivity(state);
    setError("");
    let heard = false;
    const complete = (error?: string) => {
      if (active.current !== id) return;
      active.current = null;
      setActivity(null);
      if (error) setError(error);
    };
    void startVoice(id, request, (event) => {
      if (active.current !== id) return;
      switch (event.type) {
        case "listening":
          setActivity((prev) =>
            prev?.type === "dictate" && prev.phase === "starting"
              ? { ...prev, phase: "listening" }
              : prev,
          );
          break;
        case "partial":
          setActivity((prev) =>
            prev?.type === "dictate" ? { ...prev, partial: event.text } : prev,
          );
          break;
        case "final":
          if (event.text) {
            heard = true;
            dictated.current = true;
            setInput(
              (current) =>
                current +
                (current && !/\s$/.test(current) ? " " : "") +
                event.text,
            );
          }
          setActivity((prev) =>
            prev?.type === "dictate" ? { ...prev, partial: "" } : prev,
          );
          break;
        case "playing":
          setActivity((prev) =>
            prev?.type === "speak" ? { ...prev, phase: "playing" } : prev,
          );
          break;
        case "done":
          complete(
            request.type === "dictate" && !heard
              ? "No speech detected. Check your microphone and try again."
              : undefined,
          );
          break;
        case "error":
          complete(event.text);
          break;
      }
    }).catch((reason) => complete(sarvamError(reason)));
  }

  function toggleMic() {
    if (activity?.type === "dictate") {
      if (activity.phase === "starting") return stop();
      if (!active.current || activity.phase === "finishing") return;
      setActivity({ ...activity, phase: "finishing" });
      void controlVoice(active.current, "finish").catch((reason) => {
        stop();
        setError(sarvamError(reason));
      });
    } else {
      start(
        {
          type: "dictate",
          language: settings.sttLanguage,
          mode: settings.sttMode,
        },
        { type: "dictate", phase: "starting", partial: "" },
      );
    }
  }

  function speak(messageId: string, text: string) {
    start(
      {
        type: "speak",
        text,
        language: settings.ttsLanguage,
        speaker: settings.ttsSpeaker,
        pace: settings.ttsPace,
      },
      { type: "speak", messageId, phase: "loading" },
    );
  }

  function togglePause() {
    if (!active.current || activity?.type !== "speak") return;
    const pause = activity.phase === "playing";
    setActivity({ ...activity, phase: pause ? "paused" : "playing" });
    void controlVoice(active.current, pause ? "pause" : "resume").catch(
      (reason) => setError(sarvamError(reason)),
    );
  }

  return {
    dictated,
    mic: activity?.type === "dictate" ? activity : null,
    playback: activity?.type === "speak" ? activity : null,
    speak,
    stop,
    toggleMic,
    togglePause,
  };
}

export type Speech = ReturnType<typeof useSpeech>;
