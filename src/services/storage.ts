import type {
  ConversationRecord,
  OllamaSettings,
  ReaderPreferences,
  SarvamPreferences,
} from "../types";

const READER_PREFERENCES_KEY = "graceread:reader-preferences";
const OLLAMA_SETTINGS_KEY = "graceread:ollama-settings";
const SARVAM_PREFERENCES_KEY = "graceread:sarvam-preferences:v1";
const CONVERSATIONS_KEY = "graceread:conversations";
const LAST_BOOK_KEY = "graceread:last-book";
const MAX_STORED_CONVERSATIONS = 30;

export const defaultReaderPreferences: ReaderPreferences = {
  fontFamily: "Georgia, 'Times New Roman', serif",
  fontSize: 18,
  lineHeight: 1.65,
  paragraphSpacing: 0.8,
  margins: 48,
  theme: "light",
  mode: "paginated",
};

export const defaultOllamaSettings: OllamaSettings = {
  model: "",
  temperature: 0.7,
  topP: 0.9,
  numCtx: 4096,
  numPredict: 120,
};

export function loadOllamaSettings(): OllamaSettings {
  const defaults = defaultOllamaSettings;
  try {
    const raw = localStorage.getItem(OLLAMA_SETTINGS_KEY);
    if (!raw) return { ...defaults };
    const saved: Partial<OllamaSettings> = JSON.parse(raw);
    return {
      model: typeof saved.model === "string" ? saved.model : defaults.model,
      temperature: isFiniteNumber(saved.temperature)
        ? clamp(saved.temperature, 0, 2) : defaults.temperature,
      topP: isFiniteNumber(saved.topP) ? clamp(saved.topP, 0, 1) : defaults.topP,
      numCtx: isFiniteNumber(saved.numCtx)
        ? Math.round(clamp(saved.numCtx, 512, 32768)) : defaults.numCtx,
      numPredict: isFiniteNumber(saved.numPredict)
        ? Math.round(clamp(saved.numPredict, 16, 4096)) : defaults.numPredict,
    };
  } catch {
    return { ...defaults };
  }
}

export function saveOllamaSettings(settings: OllamaSettings): void {
  try {
    localStorage.setItem(OLLAMA_SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // Keep the in-memory settings if storage is unavailable.
  }
}

export const defaultSarvamPreferences: SarvamPreferences = {
  sttLanguage: "auto",
  sttMode: "transcribe",
  ttsSpeaker: "shubh_enhi_ads",
  ttsLanguage: "en-IN",
  ttsPace: 1,
  autoSpeak: false,
  translationModel: "mayura:v1",
  translationTargetLanguage: "hi-IN",
  translationMode: "formal",
  summaryLanguage: "English",
  chatMaxTokens: 900,
  chatTemperature: 0.7,
};

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function isFiniteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

export function loadReaderPreferences(): ReaderPreferences {
  try {
    const raw = localStorage.getItem(READER_PREFERENCES_KEY);
    if (!raw) return { ...defaultReaderPreferences };

    const parsed = JSON.parse(raw) as Partial<ReaderPreferences>;
    const themes: ReaderPreferences["theme"][] = ["light", "sepia", "dark"];
    const modes: ReaderPreferences["mode"][] = ["paginated", "continuous"];

    return {
      fontFamily:
        typeof parsed.fontFamily === "string" && parsed.fontFamily.trim()
          ? parsed.fontFamily
          : defaultReaderPreferences.fontFamily,
      fontSize: isFiniteNumber(parsed.fontSize)
        ? clamp(parsed.fontSize, 12, 32)
        : defaultReaderPreferences.fontSize,
      lineHeight: isFiniteNumber(parsed.lineHeight)
        ? clamp(parsed.lineHeight, 1.2, 2.4)
        : defaultReaderPreferences.lineHeight,
      paragraphSpacing: isFiniteNumber(parsed.paragraphSpacing)
        ? clamp(parsed.paragraphSpacing, 0, 2)
        : defaultReaderPreferences.paragraphSpacing,
      margins: isFiniteNumber(parsed.margins)
        ? Math.round(clamp(parsed.margins, 12, 140))
        : defaultReaderPreferences.margins,
      theme:
        parsed.theme && themes.includes(parsed.theme)
          ? parsed.theme
          : defaultReaderPreferences.theme,
      mode:
        parsed.mode && modes.includes(parsed.mode)
          ? parsed.mode
          : defaultReaderPreferences.mode,
    };
  } catch {
    return { ...defaultReaderPreferences };
  }
}

export function saveReaderPreferences(preferences: ReaderPreferences): void {
  try {
    localStorage.setItem(READER_PREFERENCES_KEY, JSON.stringify(preferences));
  } catch {
    // Preferences still work for the current session if storage is unavailable.
  }
}

export function loadSarvamPreferences(): SarvamPreferences {
  try {
    const raw = localStorage.getItem(SARVAM_PREFERENCES_KEY);
    if (!raw) return { ...defaultSarvamPreferences };

    const parsed = JSON.parse(raw) as Partial<SarvamPreferences>;
    const translationModels = ["mayura:v1", "sarvam-translate:v1"];
    const translationModes = [
      "formal",
      "modern-colloquial",
      "classic-colloquial",
      "code-mixed",
    ];

    return {
      sttLanguage:
        typeof parsed.sttLanguage === "string" && parsed.sttLanguage
          ? parsed.sttLanguage
          : defaultSarvamPreferences.sttLanguage,
      sttMode: parsed.sttMode === "codemix" ? "codemix" : "transcribe",
      ttsSpeaker:
        typeof parsed.ttsSpeaker === "string" && parsed.ttsSpeaker
          ? parsed.ttsSpeaker
          : defaultSarvamPreferences.ttsSpeaker,
      ttsLanguage:
        typeof parsed.ttsLanguage === "string" && parsed.ttsLanguage
          ? parsed.ttsLanguage
          : defaultSarvamPreferences.ttsLanguage,
      ttsPace: isFiniteNumber(parsed.ttsPace)
        ? clamp(parsed.ttsPace, 0.5, 2)
        : defaultSarvamPreferences.ttsPace,
      autoSpeak: parsed.autoSpeak === true,
      translationModel:
        parsed.translationModel &&
        translationModels.includes(parsed.translationModel)
          ? parsed.translationModel
          : defaultSarvamPreferences.translationModel,
      translationTargetLanguage:
        typeof parsed.translationTargetLanguage === "string" &&
        parsed.translationTargetLanguage
          ? parsed.translationTargetLanguage
          : defaultSarvamPreferences.translationTargetLanguage,
      translationMode:
        parsed.translationMode &&
        translationModes.includes(parsed.translationMode)
          ? parsed.translationMode
          : defaultSarvamPreferences.translationMode,
      summaryLanguage:
        typeof parsed.summaryLanguage === "string" && parsed.summaryLanguage
          ? parsed.summaryLanguage
          : defaultSarvamPreferences.summaryLanguage,
      chatMaxTokens: isFiniteNumber(parsed.chatMaxTokens)
        ? Math.round(clamp(parsed.chatMaxTokens, 64, 4096))
        : defaultSarvamPreferences.chatMaxTokens,
      chatTemperature: isFiniteNumber(parsed.chatTemperature)
        ? clamp(parsed.chatTemperature, 0, 2)
        : defaultSarvamPreferences.chatTemperature,
    };
  } catch {
    return { ...defaultSarvamPreferences };
  }
}

export function saveSarvamPreferences(preferences: SarvamPreferences): void {
  try {
    localStorage.setItem(
      SARVAM_PREFERENCES_KEY,
      JSON.stringify(preferences),
    );
  } catch {
    // Preferences still work for the current session if storage is unavailable.
  }
}

export function loadConversations(): ConversationRecord[] {
  try {
    const raw = localStorage.getItem(CONVERSATIONS_KEY);
    if (!raw) return [];

    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];

    const conversations = parsed.filter((item): item is ConversationRecord => {
      if (!item || typeof item !== "object") return false;
      const candidate = item as Partial<ConversationRecord>;
      return (
        typeof candidate.id === "string" &&
        typeof candidate.title === "string" &&
        isFiniteNumber(candidate.updatedAt) &&
        Array.isArray(candidate.messages) &&
        candidate.messages.every(
          (message) =>
            message &&
            typeof message.id === "string" &&
            (message.role === "user" || message.role === "assistant") &&
            typeof message.content === "string",
        )
      );
    });

    return conversations.sort((a, b) => b.updatedAt - a.updatedAt);
  } catch {
    return [];
  }
}

export function saveConversations(conversations: ConversationRecord[]): void {
  try {
    localStorage.setItem(
      CONVERSATIONS_KEY,
      JSON.stringify(conversations.slice(0, MAX_STORED_CONVERSATIONS)),
    );
  } catch {
    // Conversation history remains available for the current session.
  }
}

export function loadLastBookId(): string | null {
  try {
    return localStorage.getItem(LAST_BOOK_KEY);
  } catch {
    return null;
  }
}

export function saveLastBookId(bookId: string | null): void {
  try {
    if (bookId) {
      localStorage.setItem(LAST_BOOK_KEY, bookId);
    } else {
      localStorage.removeItem(LAST_BOOK_KEY);
    }
  } catch {
    // Ignore storage failures.
  }
}
