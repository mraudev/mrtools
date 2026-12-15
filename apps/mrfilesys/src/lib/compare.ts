import { joinPath } from "./paths";

export type DiffState = "onlyLeft" | "onlyRight" | "leftNewer" | "rightNewer" | "different";

export interface DiffSide {
  isDir: boolean;
  size: number;
  modified: number;
}

/** One difference between two folders (see `compare.rs`). */
export interface Difference {
  /** Relative to both folders. */
  path: string;
  state: DiffState;
  left: DiffSide | null;
  right: DiffSide | null;
}

export type Direction = "toRight" | "toLeft" | "both";

export interface SyncPlan {
  /** `[source, destination]` – destinations are free once `recycle` is done. */
  copies: [string, string][];
  /** Replaced or extra entries – into the recycle bin first, so nothing is lost. */
  recycle: string[];
  /** Differences left alone (e.g. the target is newer). */
  skipped: number;
}

/**
 * What to do to make the folders the same. One direction copies what is missing or newer; `mirror`
 * makes the target an exact copy (extra entries removed, newer ones replaced). Both directions copy
 * the newer side each way and leave unclear cases (same date, different size) alone.
 */
export function syncPlan(diffs: Difference[], left: string, right: string, direction: Direction, mirror: boolean): SyncPlan {
  const plan: SyncPlan = { copies: [], recycle: [], skipped: 0 };
  const l = (d: Difference) => joinPath(left, d.path);
  const r = (d: Difference) => joinPath(right, d.path);
  const copy = (from: string, to: string, replace: boolean) => {
    if (replace) plan.recycle.push(to);
    plan.copies.push([from, to]);
  };
  for (const d of diffs) {
    if (direction === "both") {
      if (d.state === "onlyLeft") copy(l(d), r(d), false);
      else if (d.state === "onlyRight") copy(r(d), l(d), false);
      else if (d.state === "leftNewer") copy(l(d), r(d), true);
      else if (d.state === "rightNewer") copy(r(d), l(d), true);
      else plan.skipped++;
      continue;
    }
    const toRight = direction === "toRight";
    const [from, to] = toRight ? [l(d), r(d)] : [r(d), l(d)];
    const [missing, extra, newer] = toRight
      ? (["onlyLeft", "onlyRight", "leftNewer"] as const)
      : (["onlyRight", "onlyLeft", "rightNewer"] as const);
    if (d.state === missing) copy(from, to, false);
    else if (d.state === newer) copy(from, to, true);
    else if (d.state === extra) {
      if (mirror) plan.recycle.push(to);
    } else if (mirror) copy(from, to, true);
    else plan.skipped++;
  }
  return plan;
}
