import { invoke, type Channel } from "@tauri-apps/api/core";
import type { Filter } from "./searchFilter";
import type { Difference } from "./compare";
import type {
  Media,
  DuplicateGroup,
  DuplicateProgress,
  Clipboard,
  ConflictChoice,
  ContentEvent,
  Drive,
  Entry,
  Hashes,
  IndexStatus,
  ItemInfo,
  Measure,
  SearchResults,
  TransferOp,
} from "./types";

/** Typed wrappers around the Rust commands in `src-tauri/src`. */
export const api = {
  listDrives: () => invoke<Drive[]>("list_drives"),
  listDir: (path: string) => invoke<Entry[]>("list_dir", { path }),
  stat: (path: string) => invoke<Entry>("stat", { path }),
  rename: (path: string, name: string) => invoke<string>("rename", { path, name }),
  /** `[path, new name]` – all at once, names may be swapped; returns the new paths. */
  /** ZIP files or entries inside archives → into `dest`; returns what was created. */
  extract: (paths: string[], dest: string) => invoke<string[]>("extract", { paths, dest }),
  extractTemp: (path: string) => invoke<string>("extract_temp", { path }),
  compress: (paths: string[]) => invoke<string>("compress", { paths }),
  findDuplicates: (dir: string, minSize: number, events: Channel<DuplicateProgress>) =>
    invoke<DuplicateGroup[]>("find_duplicates", { dir, minSize, events }),
  cancelDuplicates: () => invoke<void>("cancel_duplicates"),
  mediaInfo: (paths: string[]) => invoke<(Media | null)[]>("media_info", { paths }),
  startSync: (pairs: [string, string][]) => invoke<number>("start_sync", { pairs }),
  compareFolders: (left: string, right: string) => invoke<Difference[]>("compare_folders", { left, right }),
  diskspaceInstalled: () => invoke<boolean>("diskspace_installed"),
  openInDiskspace: (dir: string) => invoke<void>("open_in_diskspace", { dir }),
  renameMany: (renames: [string, string][]) => invoke<string[]>("rename_many", { renames }),
  create: (dir: string, name: string, folder: boolean) => invoke<string>("create", { dir, name, folder }),
  readText: (path: string) => invoke<string | null>("read_text", { path }),
  measure: (paths: string[]) => invoke<Measure>("measure", { paths }),
  itemInfo: (path: string) => invoke<ItemInfo>("item_info", { path }),
  setAttributes: (paths: string[], attrs: { readonly?: boolean; hidden?: boolean }) =>
    invoke<void>("set_attributes", { paths, readonly: attrs.readonly ?? null, hidden: attrs.hidden ?? null }),
  hashes: (path: string) => invoke<Hashes>("hashes", { path }),
  search: (query: string, limit: number, within: string | null, fresh: boolean, filter: Filter | null) =>
    invoke<SearchResults>("search", { query, limit, within, fresh, filter }),
  searchContent: (query: string, within: string, patterns: string, documents: boolean, limit: number, events: Channel<ContentEvent>) =>
    invoke<void>("search_content", { query, within, patterns, documents, limit, events }),
  cancelContentSearch: () => invoke<void>("cancel_content_search"),
  setContextMenu: (enabled: boolean) => invoke<void>("set_context_menu", { enabled }),
  searchStatus: () => invoke<IndexStatus>("search_status"),
  rebuildIndex: () => invoke<void>("rebuild_index"),
  openPath: (path: string) => invoke<void>("open_path", { path }),
  openWith: (path: string) => invoke<void>("open_with", { path }),
  properties: (path: string) => invoke<void>("properties", { path }),
  openTerminal: (dir: string) => invoke<void>("open_terminal", { dir }),
  recycle: (paths: string[]) => invoke<void>("recycle", { paths }),
  /** Puts items from the recycle bin back where they were. */
  /** `before`: only what was deleted by then (ms since 1970) – the same path may be in there twice. */
  restore: (paths: string[], before?: number) => invoke<void>("restore", { paths, before }),
  /** Undoes moves, given as `[original, moved to]`. */
  moveBack: (pairs: [string, string][]) => invoke<void>("move_back", { pairs }),
  checkConflicts: (paths: string[], target: string) => invoke<string[]>("check_conflicts", { paths, target }),
  startTransfer: (op: TransferOp, paths: string[], target: string, conflict: ConflictChoice) =>
    invoke<number>("start_transfer", { op, paths, target, conflict }),
  cancelTransfer: (id: number) => invoke<void>("cancel_transfer", { id }),
  clipboardSet: (paths: string[], cut: boolean) => invoke<void>("clipboard_set", { paths, cut }),
  clipboardGet: () => invoke<Clipboard>("clipboard_get"),
  clipboardClear: () => invoke<void>("clipboard_clear"),
  dragOut: (paths: string[]) => invoke<void>("drag_out", { paths }),
  deletePermanently: (paths: string[]) => invoke<number>("delete_permanently", { paths }),
  cancelDelete: (id: number) => invoke<void>("cancel_delete", { id }),
};
