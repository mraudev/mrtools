//! Compares two folders, including their subfolders, by name, size and date.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use rayon::prelude::*;
use serde::Serialize;

/// FAT drives and some copy tools keep times only to 2 seconds.
const TOLERANCE_MS: u64 = 2000;

#[derive(Serialize, Debug, PartialEq, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum State {
    OnlyLeft,
    OnlyRight,
    LeftNewer,
    RightNewer,
    /// Same date, different size – or a file on one side, a folder on the other.
    Different,
}

#[derive(Serialize, Debug, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    is_dir: bool,
    size: u64,
    modified: u64,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Difference {
    /// Relative to both folders, with `\`.
    path: String,
    state: State,
    left: Option<Side>,
    right: Option<Side>,
}

fn read(dir: &Path) -> HashMap<String, (String, Side)> {
    let Ok(entries) = fs::read_dir(dir) else { return HashMap::new() };
    entries
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let name = e.file_name().to_string_lossy().into_owned();
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_millis() as u64);
            let is_dir = meta.is_dir() && !meta.file_type().is_symlink();
            let side = Side { is_dir, size: if is_dir { 0 } else { meta.len() }, modified };
            Some((name.to_lowercase(), (name, side)))
        })
        .collect()
}

fn compare_dir(left: &Path, right: &Path, rel: &str, out: &mut Vec<Difference>) {
    let (a, b) = rayon::join(|| read(left), || read(right));
    let join = |name: &str| if rel.is_empty() { name.to_owned() } else { format!("{rel}\\{name}") };
    let mut subdirs = Vec::new();
    for (key, (name, l)) in &a {
        let Some((_, r)) = b.get(key) else {
            out.push(Difference { path: join(name), state: State::OnlyLeft, left: Some(*l), right: None });
            continue;
        };
        let state = if l.is_dir && r.is_dir {
            subdirs.push(name.clone());
            continue;
        } else if l.is_dir != r.is_dir {
            State::Different
        } else if l.modified > r.modified + TOLERANCE_MS {
            State::LeftNewer
        } else if r.modified > l.modified + TOLERANCE_MS {
            State::RightNewer
        } else if l.size != r.size {
            State::Different
        } else {
            continue;
        };
        out.push(Difference { path: join(name), state, left: Some(*l), right: Some(*r) });
    }
    for (key, (name, r)) in &b {
        if !a.contains_key(key) {
            out.push(Difference { path: join(name), state: State::OnlyRight, left: None, right: Some(*r) });
        }
    }
    let nested: Vec<Vec<Difference>> = subdirs
        .par_iter()
        .map(|name| {
            let mut found = Vec::new();
            compare_dir(&left.join(name), &right.join(name), &join(name), &mut found);
            found
        })
        .collect();
    out.extend(nested.into_iter().flatten());
}

fn compare(left: &Path, right: &Path) -> Result<Vec<Difference>, String> {
    for dir in [left, right] {
        if !dir.is_dir() {
            return Err(format!("„{}“ ist kein Ordner", dir.display()));
        }
    }
    let mut out = Vec::new();
    compare_dir(left, right, "", &mut out);
    out.sort_by_key(|d| d.path.to_lowercase());
    Ok(out)
}

#[tauri::command]
pub async fn compare_folders(left: String, right: String) -> Result<Vec<Difference>, String> {
    tauri::async_runtime::spawn_blocking(move || compare(Path::new(&left), Path::new(&right)))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn touch(path: &Path, content: &str, age_secs: u64) {
        fs::write(path, content).unwrap();
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(age_secs)).unwrap();
    }

    #[test]
    fn finds_what_differs() {
        let dir = std::env::temp_dir().join(format!("mrfilesys-compare-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (l, r) = (dir.join("l"), dir.join("r"));
        for side in [&l, &r] {
            fs::create_dir_all(side.join("sub")).unwrap();
            touch(&side.join("gleich.txt"), "x", 1000);
        }
        touch(&l.join("neu-links.txt"), "a", 10);
        touch(&r.join("neu-links.txt"), "a", 1000);
        touch(&l.join("sub").join("neu-rechts.txt"), "a", 1000);
        touch(&r.join("sub").join("neu-rechts.txt"), "ab", 10);
        touch(&l.join("Groesse.txt"), "a", 1000);
        touch(&r.join("groesse.TXT"), "ab", 1000);
        fs::create_dir_all(l.join("nur-links").join("tief")).unwrap();
        touch(&r.join("sub").join("nur-rechts.txt"), "a", 10);

        let found: Vec<(String, State)> = compare(&l, &r).unwrap().into_iter().map(|d| (d.path, d.state)).collect();
        assert_eq!(
            found,
            [
                ("Groesse.txt".to_owned(), State::Different),
                ("neu-links.txt".to_owned(), State::LeftNewer),
                ("nur-links".to_owned(), State::OnlyLeft),
                ("sub\\neu-rechts.txt".to_owned(), State::RightNewer),
                ("sub\\nur-rechts.txt".to_owned(), State::OnlyRight),
            ]
        );
        assert!(compare(&l, &dir.join("fehlt")).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
