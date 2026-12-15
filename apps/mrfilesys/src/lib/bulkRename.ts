/** Several names at once: by pattern (`Urlaub {n:3}`) or search & replace, optionally changing case. */
export interface RenameOptions {
  mode: "pattern" | "replace";
  /** `{name}` the old name, `{n}` / `{n:3}` a number (padded to 3 digits), `{datum}` the date changed. */
  pattern: string;
  start: number;
  find: string;
  replace: string;
  regex: boolean;
  matchCase: boolean;
  /** Only the name before the extension is changed. */
  keepExtension: boolean;
  letterCase: "keep" | "lower" | "upper" | "title";
}

export interface RenameItem {
  name: string;
  isDir: boolean;
  /** ms since 1970. */
  modified: number;
}

export interface NewName {
  name: string;
  error?: string;
  unchanged: boolean;
}

export const defaultOptions = (): RenameOptions => ({
  mode: "pattern",
  pattern: "{name}",
  start: 1,
  find: "",
  replace: "",
  regex: false,
  matchCase: false,
  keepExtension: true,
  letterCase: "keep",
});

/** Name and extension (with dot); folders and `.gitignore` have none. */
function split(item: RenameItem, keepExtension: boolean): [string, string] {
  const i = item.name.lastIndexOf(".");
  if (!keepExtension || item.isDir || i <= 0) return [item.name, ""];
  return [item.name.slice(0, i), item.name.slice(i)];
}

const pad = (n: number, width: number) => String(n).padStart(width, "0");
const date = (ms: number) => {
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1, 2)}-${pad(d.getDate(), 2)}`;
};

function changeCase(text: string, letterCase: RenameOptions["letterCase"]): string {
  if (letterCase === "lower") return text.toLocaleLowerCase("de");
  if (letterCase === "upper") return text.toLocaleUpperCase("de");
  if (letterCase === "title") return text.toLocaleLowerCase("de").replace(/(^|[\s_\-.(])(\p{L})/gu, (_, sep, c) => sep + c.toLocaleUpperCase("de"));
  return text;
}

/** The new names for `items` in this order, with problems marked (the backend checks names on disk). */
export function newNames(items: RenameItem[], options: RenameOptions): NewName[] {
  let search: RegExp | null = null;
  let regexError = "";
  if (options.mode === "replace" && options.find) {
    try {
      const flags = options.matchCase ? "g" : "gi";
      search = new RegExp(options.regex ? options.find : options.find.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), flags);
    } catch (e) {
      regexError = `Ungültiger Ausdruck: ${(e as Error).message}`;
    }
  }
  const names = items.map((item, i) => {
    const [stem, ext] = split(item, options.keepExtension);
    let next = stem;
    if (options.mode === "pattern") {
      next = options.pattern.replace(/\{(name|n|datum)(?::(\d+))?\}/g, (_, key: string, width?: string) => {
        if (key === "name") return stem;
        if (key === "datum") return date(item.modified);
        return pad(options.start + i, Number(width ?? 1));
      });
    } else if (search) {
      next = stem.replace(search, options.replace);
    }
    return changeCase(next, options.letterCase) + ext;
  });

  const counts = new Map<string, number>();
  for (const name of names) counts.set(name.toLowerCase(), (counts.get(name.toLowerCase()) ?? 0) + 1);
  return names.map((name, i) => {
    const unchanged = name === items[i].name;
    let error = regexError || undefined;
    if (!error && !name.trim()) error = "Leerer Name";
    else if (!error && /[\\/:*?"<>|]/.test(name)) error = `Unerlaubtes Zeichen ${/[\\/:*?"<>|]/.exec(name)![0]}`;
    else if (!error && /[ .]$/.test(name)) error = "Name endet mit Punkt oder Leerzeichen";
    else if (!error && counts.get(name.toLowerCase())! > 1) error = "Name kommt mehrfach vor";
    return { name, error, unchanged };
  });
}
