import { extensionsOf, type Kind } from "./fileTypes";

/** Limits beyond the name, applied by the backend (`Filter` in `src-tauri/src/search.rs`). */
export interface Filter {
  minSize?: number;
  maxSize?: number;
  /** ms since 1970. */
  after?: number;
  before?: number;
  /** true: only folders, false: only files. */
  dirs?: boolean;
  /** Lower case, without the dot. */
  extensions?: string[];
}

export interface ParsedQuery {
  /** The query without the filters – names, `*.pdf`, path parts. */
  text: string;
  filter: Filter | null;
  /** Filters that could not be read, e.g. `größe:viel`. */
  invalid: string[];
}

const DAY = 24 * 60 * 60 * 1000;
const UNITS: Record<string, number> = { "": 1, b: 1, k: 1024, kb: 1024, m: 1024 ** 2, mb: 1024 ** 2, g: 1024 ** 3, gb: 1024 ** 3, t: 1024 ** 4, tb: 1024 ** 4 };

/** `1,5GB`, `500 kb`, `12` → bytes. */
function bytes(text: string): number | null {
  const match = /^(\d+(?:[.,]\d+)?)\s*([a-z]*)$/i.exec(text.trim());
  const unit = match && UNITS[match[2].toLowerCase()];
  return match && unit ? Math.round(Number(match[1].replace(",", ".")) * unit) : null;
}

/** `2026-03-01` or `1.3.2026` → local midnight of that day. */
function day(text: string): Date | null {
  let match = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(text);
  if (match) return new Date(Number(match[1]), Number(match[2]) - 1, Number(match[3]));
  match = /^(\d{1,2})\.(\d{1,2})\.(\d{4})$/.exec(text);
  if (match) return new Date(Number(match[3]), Number(match[2]) - 1, Number(match[1]));
  return null;
}

const midnight = (date: Date) => new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();

/** `>1GB`, `<10mb`, `1mb-10mb`, `leer`, `1gb` (at least). */
function sizeFilter(value: string): Filter | null {
  if (value === "leer") return { maxSize: 0 };
  const range = /^([^-]+)-([^-]+)$/.exec(value);
  if (range) {
    const [min, max] = [bytes(range[1]), bytes(range[2])];
    return min !== null && max !== null ? { minSize: min, maxSize: max } : null;
  }
  const match = /^(>=|<=|>|<|=)?(.+)$/.exec(value)!;
  const size = bytes(match[2]);
  if (size === null) return null;
  switch (match[1]) {
    case "<":
      return { maxSize: Math.max(0, size - 1) };
    case "<=":
      return { maxSize: size };
    case "=":
      return { minSize: size, maxSize: size };
    case ">":
      return { minSize: size + 1 };
    default:
      return { minSize: size };
  }
}

/** `heute`, `gestern`, `woche`, `monat`, `jahr`, `>2026-01-01`, `<1.1.2026`, `2026-03-01` (that day). */
function dateFilter(value: string, now: Date): Filter | null {
  const today = midnight(now);
  const recent: Record<string, Filter> = {
    heute: { after: today },
    gestern: { after: today - DAY, before: today },
    woche: { after: now.getTime() - 7 * DAY },
    monat: { after: now.getTime() - 30 * DAY },
    jahr: { after: now.getTime() - 365 * DAY },
  };
  if (recent[value]) return recent[value];
  const match = /^(>=|<=|>|<)?(.+)$/.exec(value)!;
  const date = day(match[2]);
  if (!date) return null;
  const start = date.getTime();
  // The next midnight – not start + 24 h, days around the change to summer time are shorter or longer.
  const end = new Date(date.getFullYear(), date.getMonth(), date.getDate() + 1).getTime();
  switch (match[1]) {
    case ">":
      return { after: end };
    case ">=":
      return { after: start };
    case "<":
      return { before: start };
    case "<=":
      return { before: end };
    default:
      return { after: start, before: end };
  }
}

const TYPE_NAMES: Record<string, Kind | "dokument"> = {
  bild: "image",
  bilder: "image",
  video: "video",
  videos: "video",
  audio: "audio",
  musik: "audio",
  archiv: "archive",
  code: "code",
  text: "text",
  tabelle: "table",
  pdf: "pdf",
  programm: "program",
  dokument: "dokument",
};
const DOCUMENTS = ["pdf", "doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "ppt", "pptx", "odp", "txt", "md"];

/** `bild`, `ordner`, `datei`, `bild,video`, … */
function typeFilter(value: string): Filter | null {
  const names = value.split(",").filter(Boolean);
  if (names.length === 1 && (names[0] === "ordner" || names[0] === "datei")) return { dirs: names[0] === "ordner" };
  const extensions: string[] = [];
  for (const name of names) {
    const kind = TYPE_NAMES[name];
    if (!kind) return null;
    extensions.push(...(kind === "dokument" ? DOCUMENTS : extensionsOf(kind)));
  }
  return extensions.length ? { dirs: false, extensions } : null;
}

const KEYS: Record<string, "size" | "date" | "type"> = {
  größe: "size",
  groesse: "size",
  size: "size",
  geändert: "date",
  geaendert: "date",
  datum: "date",
  modified: "date",
  typ: "type",
  type: "type",
};

/** Splits `bericht größe:>1MB geändert:woche typ:pdf` into the name part and the filter. */
export function parseQuery(query: string, now = new Date()): ParsedQuery {
  const words: string[] = [];
  const invalid: string[] = [];
  let filter: Filter | null = null;
  for (const word of query.trim().split(/\s+/).filter(Boolean)) {
    const match = /^(\p{L}+):(.*)$/iu.exec(word);
    const key = match && KEYS[match[1].toLowerCase()];
    if (!match || !key) {
      words.push(word);
      continue;
    }
    const value = match[2].toLowerCase();
    const part = key === "size" ? sizeFilter(value) : key === "date" ? dateFilter(value, now) : typeFilter(value);
    if (part) filter = { ...(filter ?? {}), ...part };
    else invalid.push(word);
  }
  return { text: words.join(" "), filter, invalid };
}
