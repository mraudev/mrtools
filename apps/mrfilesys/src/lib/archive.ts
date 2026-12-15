import { toast, toastError } from "@mrtools/ui/lib/toast";
import { api } from "./api";
import { baseName, parentPath } from "./paths";
import { refresh } from "./store";
import { rememberCreated } from "./undo";

/** A ZIP file itself (a file named like that), regardless of where it is. */
export const isZip = (path: string) => /\.zip$/i.test(path);

/** A folder path in a ZIP archive or the archive itself – shown like a folder, but read only. For an entry,
 *  ask about its parent: a ZIP file in a normal folder can be renamed, moved and deleted. */
export const inArchive = (path: string) => /\.zip(\\|$)/i.test(path);

/** `C:\x\a.zip\sub` → `C:\x\a.zip`. */
export const archiveRoot = (path: string) => /^(.*?\.zip)(\\|$)/i.exec(path)?.[1] ?? "";

/** Tells that archives cannot be changed here; true if the folder `path` is (in) one. */
export function readOnly(path: string): boolean {
  if (!inArchive(path)) return false;
  toast("info", "ZIP-Archive lassen sich nur lesen", "Zum Ändern erst entpacken.");
  return true;
}

/** Unpacks ZIP files (each into a folder named like it) or entries of an archive into `dest`. */
export async function extractPaths(paths: string[], dest: string) {
  if (readOnly(dest)) return;
  try {
    toast("info", paths.length === 1 ? `Entpacke „${baseName(paths[0])}“ …` : "Entpacke …");
    const created = await api.extract(paths, dest);
    created.forEach(rememberCreated);
    await refresh({ select: created });
  } catch (e) {
    toastError("Entpacken fehlgeschlagen", e);
  }
}

/** Packs entries of one folder into a new ZIP next to them. */
export async function compressPaths(paths: string[]) {
  if (!paths.length || readOnly(parentPath(paths[0]))) return;
  try {
    toast("info", "Packe …");
    const zip = await api.compress(paths);
    rememberCreated(zip);
    await refresh({ select: [zip] });
  } catch (e) {
    toastError("Packen fehlgeschlagen", e);
  }
}

/** A file in an archive is unpacked into the temp folder first. */
export async function openInArchive(path: string) {
  try {
    await api.openPath(await api.extractTemp(path));
  } catch (e) {
    toastError("Datei konnte nicht geöffnet werden", e);
  }
}
