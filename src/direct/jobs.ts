import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type JobState =
  | "queued"
  | "sending"
  | "submitted"
  | "fetching"
  | "completed"
  | "uncertain"
  | "failed"
  | "cancelled";

export type JobErrorCode =
  | "missingKey"
  | "keyring"
  | "invalidKey"
  | "denied"
  | "credits"
  | "rateLimited"
  | "offline"
  | "timeout"
  | "incomplete"
  | "invalidScope"
  | "busy"
  | "storage"
  | "unknownOutcome";

export type ActionRequest =
  | { kind: "test" }
  | { kind: "ocr"; documentId: string; page: number }
  | { kind: "composeFull"; intention: string | null; documentId: string }
  | {
      kind: "composeChapter";
      intention: string | null;
      documentId: string;
      chapterIndex: number;
    }
  | {
      kind: "question";
      documentId: string;
      page: number;
      range: [number, number] | null;
    }
  | { kind: "capture"; supplied: string }
  | { kind: "narration"; documentId: string; beatId: string }
  | { kind: "thinking"; documentId: string; beatId: string }
  | { kind: "investigation"; query: string };

export type Scope =
  | { kind: "test" }
  | { kind: "ocr"; documentId: string; page: number }
  | { kind: "composeFull"; intention: string | null; documentId: string }
  | {
      kind: "composeChapter";
      intention: string | null;
      documentId: string;
      chapterIndex: number;
      firstPage: number;
      pageCount: number;
    }
  | {
      kind: "question";
      documentId: string;
      page: number;
      range: [number, number] | null;
    }
  | { kind: "capture"; supplied: string }
  | { kind: "narration"; documentId: string; beatId: string }
  | { kind: "thinking"; documentId: string; beatId: string }
  | { kind: "investigation"; query: string };

export type Job = {
  id: string;
  scope: Scope;
  state: JobState;
  version: number;
  externalActive: boolean;
  errorCode: JobErrorCode | null;
};

export type ActionPreview = {
  grantId: string;
  scope: Scope;
  provider: "Sarvam";
  mayCost: true;
};

export type JobError = {
  code: JobErrorCode;
  message: string;
};

export const previewAction = (request: ActionRequest) =>
  invoke<ActionPreview>("preview_action", { request });

export const startJob = (grantId: string) =>
  invoke<Job>("start_job", { grantId });

export const listJobs = () => invoke<Job[]>("list_jobs");

export const cancelJob = (jobId: string) =>
  invoke<Job>("cancel_job", { jobId });

export const resumeJob = (jobId: string) =>
  invoke<Job>("resume_job", { jobId });

export const onJobChanged = (
  handler: (job: Job) => void,
): Promise<UnlistenFn> =>
  listen<Job>("job_changed", (event) => handler(event.payload));
