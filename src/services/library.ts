import ePub from "epubjs";

import type { BookMeta, BookProgress } from "../types";

const DB_NAME = "graceread-library";
const DB_VERSION = 1;
const BOOKS_STORE = "books";
const FILES_STORE = "files";

interface StoredBookFile {
  id: string;
  data: ArrayBuffer;
}

function openDatabase(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, DB_VERSION);

    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(BOOKS_STORE)) {
        db.createObjectStore(BOOKS_STORE, { keyPath: "id" });
      }
      if (!db.objectStoreNames.contains(FILES_STORE)) {
        db.createObjectStore(FILES_STORE, { keyPath: "id" });
      }
    };

    request.onsuccess = () => resolve(request.result);
    request.onerror = () =>
      reject(request.error ?? new Error("Could not open the local library."));
  });
}

function waitForTransaction(transaction: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onerror = () =>
      reject(
        transaction.error ?? new Error("Local library operation failed."),
      );
    transaction.onabort = () =>
      reject(
        transaction.error ?? new Error("Local library operation was aborted."),
      );
  });
}


async function blobUrlToDataUrl(url: string): Promise<string | undefined> {
  try {
    const response = await fetch(url);
    const blob = await response.blob();
    if (!blob.size) return undefined;
    return await new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () =>
        typeof reader.result === "string"
          ? resolve(reader.result)
          : reject(new Error("Could not encode cover image."));
      reader.onerror = () =>
        reject(reader.error ?? new Error("Could not read cover image."));
      reader.readAsDataURL(blob);
    });
  } catch {
    return undefined;
  }
}

export async function extractCoverFromEpubData(
  data: ArrayBuffer,
): Promise<string | undefined> {
  const probe = ePub(data.slice(0));
  try {
    await probe.ready;
    const coverUrl = await probe.coverUrl();
    if (!coverUrl) return undefined;
    try {
      return await blobUrlToDataUrl(coverUrl);
    } finally {
      if (coverUrl.startsWith("blob:")) {
        URL.revokeObjectURL(coverUrl);
      }
    }
  } catch {
    return undefined;
  } finally {
    probe.destroy();
  }
}

export async function updateBookCover(
  bookId: string,
  cover: string,
  language?: string,
): Promise<BookMeta | null> {
  const db = await openDatabase();
  try {
    return await new Promise<BookMeta | null>((resolve, reject) => {
      const transaction = db.transaction(BOOKS_STORE, "readwrite");
      const store = transaction.objectStore(BOOKS_STORE);
      const request = store.get(bookId) as IDBRequest<BookMeta | undefined>;
      let updated: BookMeta | null = null;
      request.onsuccess = () => {
        if (!request.result) return;
        updated = {
          ...request.result,
          cover: cover || request.result.cover,
          language: language || request.result.language,
        };
        store.put(updated);
      };
      request.onerror = () =>
        reject(request.error ?? new Error("Could not update cover."));
      transaction.oncomplete = () => resolve(updated);
      transaction.onerror = () =>
        reject(transaction.error ?? new Error("Could not update cover."));
    });
  } finally {
    db.close();
  }
}

export async function listBooks(): Promise<BookMeta[]> {
  const db = await openDatabase();

  try {
    return await new Promise<BookMeta[]>((resolve, reject) => {
      const transaction = db.transaction(BOOKS_STORE, "readonly");
      const request = transaction
        .objectStore(BOOKS_STORE)
        .getAll() as IDBRequest<BookMeta[]>;

      request.onsuccess = () => {
        const books = request.result.sort(
          (a, b) =>
            (b.lastOpenedAt ?? b.addedAt) - (a.lastOpenedAt ?? a.addedAt),
        );
        resolve(books);
      };
      request.onerror = () =>
        reject(request.error ?? new Error("Could not read the local library."));
    });
  } finally {
    db.close();
  }
}

export async function readBookFile(bookId: string): Promise<ArrayBuffer> {
  const db = await openDatabase();

  try {
    return await new Promise<ArrayBuffer>((resolve, reject) => {
      const transaction = db.transaction(FILES_STORE, "readonly");
      const request = transaction
        .objectStore(FILES_STORE)
        .get(bookId) as IDBRequest<StoredBookFile | undefined>;

      request.onsuccess = () => {
        if (!request.result) {
          reject(new Error("The EPUB file is missing from local storage."));
          return;
        }
        resolve(request.result.data);
      };
      request.onerror = () =>
        reject(request.error ?? new Error("Could not read the EPUB file."));
    });
  } finally {
    db.close();
  }
}

async function writeBook(
  meta: BookMeta,
  data: ArrayBuffer,
): Promise<void> {
  const db = await openDatabase();

  try {
    const transaction = db.transaction(
      [BOOKS_STORE, FILES_STORE],
      "readwrite",
    );
    transaction.objectStore(BOOKS_STORE).put(meta);
    const file: StoredBookFile = { id: meta.id, data };
    transaction.objectStore(FILES_STORE).put(file);
    await waitForTransaction(transaction);
  } finally {
    db.close();
  }
}

export async function updateBookProgress(
  bookId: string,
  progress: BookProgress,
): Promise<BookMeta | null> {
  const db = await openDatabase();

  try {
    return await new Promise<BookMeta | null>((resolve, reject) => {
      const transaction = db.transaction(BOOKS_STORE, "readwrite");
      const store = transaction.objectStore(BOOKS_STORE);
      const request = store.get(bookId) as IDBRequest<BookMeta | undefined>;
      let updated: BookMeta | null = null;

      request.onsuccess = () => {
        if (!request.result) return;
        updated = {
          ...request.result,
          progress: Math.round(
            Math.min(100, Math.max(0, progress.percentage)),
          ),
          location: progress.location,
          lastOpenedAt: Date.now(),
        };
        store.put(updated);
      };
      request.onerror = () =>
        reject(
          request.error ?? new Error("Could not update reading progress."),
        );
      transaction.oncomplete = () => resolve(updated);
      transaction.onerror = () =>
        reject(
          transaction.error ?? new Error("Could not save reading progress."),
        );
    });
  } finally {
    db.close();
  }
}

export async function deleteBook(bookId: string): Promise<void> {
  const db = await openDatabase();

  try {
    const transaction = db.transaction(
      [BOOKS_STORE, FILES_STORE],
      "readwrite",
    );
    transaction.objectStore(BOOKS_STORE).delete(bookId);
    transaction.objectStore(FILES_STORE).delete(bookId);
    await waitForTransaction(transaction);
  } finally {
    db.close();
  }
}

export async function importEpubFile(file: File): Promise<BookMeta> {
  if (
    !file.name.toLowerCase().endsWith(".epub") &&
    file.type !== "application/epub+zip"
  ) {
    throw new Error("Choose an EPUB file (.epub).");
  }

  const data = await file.arrayBuffer();
  if (data.byteLength < 4) {
    throw new Error("The selected file is empty or not a valid EPUB.");
  }

  const signature = new Uint8Array(data, 0, 2);
  if (signature[0] !== 0x50 || signature[1] !== 0x4b) {
    throw new Error("The selected file is not a valid EPUB archive.");
  }

  const probe = ePub(data.slice(0));
  let title = file.name.replace(/\.epub$/i, "");
  let author = "Unknown author";
  let cover: string | undefined;
  let language: string | undefined;

  try {
    await probe.ready;
    const metadata = await probe.loaded.metadata;
    if (metadata.title?.trim()) title = metadata.title.trim();
    if (metadata.creator?.trim()) author = metadata.creator.trim();
    if (typeof metadata.language === "string") language = metadata.language;
    try {
      const coverUrl = await probe.coverUrl();
      if (coverUrl) {
        try {
          cover = await blobUrlToDataUrl(coverUrl);
        } finally {
          if (coverUrl.startsWith("blob:")) URL.revokeObjectURL(coverUrl);
        }
      }
    } catch {
      cover = undefined;
    }
  } catch (error) {
    const message =
      error instanceof Error ? error.message : "Unknown parsing error";
    throw new Error(`Could not read EPUB metadata: ${message}`);
  } finally {
    probe.destroy();
  }

  const existing = (await listBooks()).find(
    (book) =>
      book.fileName === file.name &&
      book.size === file.size &&
      book.addedAt > 0 &&
      book.id.startsWith(`${file.name}-${file.size}-`),
  );

  const id =
    existing?.id ??
    `${file.name}-${file.size}-${file.lastModified || Date.now()}`;

  const meta: BookMeta = {
    id,
    fileName: file.name,
    title,
    author,
    size: file.size,
    addedAt: existing?.addedAt ?? Date.now(),
    lastOpenedAt: existing?.lastOpenedAt,
    progress: existing?.progress ?? 0,
    location: existing?.location,
    cover: cover ?? existing?.cover,
    language: language ?? existing?.language,
  };

  await writeBook(meta, data);
  return meta;
}
