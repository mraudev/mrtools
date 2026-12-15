import { describe, expect, it } from "vitest";
import { parseQuery } from "./searchFilter";

const now = new Date(2026, 11, 15, 14, 30);
const midnight = new Date(2026, 11, 15).getTime();
const DAY = 24 * 60 * 60 * 1000;

describe("parseQuery", () => {
  it("keeps plain queries as they are", () => {
    expect(parseQuery("bericht *.pdf", now)).toEqual({ text: "bericht *.pdf", filter: null, invalid: [] });
    // Path parts with a colon are no filter.
    expect(parseQuery("c:\\projekte", now).filter).toBeNull();
  });

  it("reads sizes", () => {
    expect(parseQuery("größe:>1GB", now).filter).toEqual({ minSize: 1024 ** 3 + 1 });
    expect(parseQuery("größe:1,5mb", now).filter).toEqual({ minSize: 1.5 * 1024 ** 2 });
    expect(parseQuery("size:<10kb", now).filter).toEqual({ maxSize: 10 * 1024 - 1 });
    expect(parseQuery("größe:1mb-10mb", now).filter).toEqual({ minSize: 1024 ** 2, maxSize: 10 * 1024 ** 2 });
    expect(parseQuery("größe:leer", now).filter).toEqual({ maxSize: 0 });
  });

  it("reads dates in local time", () => {
    expect(parseQuery("geändert:heute", now).filter).toEqual({ after: midnight });
    expect(parseQuery("geändert:gestern", now).filter).toEqual({ after: midnight - DAY, before: midnight });
    expect(parseQuery("geändert:woche", now).filter).toEqual({ after: now.getTime() - 7 * DAY });
    const first = new Date(2026, 0, 1).getTime();
    const second = new Date(2026, 0, 2).getTime();
    expect(parseQuery("geändert:2026-01-01", now).filter).toEqual({ after: first, before: second });
    expect(parseQuery("datum:<1.1.2026", now).filter).toEqual({ before: first });
    expect(parseQuery("geändert:>=2026-01-01", now).filter).toEqual({ after: first });
  });

  it("reads types", () => {
    expect(parseQuery("typ:ordner", now).filter).toEqual({ dirs: true });
    const images = parseQuery("typ:bild", now).filter!;
    expect(images.dirs).toBe(false);
    expect(images.extensions).toContain("jpg");
    const both = parseQuery("typ:bild,video", now).filter!;
    expect(both.extensions).toContain("mp4");
    expect(parseQuery("typ:dokument", now).filter!.extensions).toContain("docx");
  });

  it("combines filters with the name part", () => {
    const parsed = parseQuery("urlaub typ:bild größe:>5MB", now);
    expect(parsed.text).toBe("urlaub");
    expect(parsed.filter).toMatchObject({ dirs: false, minSize: 5 * 1024 ** 2 + 1 });
  });

  it("reports filters it cannot read", () => {
    expect(parseQuery("größe:viel typ:blume x", now)).toEqual({ text: "x", filter: null, invalid: ["größe:viel", "typ:blume"] });
  });
});
