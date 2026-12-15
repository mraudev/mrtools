import { nextTick, reactive, watch } from "vue";
import { api } from "./api";
import { onRefreshed, refresh, selectOnly, settings, state } from "./store";
import type { Entry } from "./types";

/**
 * Two folders side by side. The active pane lives in `state` like a single one (so everything else
 * works unchanged); the other one waits as a snapshot and changes places with it when clicked.
 */
export interface PaneSnapshot {
  path: string;
  history: string[];
  historyIndex: number;
  selected: string[];
  focused: string;
  filter: string;
  entries: Entry[];
}

export type Side = "left" | "right";

export const panes = reactive({ active: "left" as Side, other: null as PaneSnapshot | null });

const blank = (path: string): PaneSnapshot => ({
  path,
  history: [path],
  historyIndex: 0,
  selected: [],
  focused: "",
  filter: "",
  entries: [],
});

function capture(): PaneSnapshot {
  return {
    path: state.path,
    history: [...state.history],
    historyIndex: state.historyIndex,
    selected: [...state.selected],
    focused: state.focused,
    filter: state.filter,
    entries: state.entries,
  };
}

/** The other pane becomes the active one; keyboard focus moves along. */
export function switchPane() {
  const other = panes.other;
  if (!other || state.loading) return;
  const mine = capture();
  Object.assign(state, {
    path: other.path,
    history: other.history,
    historyIndex: other.historyIndex,
    selected: new Set(other.selected),
    focused: other.focused,
    filter: other.filter,
    entries: other.entries,
    renaming: "",
  });
  settings.lastPath = other.path;
  panes.other = mine;
  panes.active = panes.active === "left" ? "right" : "left";
  refresh({ quiet: true });
  nextTick(() => document.getElementById("file-list")?.focus());
}

/** A click into the inactive pane activates it – on an entry, that entry gets selected. */
export function activatePane(path?: string) {
  switchPane();
  if (path) selectOnly(path);
}

export function toggleDualPane() {
  if (panes.other) {
    if (panes.active === "right") switchPane();
    panes.other = null;
  } else {
    // Starts with the same folder – the user navigates one side elsewhere.
    panes.other = { ...capture(), selected: [], focused: "", filter: "" };
  }
  settings.dualPane = panes.other !== null;
}

/** Reloads the inactive pane (after copying into it, a refresh of the active one, …). */
export async function refreshOther() {
  const other = panes.other;
  if (!other?.path) return;
  try {
    const entries = await api.listDir(other.path);
    if (panes.other === other) other.entries = entries;
  } catch {
    // Gone or not readable – stays as it was.
  }
}

export function initPanes() {
  if (settings.dualPane) {
    panes.other = blank(settings.otherPath);
    refreshOther();
  }
  onRefreshed(refreshOther);
  watch(
    () => panes.other?.path,
    (path) => path !== undefined && (settings.otherPath = path),
  );
}
