import { toast, toastError } from "@mrtools/ui/lib/toast";
import { api } from "./api";
import { formatCount } from "./format";
import { baseName } from "./paths";

/** Something done that can be taken back (Ctrl+Z), like in Explorer. */
interface Step {
  /** "Umbenennen von „a“", shown when undoing. */
  label: string;
  run: () => Promise<unknown>;
}

const MAX_STEPS = 50;
const steps: Step[] = [];
/** Called after a step was undone – refreshes the folder and the search (set by the store, avoids an import cycle). */
let afterUndo: () => void = () => {};

export function onUndone(callback: () => void) {
  afterUndo = callback;
}

function remember(label: string, run: () => Promise<unknown>) {
  steps.push({ label, run });
  if (steps.length > MAX_STEPS) steps.shift();
}

/** For the labels "Umbenennen von …": „name“ or "3 Elementen". */
const items = (paths: string[]) => (paths.length === 1 ? `„${baseName(paths[0])}“` : `${formatCount(paths.length)} Elementen`);

/** Renames as `[old path, new path]` – undone by renaming back. */
export function rememberRenames(pairs: [string, string][]) {
  if (!pairs.length) return;
  // All at once, so swapped names do not get in each other's way.
  remember(`Umbenennen von ${items(pairs.map((p) => p[0]))}`, () =>
    api.renameMany(pairs.map(([old, renamed]) => [renamed, baseName(old)])),
  );
}

export function rememberCreated(path: string) {
  remember(`Anlegen von „${baseName(path)}“`, () => api.recycle([path]));
}

export function rememberRecycled(paths: string[]) {
  // Called right after recycling – later deletions of the same paths are not taken back by this step.
  const when = Date.now();
  if (paths.length) remember(`Löschen von ${items(paths)}`, () => api.restore(paths, when));
}

/** New items of a copy or move as `[source, where it ended up]`. */
export function rememberTransfer(op: "copy" | "move", placed: [string, string][]) {
  if (!placed.length) return;
  const label = `${op === "move" ? "Verschieben" : "Kopieren"} von ${items(placed.map((p) => p[0]))}`;
  remember(label, () => (op === "move" ? api.moveBack(placed) : api.recycle(placed.map((p) => p[1]))));
}

export const canUndo = () => steps.length > 0;

/** Takes back the last step. Copies go into the recycle bin; permanent deletions cannot be undone. */
export async function undo() {
  const step = steps.pop();
  if (!step) return toast("info", "Nichts rückgängig zu machen");
  try {
    await step.run();
    toast("success", "Rückgängig gemacht", step.label);
  } catch (e) {
    toastError(`${step.label} konnte nicht rückgängig gemacht werden`, e);
  }
  afterUndo();
}
