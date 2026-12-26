export interface MemoryCard {
  id: string;
  bookId: string;
  cfi: string;
  chapterTitle: string;
  recall: string;
  feedback: string;
  createdAt: number;
}

const key = (id: string) => "graceread:memory:v1:" + id;
export const minutesKey = (id: string) => "graceread:minutes:" + id;

export function loadCards(bookId: string): MemoryCard[] {
  try {
    const list = JSON.parse(localStorage.getItem(key(bookId)) ?? "[]");
    if (!Array.isArray(list)) return [];
    return list.filter(
      (item) =>
        item?.bookId === bookId &&
        typeof item.createdAt === "number" &&
        ["id", "cfi", "chapterTitle", "recall", "feedback"].every(
          (k) => typeof item[k] === "string",
        ),
    );
  } catch {
    return [];
  }
}

export function saveCards(bookId: string, cards: MemoryCard[]) {
  try {
    localStorage.setItem(key(bookId), JSON.stringify(cards));
  } catch {
    throw Error(
      "Could not save memory cards. Check the available local storage.",
    );
  }
}

export function removeMemories(bookId: string) {
  localStorage.removeItem(key(bookId));
  localStorage.removeItem(minutesKey(bookId));
}
