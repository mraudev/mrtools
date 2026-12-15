import { reactive, watch } from "vue";
import { Channel } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { toastError } from "@mrtools/ui/lib/toast";
import { api } from "./api";
import { settings, state } from "./store";
import { parseQuery } from "./searchFilter";
import type { ContentEvent, IndexStatus, SearchHit } from "./types";

/** Hits shown at most – the total is still counted. */
export const LIMIT = 500;

/** Search below the current folder or over all local drives (see `src-tauri/src/search.rs`); the query is `state.filter`. */
export const search = reactive({
  /** The search box searches all drives instead of the current folder and its subfolders. */
  everywhere: false,
  /** The search box searches in the contents of the files below the current folder. */
  content: false,
  /** Content search: files searched so far. */
  files: 0,
  hits: [] as SearchHit[],
  total: 0,
  elapsedMs: 0,
  loading: false,
  /** The folder is being read for a new search there. */
  reading: false,
  /** Hits are from an older reading of the folder; a fresh one runs in the background. */
  refreshing: false,
  status: { entries: 0, builtAt: 0, building: false, scanned: 0, watching: false } as IndexStatus,
  /** Filters in the query that could not be read, e.g. `größe:viel`. */
  invalid: [] as string[],
});

/** Without a folder (the drive overview) the search box only filters the list. */
export const searching = () => (search.everywhere || state.path !== "") && state.filter.trim() !== "";

let token = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
/** A folder search reads the folder once when it starts and reuses that while the query is refined. */
let fresh = true;

async function run() {
  const query = state.filter.trim();
  const mine = ++token;
  if (!searching()) {
    if (search.loading && search.content) api.cancelContentSearch().catch(() => {});
    search.hits = [];
    search.total = 0;
    search.loading = false;
    return;
  }
  if (search.content) return runContent(query, mine);
  const { text, filter, invalid } = parseQuery(query);
  search.invalid = invalid;
  if (!text && !filter) {
    search.hits = [];
    search.total = 0;
    search.loading = false;
    return;
  }
  const within = search.everywhere ? null : state.path;
  const reread = within !== null && fresh;
  fresh = false;
  search.loading = true;
  search.reading = reread;
  try {
    const results = await api.search(text, LIMIT, within, reread, filter);
    if (mine !== token) return;
    search.hits = results.hits;
    search.total = results.total;
    search.elapsedMs = results.elapsedMs;
    search.refreshing = results.refreshing;
  } catch (e) {
    if (mine === token) toastError("Suche fehlgeschlagen", e);
  } finally {
    if (mine === token) search.loading = search.reading = false;
  }
}

/** Searches the contents of the files below the folder; hits arrive while it runs. */
async function runContent(query: string, mine: number) {
  search.hits = [];
  search.total = search.files = 0;
  search.loading = true;
  search.reading = search.refreshing = false;
  const events = new Channel<ContentEvent>();
  events.onmessage = (event) => {
    if (mine !== token) return;
    search.total = event.total;
    search.files = event.files;
    if (event.kind === "Hits") search.hits.push(...event.hits);
    else {
      search.elapsedMs = event.elapsedMs;
      search.loading = false;
    }
  };
  try {
    await api.searchContent(query, state.path, settings.contentPatterns, settings.contentDocuments, LIMIT, events);
  } catch (e) {
    if (mine === token) {
      search.loading = false;
      toastError("Suche fehlgeschlagen", e);
    }
  }
}

/** Searches again, e.g. after deleting hits (they are left out then). */
export async function rerunSearch() {
  if (!searching()) return;
  if (!search.content) return run();
  // Reading all files again would take long – only the hits that are gone are left out.
  const gone = new Set<string>();
  await Promise.all(search.hits.map((h) => api.stat(h.path).catch(() => gone.add(h.path))));
  if (gone.size) {
    search.hits = search.hits.filter((h) => !gone.has(h.path));
    search.total = Math.max(0, search.total - gone.size);
  }
}

/** Reads the folder again (F5) – finds what was added since the search started. */
export function refreshSearch() {
  fresh = true;
  run();
}

/** Starts searching everywhere and puts the cursor into the search box. */
export function searchEverywhere() {
  search.everywhere = true;
  const input = document.getElementById("search") as HTMLInputElement | null;
  input?.select();
}

export function rebuildIndex() {
  api.rebuildIndex().catch((e) => toastError("Index konnte nicht erneuert werden", e));
}

export async function initSearch() {
  watch(
    () => [state.filter, search.everywhere, search.content, settings.contentPatterns, settings.contentDocuments] as const,
    () => {
      clearTimeout(timer);
      // Reading file contents takes a while – started only once typing pauses.
      timer = setTimeout(run, search.content ? 350 : 120);
    },
  );
  // Searching all drives and searching contents exclude each other.
  watch(
    () => search.everywhere,
    (on) => on && (search.content = false),
  );
  watch(
    () => search.content,
    (on) => (on ? (search.everywhere = false) : api.cancelContentSearch().catch(() => {})),
  );
  // A new search (or one in another folder) reads the folder again.
  watch(
    () => [state.filter.trim() === "", state.path, search.everywhere],
    () => (fresh = true),
  );
  // Opening a folder (also from the results) goes back to searching that folder.
  watch(
    () => state.path,
    () => (search.everywhere = false),
  );
  // The folder was read again – the hits shown came from an older reading.
  await listen("folder-read", () => search.refreshing && !search.everywhere && rerunSearch());
  await listen<IndexStatus>("index-status", ({ payload }) => {
    const finished = search.status.building && !payload.building;
    search.status = payload;
    // Results from the old (or a missing) index are refreshed with the new one.
    if (!search.content && (finished || (payload.entries && !search.total))) run();
  });
  search.status = await api.searchStatus();
}
