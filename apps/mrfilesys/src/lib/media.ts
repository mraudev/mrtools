import { reactive } from "vue";
import { api } from "./api";
import type { Entry, Media } from "./types";

/** Size and play time per `path|modified` (`null`: nothing to read) – read for rows in view only. */
export const media = reactive(new Map<string, Media | null>());
const pending = new Map<string, string>();
let timer: ReturnType<typeof setTimeout> | undefined;

export const mediaKey = (entry: Pick<Entry, "path" | "modified">) => `${entry.path}|${entry.modified}`;

export function requestMedia(entries: Pick<Entry, "path" | "modified">[]) {
  for (const entry of entries) {
    const key = mediaKey(entry);
    if (!media.has(key)) pending.set(key, entry.path);
  }
  if (!pending.size) return;
  clearTimeout(timer);
  timer = setTimeout(flush, 80);
}

async function flush() {
  const batch = [...pending];
  pending.clear();
  // Marked as asked right away, so scrolling back and forth does not ask again.
  for (const [key] of batch) media.set(key, null);
  try {
    const results = await api.mediaInfo(batch.map(([, path]) => path));
    batch.forEach(([key], i) => media.set(key, results[i]));
  } catch {
    // No values – the cells stay empty.
  }
}

/** `1:05`, `1:02:03`. */
export function formatDuration(ms: number): string {
  const s = Math.round(ms / 1000);
  const two = (n: number) => String(n).padStart(2, "0");
  const [h, m] = [Math.floor(s / 3600), Math.floor((s % 3600) / 60)];
  return h ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`;
}
