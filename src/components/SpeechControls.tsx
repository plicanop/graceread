import type { Speech } from "../hooks/useSpeech";

const icons = {
  mic: "M9 5a3 3 0 1 1 6 0v7a3 3 0 1 1-6 0z M5 10v2a7 7 0 0 0 14 0v-2 M12 19v3",
  speaker: "M3 9h4l5-4v14l-5-4H3z M16 8a6 6 0 0 1 0 8 M19 5a10 10 0 0 1 0 14",
  pause: "M8 5v14M16 5v14",
  resume: "M6 4v16l13-8z",
  stop: "M5 5h14v14H5z",
};

function AudioButton({
  icon,
  label,
  disabled,
  onClick,
}: {
  icon: keyof typeof icons;
  label: string;
  disabled?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className="audio-button"
      aria-label={label}
      title={label}
      disabled={disabled}
      onClick={onClick}
    >
      <svg
        width="17"
        height="17"
        viewBox="0 0 24 24"
        stroke="currentColor"
        strokeWidth={icon === "pause" ? 3 : 1.7}
        strokeLinecap="round"
        strokeLinejoin="round"
        fill={icon === "stop" ? "currentColor" : "none"}
        aria-hidden="true"
      >
        <path d={icons[icon]} />
      </svg>
    </button>
  );
}

export function Microphone({
  speech,
  disabled,
}: {
  speech: Speech;
  disabled: boolean;
}) {
  const { mic } = speech;
  return (
    <div className="dictate-button">
      <AudioButton
        icon={mic ? "stop" : "mic"}
        label={mic ? "Stop dictation" : "Dictate with Sarvam"}
        disabled={disabled || mic?.phase === "finishing"}
        onClick={speech.toggleMic}
      />
    </div>
  );
}

export function DictationStatus({ mic }: { mic: Speech["mic"] }) {
  if (!mic) return null;
  const status = {
    starting: "Connecting microphone…",
    listening: "Listening",
    finishing: "Finishing dictation…",
  };
  return (
    <div className="dictation-status">
      <strong role="status">{status[mic.phase]}</strong>
      <span>{mic.partial || "Edit your draft and press Send when ready."}</span>
    </div>
  );
}

export function ReadAloud({
  messageId,
  speech,
  disabled,
  getText,
}: {
  messageId: string;
  speech: Speech;
  disabled: boolean;
  getText: () => string;
}) {
  const active =
    speech.playback?.messageId === messageId ? speech.playback : null;
  if (!active)
    return (
      <AudioButton
        icon="speaker"
        label="Read aloud"
        disabled={disabled || !!speech.mic}
        onClick={() => speech.speak(messageId, getText())}
      />
    );
  const paused = active.phase === "paused";
  return (
    <span className="audio-controls">
      <span role="status">
        {active.phase === "loading"
          ? "Preparing audio…"
          : paused
            ? "Paused"
            : "Reading aloud"}
      </span>
      {active.phase !== "loading" && (
        <AudioButton
          icon={paused ? "resume" : "pause"}
          label={paused ? "Resume playback" : "Pause playback"}
          onClick={speech.togglePause}
        />
      )}
      <AudioButton icon="stop" label="Stop playback" onClick={speech.stop} />
    </span>
  );
}
