import { describe, expect, it } from "vitest";
import { defaultOptions, newNames, type RenameItem, type RenameOptions } from "./bulkRename";

const files: RenameItem[] = [
  { name: "IMG_0001.JPG", isDir: false, modified: new Date(2026, 6, 4, 12).getTime() },
  { name: "IMG_0002.JPG", isDir: false, modified: new Date(2026, 6, 5, 12).getTime() },
  { name: "Notizen", isDir: true, modified: 0 },
];
const names = (options: Partial<RenameOptions>, items = files) =>
  newNames(items, { ...defaultOptions(), ...options }).map((n) => n.error ?? n.name);

describe("newNames", () => {
  it("numbers by pattern and keeps extensions", () => {
    expect(names({ pattern: "Urlaub {n:3}" })).toEqual(["Urlaub 001.JPG", "Urlaub 002.JPG", "Urlaub 003"]);
    expect(names({ pattern: "{datum} {name}", start: 5 }, files.slice(0, 1))).toEqual(["2026-07-04 IMG_0001.JPG"]);
    expect(names({ pattern: "{n}-{name}", start: 9 }, files.slice(0, 2))).toEqual(["9-IMG_0001.JPG", "10-IMG_0002.JPG"]);
  });

  it("searches and replaces, plain or with expressions", () => {
    expect(names({ mode: "replace", find: "img_", replace: "Foto " })).toEqual(["Foto 0001.JPG", "Foto 0002.JPG", "Notizen"]);
    expect(names({ mode: "replace", find: "img_", replace: "x", matchCase: true })).toEqual(["IMG_0001.JPG", "IMG_0002.JPG", "Notizen"]);
    expect(names({ mode: "replace", find: "IMG_0*(\\d+)", replace: "Bild $1", regex: true }, files.slice(0, 1))).toEqual(["Bild 1.JPG"]);
    // A dot in plain text is just a dot.
    expect(names({ mode: "replace", find: ".", replace: "-", keepExtension: false }, files.slice(0, 1))).toEqual(["IMG_0001-JPG"]);
  });

  it("changes letter case", () => {
    expect(names({ letterCase: "lower" }, files.slice(0, 1))).toEqual(["img_0001.JPG"]);
    expect(names({ letterCase: "lower", keepExtension: false }, files.slice(0, 1))).toEqual(["img_0001.jpg"]);
    expect(names({ letterCase: "title" }, [{ name: "mein bericht-final.txt", isDir: false, modified: 0 }])).toEqual([
      "Mein Bericht-Final.txt",
    ]);
  });

  it("marks problems", () => {
    expect(names({ pattern: "gleich" }, files.slice(0, 2))).toEqual(["Name kommt mehrfach vor", "Name kommt mehrfach vor"]);
    expect(names({ pattern: "a:b" }, files.slice(0, 1))).toEqual(["Unerlaubtes Zeichen :"]);
    expect(names({ pattern: "" }, files.slice(2))).toEqual(["Leerer Name"]);
    expect(names({ mode: "replace", find: "(", regex: true }, files.slice(0, 1))[0]).toMatch(/^Ungültiger Ausdruck/);
    expect(newNames(files.slice(0, 1), defaultOptions())[0].unchanged).toBe(true);
  });
});
