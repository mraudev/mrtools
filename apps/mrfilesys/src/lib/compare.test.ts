import { describe, expect, it } from "vitest";
import { syncPlan, type Difference, type DiffState } from "./compare";

const side = { isDir: false, size: 1, modified: 0 };
const diff = (path: string, state: DiffState): Difference => ({ path, state, left: side, right: side });
const diffs = [
  diff("a.txt", "onlyLeft"),
  diff("b.txt", "onlyRight"),
  diff("sub\\c.txt", "leftNewer"),
  diff("d.txt", "rightNewer"),
  diff("e.txt", "different"),
];

describe("syncPlan", () => {
  it("copies what is missing or newer to the right", () => {
    expect(syncPlan(diffs, "C:\\L", "D:\\R", "toRight", false)).toEqual({
      copies: [
        ["C:\\L\\a.txt", "D:\\R\\a.txt"],
        ["C:\\L\\sub\\c.txt", "D:\\R\\sub\\c.txt"],
      ],
      recycle: ["D:\\R\\sub\\c.txt"],
      skipped: 2,
    });
  });

  it("mirrors exactly when asked", () => {
    const plan = syncPlan(diffs, "C:\\L", "D:\\R", "toLeft", true);
    expect(plan.copies).toEqual([
      ["D:\\R\\b.txt", "C:\\L\\b.txt"],
      ["D:\\R\\sub\\c.txt", "C:\\L\\sub\\c.txt"],
      ["D:\\R\\d.txt", "C:\\L\\d.txt"],
      ["D:\\R\\e.txt", "C:\\L\\e.txt"],
    ]);
    expect(plan.recycle).toEqual(["C:\\L\\a.txt", "C:\\L\\sub\\c.txt", "C:\\L\\d.txt", "C:\\L\\e.txt"]);
    expect(plan.skipped).toBe(0);
  });

  it("copies the newer side both ways", () => {
    const plan = syncPlan(diffs, "C:\\L", "D:\\R", "both", false);
    expect(plan.copies).toEqual([
      ["C:\\L\\a.txt", "D:\\R\\a.txt"],
      ["D:\\R\\b.txt", "C:\\L\\b.txt"],
      ["C:\\L\\sub\\c.txt", "D:\\R\\sub\\c.txt"],
      ["D:\\R\\d.txt", "C:\\L\\d.txt"],
    ]);
    expect(plan.recycle).toEqual(["D:\\R\\sub\\c.txt", "C:\\L\\d.txt"]);
    expect(plan.skipped).toBe(1);
  });
});
