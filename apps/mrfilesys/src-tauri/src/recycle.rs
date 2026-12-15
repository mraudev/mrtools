//! Restoring from the recycle bin (for undo). Windows keeps a deleted item as `$R<id>` in
//! `<drive>\$Recycle.Bin\<user SID>`, next to `$I<id>` with its original path – restoring is renaming
//! `$R<id>` back and removing `$I<id>`, which is what Explorer does as well.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// Original path and deletion time (FILETIME) from the contents of a `$I` file.
fn parse_info(bytes: &[u8]) -> Option<(String, u64)> {
    let u64_at = |pos: usize| bytes.get(pos..pos + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
    let deleted = u64_at(16)?;
    let units = match u64_at(0)? {
        // Windows Vista to 8: the path in a fixed field of 260 characters.
        1 => bytes.get(24..24 + 520)?,
        // Windows 10 and later: length in characters (with the final NUL), then the path.
        2 => {
            let len = u32::from_le_bytes(bytes.get(24..28)?.try_into().ok()?) as usize;
            bytes.get(28..28 + len * 2)?
        }
        _ => return None,
    };
    let units: Vec<u16> = units.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    Some((String::from_utf16_lossy(&units[..end]), deleted))
}

/// 100 ns steps between 1601 (FILETIME) and 1970.
const EPOCH: u64 = 116_444_736_000_000_000;

/// The newest `$R` item in the recycle bin that came from `original` – with `before` (ms since 1970)
/// the newest one deleted by then: the same path may have been deleted again later, e.g. a copy that
/// replaced it, and undo must bring back the right one.
fn find(original: &str, before: Option<u64>) -> Option<(PathBuf, PathBuf)> {
    // Clocks are read at slightly different moments; a second is plenty.
    let latest = before.map_or(u64::MAX, |ms| (ms + 1000) * 10_000 + EPOCH);
    let root: String = original.chars().take(3).collect();
    let bin = Path::new(&root).join("$Recycle.Bin");
    let mut best: Option<(u64, PathBuf, PathBuf)> = None;
    // One folder per user – only the own one can be read.
    for user in fs::read_dir(bin).ok()?.flatten() {
        let Ok(items) = fs::read_dir(user.path()) else { continue };
        for item in items.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_prefix("$I") else { continue };
            let Some((path, deleted)) = fs::read(item.path()).ok().as_deref().and_then(parse_info) else { continue };
            if path.eq_ignore_ascii_case(original) && deleted <= latest && best.as_ref().is_none_or(|b| deleted > b.0) {
                best = Some((deleted, item.path(), user.path().join(format!("$R{id}"))));
            }
        }
    }
    best.map(|(_, info, data)| (info, data))
}

fn restore_one(original: &str, before: Option<u64>) -> Result<(), String> {
    let name = Path::new(original).file_name().map_or(original.into(), |n| n.to_string_lossy());
    if fs::symlink_metadata(original).is_ok() {
        return Err(format!("„{name}“ existiert schon wieder"));
    }
    let (info, data) = find(original, before).ok_or_else(|| format!("„{name}“ ist nicht (mehr) im Papierkorb"))?;
    if let Some(parent) = Path::new(original).parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::rename(&data, original).map_err(|e| format!("„{name}“: {e}"))?;
    let _ = fs::remove_file(info);
    Ok(())
}

/// Puts items deleted into the recycle bin back where they were – those deleted by `before` (ms since
/// 1970, when given).
#[tauri::command]
pub async fn restore(paths: Vec<String>, before: Option<u64>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let errors: Vec<String> = paths.iter().filter_map(|p| restore_one(p, before).err()).collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("\n"))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info_v2(path: &str, deleted: u64) -> Vec<u8> {
        let units: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut bytes = Vec::new();
        bytes.extend(2u64.to_le_bytes());
        bytes.extend(123u64.to_le_bytes());
        bytes.extend(deleted.to_le_bytes());
        bytes.extend((units.len() as u32).to_le_bytes());
        bytes.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        bytes
    }

    #[test]
    fn reads_info_files() {
        assert_eq!(parse_info(&info_v2(r"C:\a\b.txt", 7)), Some((r"C:\a\b.txt".into(), 7)));
        let mut v1 = Vec::new();
        v1.extend(1u64.to_le_bytes());
        v1.extend(0u64.to_le_bytes());
        v1.extend(9u64.to_le_bytes());
        let mut field = [0u8; 520];
        for (i, u) in r"D:\x".encode_utf16().enumerate() {
            field[i * 2..i * 2 + 2].copy_from_slice(&u.to_le_bytes());
        }
        v1.extend(field);
        assert_eq!(parse_info(&v1), Some((r"D:\x".into(), 9)));
        assert_eq!(parse_info(b"kaputt"), None);
    }

    #[cfg(windows)]
    #[test]
    fn restores_from_the_recycle_bin() {
        let dir = std::env::temp_dir().join(format!("mrfilesys-restore-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("ordner")).unwrap();
        fs::write(dir.join("ordner").join("a.txt"), "x").unwrap();
        fs::write(dir.join("b.txt"), "inhalt").unwrap();
        let paths: Vec<String> =
            [dir.join("ordner"), dir.join("b.txt")].iter().map(|p| p.to_string_lossy().into_owned()).collect();
        crate::shell::recycle_paths(&paths).unwrap();
        assert!(!dir.join("b.txt").exists());

        tauri::async_runtime::block_on(restore(paths, None)).unwrap();
        assert_eq!(fs::read_to_string(dir.join("b.txt")).unwrap(), "inhalt");
        assert!(dir.join("ordner").join("a.txt").exists());
        let b = vec![dir.join("b.txt").to_string_lossy().into_owned()];
        let err = tauri::async_runtime::block_on(restore(b.clone(), None));
        assert!(err.unwrap_err().contains("existiert schon wieder"));

        // Deleted twice: the version deleted by then comes back, not the later one.
        crate::shell::recycle_paths(&b).unwrap();
        let first = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        std::thread::sleep(std::time::Duration::from_millis(2100));
        fs::write(dir.join("b.txt"), "später").unwrap();
        crate::shell::recycle_paths(&b).unwrap();
        tauri::async_runtime::block_on(restore(b.clone(), Some(first))).unwrap();
        assert_eq!(fs::read_to_string(dir.join("b.txt")).unwrap(), "inhalt");
        // Clean up: the later one back too, then everything away.
        fs::remove_file(dir.join("b.txt")).unwrap();
        tauri::async_runtime::block_on(restore(b, None)).unwrap();
        let _ = fs::remove_dir_all(dir);
    }
}
