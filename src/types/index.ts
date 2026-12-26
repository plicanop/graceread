export type PageId = "library" | "reader" | "chat" | "settings";

export type ChatRole = "user" | "assistant";

export interface OllamaOptions {
  temperature: number;
  topP: number;
  numCtx: number;
  numPredict: number;
}

export interface OllamaSettings extends OllamaOptions {
  model: string;
}

export interface ChatMessage {
  id: string;
  role: ChatRole;
  content: string;
  createdAt?: number;
}

export interface BookMeta {
  id: string;
  fileName: string;
  title: string;
  author: string;
  size: number;
  addedAt: number;
  lastOpenedAt?: number;
  progress: number;
  location?: string;
  cover?: string;
  language?: string;
}

export interface BookProgress {
  location: string;
  percentage: number;
}

export interface ReadingContext {
  bookId: string;
  bookTitle: string;
  chapterTitle: string;
  chapterText: string;
  selectedText: string;
  selectedCfi?: string;
  currentCfi?: string;
  spineIndex?: number;
}

export interface TocEntry {
  href: string;
  label: string;
  depth: number;
}

export type ReaderTheme = "light" | "sepia" | "dark";

export type ReadingMode = "paginated" | "continuous";

export interface ReaderPreferences {
  fontFamily: string;
  fontSize: number;
  lineHeight: number;
  paragraphSpacing: number;
  margins: number;
  theme: ReaderTheme;
  mode: ReadingMode;
}

export type AnnotationType = "highlight" | "note" | "bookmark";

export interface Annotation {
  id: string;
  bookId: string;
  type: AnnotationType;
  cfi: string;
  text: string;
  note: string;
  chapterTitle: string;
  createdAt: number;
  updatedAt: number;
}

export interface SearchResult {
  cfi: string;
  excerpt: string;
  chapterTitle: string;
  spineIndex: number;
}

export interface ConversationRecord {
  id: string;
  title: string;
  bookId?: string;
  bookTitle?: string;
  updatedAt: number;
  messages: ChatMessage[];
}

export type SarvamTranslationModel = "mayura:v1" | "sarvam-translate:v1";

export type SarvamTranslationMode =
  | "formal"
  | "modern-colloquial"
  | "classic-colloquial"
  | "code-mixed";

export interface SarvamPreferences {
  sttLanguage: string;
  sttMode: "transcribe" | "codemix";
  ttsSpeaker: string;
  ttsLanguage: string;
  ttsPace: number;
  autoSpeak: boolean;
  translationModel: SarvamTranslationModel;
  translationTargetLanguage: string;
  translationMode: SarvamTranslationMode;
  summaryLanguage: string;
  chatMaxTokens: number;
  chatTemperature: number;
}

export interface SarvamStatus {
  connected: boolean;
  storageError?: string;
}

export interface SarvamChatMessage {
  role: "system" | "user" | "assistant";
  content: string;
}

export interface SarvamReadingContextPayload {
  bookTitle: string;
  chapterTitle: string;
  chapterText: string;
  selectedText?: string;
}
