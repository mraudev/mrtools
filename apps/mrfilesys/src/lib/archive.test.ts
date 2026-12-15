import { describe, expect, it, vi } from "vitest";

vi.mock("./api", () => ({ api: {} }));
vi.mock("./store", () => ({ refresh: () => {} }));

const { archiveRoot, inArchive, isZip } = await import("./archive");

describe("archive paths", () => {
  it("tells archives and their contents apart", () => {
    expect(isZip("C:\\x\\Fotos.ZIP")).toBe(true);
    expect(inArchive("C:\\x\\Fotos.zip")).toBe(true);
    expect(inArchive("C:\\x\\Fotos.zip\\2024\\a.jpg")).toBe(true);
    expect(inArchive("C:\\x\\Fotos.zipper\\a.jpg")).toBe(false);
    expect(archiveRoot("C:\\x\\Fotos.zip\\2024\\a.jpg")).toBe("C:\\x\\Fotos.zip");
    expect(archiveRoot("C:\\x\\Fotos.zip")).toBe("C:\\x\\Fotos.zip");
    expect(archiveRoot("C:\\x")).toBe("");
  });
});
