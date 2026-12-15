//! ZIP archives: shown like folders (`C:\x\a.zip\sub\b.txt`), read only; packing and unpacking.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::files::{unique, virtual_entry, Entry};

fn is_zip(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) && path.is_file()
}

/// `C:\x\a.zip\sub\b.txt` → (`C:\x\a.zip`, `sub/b.txt`); `C:\x\a.zip` → (`C:\x\a.zip`, ``).
pub fn split(path: &Path) -> Option<(PathBuf, String)> {
    let archive = path.ancestors().find(|p| is_zip(p))?;
    let inner = path.strip_prefix(archive).ok()?;
    let parts: Vec<String> = inner.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    Some((archive.to_path_buf(), parts.join("/")))
}

fn open(archive: &Path) -> Result<ZipArchive<File>, String> {
    let file = File::open(archive).map_err(|e| e.to_string())?;
    ZipArchive::new(file).map_err(|e| format!("Kein gültiges ZIP-Archiv: {e}"))
}

// ---------------------------------------------------------------------------
// Times: ZIP stores local time without zone.

#[cfg(windows)]
mod time {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{
        FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime, TzSpecificLocalTimeToSystemTime,
    };

    /// 100 ns steps between 1601 and 1970.
    const EPOCH: u64 = 116_444_736_000_000_000;

    pub fn from_zip(dt: zip::DateTime) -> Option<SystemTime> {
        let local = SYSTEMTIME {
            wYear: dt.year(),
            wMonth: dt.month().into(),
            wDayOfWeek: 0,
            wDay: dt.day().into(),
            wHour: dt.hour().into(),
            wMinute: dt.minute().into(),
            wSecond: dt.second().into(),
            wMilliseconds: 0,
        };
        let mut utc = SYSTEMTIME { ..local };
        let mut ft = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        // SAFETY: plain conversions between valid structs.
        let ok = unsafe {
            TzSpecificLocalTimeToSystemTime(std::ptr::null(), &local, &mut utc) != 0 && SystemTimeToFileTime(&utc, &mut ft) != 0
        };
        let ticks = (u64::from(ft.dwHighDateTime) << 32 | u64::from(ft.dwLowDateTime)).checked_sub(EPOCH)?;
        ok.then(|| UNIX_EPOCH + Duration::from_nanos(ticks * 100))
    }

    pub fn to_zip(time: SystemTime) -> Option<zip::DateTime> {
        let ticks = time.duration_since(UNIX_EPOCH).ok()?.as_nanos() as u64 / 100 + EPOCH;
        let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
        let mut utc: SYSTEMTIME = unsafe { std::mem::zeroed() };
        let mut local: SYSTEMTIME = unsafe { std::mem::zeroed() };
        // SAFETY: plain conversions between valid structs.
        let ok = unsafe {
            FileTimeToSystemTime(&ft, &mut utc) != 0 && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) != 0
        };
        if !ok {
            return None;
        }
        zip::DateTime::from_date_and_time(
            local.wYear,
            local.wMonth as u8,
            local.wDay as u8,
            local.wHour as u8,
            local.wMinute as u8,
            local.wSecond as u8,
        )
        .ok()
    }
}

#[cfg(not(windows))]
mod time {
    use std::time::SystemTime;
    pub fn from_zip(_: zip::DateTime) -> Option<SystemTime> {
        None
    }
    pub fn to_zip(_: SystemTime) -> Option<zip::DateTime> {
        None
    }
}

fn millis(time: Option<SystemTime>) -> u64 {
    time.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)
}

// ---------------------------------------------------------------------------
// Reading

/// The entries directly in `inner` (`` = top level). Folders often have no entry of their own, only
/// their files (`sub/a.txt`) – those are shown too.
pub fn list(archive: &Path, inner: &str) -> Result<Vec<Entry>, String> {
    let mut zip = open(archive)?;
    let prefix = if inner.is_empty() { String::new() } else { format!("{inner}/") };
    let base = archive.join(inner.replace('/', "\\"));
    // Lower-case name → (name, is_dir, size, modified)
    let mut found: HashMap<String, (String, bool, u64, u64)> = HashMap::new();
    let mut seen_inner = inner.is_empty();
    for i in 0..zip.len() {
        let Ok(file) = zip.by_index_raw(i) else { continue };
        let name = file.name().replace('\\', "/");
        let Some(rest) = name.strip_prefix(&prefix) else { continue };
        seen_inner = true;
        let rest = rest.trim_start_matches('/');
        if rest.is_empty() {
            continue;
        }
        let (first, below) = match rest.split_once('/') {
            Some((first, below)) => (first, !below.is_empty() || file.is_dir()),
            None => (rest, file.is_dir()),
        };
        let direct = !rest.trim_end_matches('/').contains('/');
        let modified = if direct { millis(file.last_modified().and_then(time::from_zip)) } else { 0 };
        let size = if direct && !below { file.size() } else { 0 };
        let item = found.entry(first.to_lowercase()).or_insert_with(|| (first.to_owned(), below, 0, 0));
        item.1 |= below;
        if direct {
            item.2 = size;
            item.3 = modified;
        }
    }
    if !seen_inner {
        return Err(format!("„{inner}“ gibt es im Archiv nicht"));
    }
    Ok(found
        .into_values()
        .map(|(name, is_dir, size, modified)| virtual_entry(base.join(&name), name, is_dir, size, modified))
        .collect())
}

/// Writes `inner` (a file, a folder or `` for everything) of the archive to `target`.
fn extract_to(zip: &mut ZipArchive<File>, inner: &str, target: &Path) -> Result<(), String> {
    let inner_path = Path::new(inner);
    let mut any = false;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| match e {
            zip::result::ZipError::UnsupportedArchive(m) if m.contains("assword") => "Das Archiv ist verschlüsselt".to_owned(),
            e => e.to_string(),
        })?;
        // Names like `../x` are skipped: nothing may land outside the target.
        let Some(safe) = file.enclosed_name() else { continue };
        let Ok(rel) = safe.strip_prefix(inner_path) else { continue };
        any = true;
        let out = if rel.as_os_str().is_empty() { target.to_path_buf() } else { target.join(rel) };
        if file.is_dir() {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut writer = File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        io::copy(&mut file, &mut writer).map_err(|e| format!("{}: {e}", out.display()))?;
        if let Some(time) = file.last_modified().and_then(time::from_zip) {
            let _ = writer.set_modified(time);
        }
    }
    if !any {
        return Err(format!("„{inner}“ gibt es im Archiv nicht"));
    }
    if inner.is_empty() {
        fs::create_dir_all(target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Unpacks each path into `dest`: a ZIP file into a folder named like it, an entry inside an archive
/// as itself. Returns what was created.
fn extract_all(paths: &[String], dest: &Path) -> Result<Vec<String>, String> {
    let mut created = Vec::new();
    for path in paths {
        let path = PathBuf::from(path);
        let (archive, inner) = split(&path).ok_or_else(|| format!("„{}“ ist kein ZIP-Archiv", path.display()))?;
        let mut zip = open(&archive)?;
        let name = if inner.is_empty() {
            archive.file_stem().unwrap_or_default().to_string_lossy().into_owned()
        } else {
            path.file_name().unwrap_or_default().to_string_lossy().into_owned()
        };
        let target = unique(dest, &name);
        extract_to(&mut zip, &inner, &target)?;
        created.push(target.to_string_lossy().into_owned());
    }
    Ok(created)
}

#[tauri::command]
pub async fn extract(paths: Vec<String>, dest: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || extract_all(&paths, Path::new(&dest)))
        .await
        .map_err(|e| e.to_string())?
}

/// A file inside an archive, unpacked into the temp folder so a program can open it.
#[tauri::command]
pub async fn extract_temp(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use std::hash::{Hash, Hasher};
        let path = PathBuf::from(path);
        let (archive, inner) = split(&path).ok_or("Kein Pfad in einem ZIP-Archiv")?;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        path.hash(&mut hasher);
        let dir = std::env::temp_dir().join("mrfilesys-zip").join(format!("{:016x}", hasher.finish()));
        let target = dir.join(path.file_name().unwrap_or_default());
        let _ = fs::remove_dir_all(&dir);
        extract_to(&mut open(&archive)?, &inner, &target)?;
        Ok(target.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Packing

fn add(zip: &mut ZipWriter<File>, path: &Path, name: &str) -> Result<(), String> {
    let meta = fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(meta.len() > u32::MAX as u64);
    if let Some(time) = meta.modified().ok().and_then(time::to_zip) {
        options = options.last_modified_time(time);
    }
    if meta.is_dir() {
        zip.add_directory(name, options).map_err(|e| e.to_string())?;
        let mut children: Vec<_> = fs::read_dir(path).map_err(|e| e.to_string())?.flatten().collect();
        children.sort_by_key(|c| c.file_name());
        for child in children {
            add(zip, &child.path(), &format!("{name}/{}", child.file_name().to_string_lossy()))?;
        }
    } else {
        zip.start_file(name, options).map_err(|e| e.to_string())?;
        let mut file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        io::copy(&mut file, zip).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// Packs `paths` (all in one folder) into a new ZIP next to them: `name.zip` for one entry, otherwise
/// named after the folder.
fn compress_all(paths: &[String]) -> Result<String, String> {
    let first = Path::new(paths.first().ok_or("Nichts ausgewählt")?);
    let dir = first.parent().ok_or("Ein Laufwerk lässt sich nicht packen")?;
    let stem = if paths.len() == 1 {
        let name = first.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if first.is_dir() { name } else { Path::new(&name).file_stem().unwrap_or_default().to_string_lossy().into_owned() }
    } else {
        dir.file_name().map_or_else(|| "Archiv".to_owned(), |n| n.to_string_lossy().into_owned())
    };
    let target = unique(dir, &format!("{stem}.zip"));
    let result = (|| {
        let mut zip = ZipWriter::new(File::create(&target).map_err(|e| e.to_string())?);
        for path in paths {
            let path = Path::new(path);
            add(&mut zip, path, &path.file_name().unwrap_or_default().to_string_lossy())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&target);
        return Err(e);
    }
    Ok(target.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn compress(paths: Vec<String>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || compress_all(&paths)).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mrfilesys-zip-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(entries: &[Entry]) -> Vec<String> {
        let mut names: Vec<String> = entries.iter().map(|e| e.name.clone()).collect();
        names.sort();
        names
    }

    #[test]
    fn packs_browses_and_unpacks() {
        let dir = temp_dir("roundtrip");
        fs::create_dir_all(dir.join("Projekt").join("src")).unwrap();
        fs::write(dir.join("Projekt").join("README.md"), "hallo").unwrap();
        fs::write(dir.join("Projekt").join("src").join("main.rs"), "fn main() {}").unwrap();
        let p = |name: &str| dir.join(name).to_string_lossy().into_owned();

        let zip = compress_all(&[p("Projekt")]).unwrap();
        assert_eq!(zip, p("Projekt.zip"));
        let zip = PathBuf::from(zip);

        assert_eq!(split(&zip.join("src").join("main.rs")), Some((zip.clone(), "src/main.rs".to_owned())));
        assert_eq!(split(&zip), Some((zip.clone(), String::new())));
        assert_eq!(split(&dir.join("Projekt")), None);

        let top = list(&zip, "").unwrap();
        assert_eq!(names(&top), ["Projekt"]);
        let inside = list(&zip, "Projekt").unwrap();
        assert_eq!(names(&inside), ["README.md", "src"]);
        let readme = inside.iter().find(|e| e.name == "README.md").unwrap();
        assert_eq!(readme.path, zip.join("Projekt").join("README.md").to_string_lossy());
        assert!(list(&zip, "gibtsnicht").is_err());

        // One file, a folder, the whole archive.
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        let inner = |rel: &str| zip.join(rel).to_string_lossy().into_owned();
        let made = extract_all(&[inner("Projekt\\README.md"), inner("Projekt\\src")], &out).unwrap();
        assert_eq!(fs::read_to_string(&made[0]).unwrap(), "hallo");
        assert_eq!(fs::read_to_string(Path::new(&made[1]).join("main.rs")).unwrap(), "fn main() {}");
        let whole = extract_all(&[zip.to_string_lossy().into_owned()], &out).unwrap();
        assert_eq!(whole[0], out.join("Projekt").to_string_lossy());
        assert!(out.join("Projekt").join("Projekt").join("src").join("main.rs").is_file());

        // Packing several entries names the archive after their folder.
        let several = compress_all(&[p("Projekt"), p("out")]).unwrap();
        assert!(several.ends_with(&format!("{}.zip", dir.file_name().unwrap().to_string_lossy())));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keeps_times_and_lists_folders_without_entries() {
        let dir = temp_dir("times");
        let zip_path = dir.join("a.zip");
        let mut zip = ZipWriter::new(File::create(&zip_path).unwrap());
        let time = zip::DateTime::from_date_and_time(2024, 6, 15, 12, 30, 0).unwrap();
        zip.start_file("x/y/z.txt", SimpleFileOptions::default().last_modified_time(time)).unwrap();
        io::Write::write_all(&mut zip, b"z").unwrap();
        zip.finish().unwrap();

        assert_eq!(names(&list(&zip_path, "").unwrap()), ["x"]);
        assert_eq!(names(&list(&zip_path, "x").unwrap()), ["y"]);
        let files = list(&zip_path, "x/y").unwrap();
        assert_eq!(files[0].size, 1);
        let back = time::to_zip(UNIX_EPOCH + Duration::from_millis(files[0].modified)).unwrap();
        assert_eq!((back.year(), back.month(), back.day(), back.hour(), back.minute()), (2024, 6, 15, 12, 30));
        fs::remove_dir_all(dir).unwrap();
    }
}
