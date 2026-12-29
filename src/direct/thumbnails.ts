import { render } from "./library";
import { invoke } from "@tauri-apps/api/core";

export type PlateThumbnail = {
  dataUrl: string;
  width: number;
  height: number;
};

export type ThumbnailCommandError = {
  code: string;
  message: string;
};

const cache = new Map<string, PlateThumbnail>();
const pending = new Map<string, Promise<PlateThumbnail | null>>();

export async function renderPlateThumbnail(
  documentId: string,
): Promise<PlateThumbnail | null> {
  const cached = cache.get(documentId);
  if (cached) return cached;
  const inflight = pending.get(documentId);
  if (inflight) return inflight;
  const request = invoke<PlateThumbnail | null>("render_plate_thumbnail", {
    documentId,
  })
    .then((thumbnail) => {
      if (thumbnail) cache.set(documentId, thumbnail);
      return thumbnail;
    })
    .finally(() => {
      pending.delete(documentId);
    });
  pending.set(documentId, request);
  return request;
}

export function cachedPlateThumbnail(
  documentId: string,
): PlateThumbnail | undefined {
  return cache.get(documentId);
}

export function clearPlateThumbnailCache(): void {
  cache.clear();
  pending.clear();
}

// Bound simultaneous raster requests when many overview tiles enter the viewport.
const waiting: (() => void)[] = [];
let rendering = 0;
export async function renderOverview(
  id: string, page: number, signal: AbortSignal, large: boolean,
) {
  if (rendering >= 3) await new Promise<void>(resolve => waiting.push(resolve));
  rendering++;
  try {
    if (signal.aborted) return;
    if (large) return await render(id, page);
    return await render(id, page, 0.35).catch(() => signal.aborted ? undefined : render(id, page));
  } finally {
    rendering--;
    waiting.shift()?.();
  }
}
