//! Finds files with the same content below a folder: same size first, then the first 64 KB, then the
//! whole file – most files are told apart without reading them completely.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

use md5::Md5;
use rayon::prelude::*;
use serde::Serialize;
use sha2::Digest;
use tauri::ipc::Channel;

const HEAD: usize = 64 * 1024;

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    size: u64,
    paths: Vec<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// Files found so far / to compare (0 while still looking).
    files: usize,
    checked: usize,
    total: usize,
}

/// Counts up with each search; a running one stops when it changes.
static RUN: AtomicU64 = AtomicU64::new(0);

fn walk(dir: &Path, min_size: u64, run: u64, files: &Mutex<Vec<(u64, PathBuf)>>, count: &AtomicUsize) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut subdirs = Vec::new();
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            subdirs.push(entry.path());
        } else if meta.len() >= min_size.max(1) {
            found.push((meta.len(), entry.path()));
        }
    }
    count.fetch_add(found.len(), Ordering::Relaxed);
    files.lock().unwrap().extend(found);
    if RUN.load(Ordering::Relaxed) == run {
        subdirs.par_iter().for_each(|d| walk(d, min_size, run, files, count));
    }
}

/// MD5 of the first `limit` bytes (all with `None`).
fn hash(path: &Path, limit: Option<usize>, run: u64) -> Option<[u8; 16]> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Md5::new();
    let mut buf = vec![0u8; HEAD];
    let mut left = limit.unwrap_or(usize::MAX);
    while left > 0 {
        if RUN.load(Ordering::Relaxed) != run {
            return None;
        }
        let n = file.read(&mut buf[..left.min(HEAD)]).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        left -= n;
    }
    Some(hasher.finalize().into())
}

/// Splits each group by `key`; groups of one are dropped.
fn split_by<K: std::hash::Hash + Eq + Send>(
    groups: Vec<(u64, Vec<PathBuf>)>,
    key: impl Fn(u64, &Path) -> Option<K> + Sync,
    done: impl Fn(usize) + Sync,
) -> Vec<(u64, Vec<PathBuf>)> {
    groups
        .into_par_iter()
        .flat_map_iter(|(size, paths)| {
            let mut by_key: HashMap<K, Vec<PathBuf>> = HashMap::new();
            for path in paths {
                if let Some(k) = key(size, &path) {
                    by_key.entry(k).or_default().push(path);
                }
                done(1);
            }
            by_key.into_values().filter(|p| p.len() > 1).map(move |p| (size, p))
        })
        .collect()
}

fn find(dir: &Path, min_size: u64, run: u64, progress: impl Fn(Progress) + Sync) -> Vec<Group> {
    let files = Mutex::new(Vec::new());
    let count = AtomicUsize::new(0);
    walk(dir, min_size, run, &files, &count);
    let files = files.into_inner().unwrap();
    let found = files.len();

    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (size, path) in files {
        by_size.entry(size).or_default().push(path);
    }
    let groups: Vec<(u64, Vec<PathBuf>)> = by_size.into_iter().filter(|(_, p)| p.len() > 1).collect();
    let small: usize = groups.iter().filter(|(s, _)| *s as usize <= HEAD).map(|(_, p)| p.len()).sum();
    let large: usize = groups.iter().filter(|(s, _)| *s as usize > HEAD).map(|(_, p)| p.len()).sum();
    // Files up to 64 KB are hashed once, larger ones possibly twice.
    let total = small + 2 * large;
    let checked = AtomicUsize::new(0);
    let report = |n: usize| {
        let now = checked.fetch_add(n, Ordering::Relaxed) + n;
        if now.is_multiple_of(200) {
            progress(Progress { files: found, checked: now, total });
        }
    };
    progress(Progress { files: found, checked: 0, total });

    let heads = split_by(groups, |_, p| hash(p, Some(HEAD), run), report);
    // Not counted for the files whose head was all there was.
    let (whole, partial): (Vec<_>, Vec<_>) = heads.into_iter().partition(|(size, _)| *size as usize <= HEAD);
    let skipped = large - partial.iter().map(|(_, p)| p.len()).sum::<usize>();
    report(skipped);
    let full = split_by(partial, |_, p| hash(p, None, run), report);

    let mut groups: Vec<Group> = whole
        .into_iter()
        .chain(full)
        .map(|(size, mut paths)| {
            paths.sort();
            Group { size, paths: paths.into_iter().map(|p| p.to_string_lossy().into_owned()).collect() }
        })
        .collect();
    // Most space to gain first.
    groups.sort_by(|a, b| {
        let waste = |g: &Group| g.size * (g.paths.len() as u64 - 1);
        waste(b).cmp(&waste(a)).then_with(|| a.paths.cmp(&b.paths))
    });
    groups
}

#[tauri::command]
pub async fn find_duplicates(dir: String, min_size: u64, events: Channel<Progress>) -> Result<Vec<Group>, String> {
    let run = RUN.fetch_add(1, Ordering::Relaxed) + 1;
    tauri::async_runtime::spawn_blocking(move || {
        let groups = find(Path::new(&dir), min_size, run, |p| {
            let _ = events.send(p);
        });
        if RUN.load(Ordering::Relaxed) != run {
            return Err("Abgebrochen".to_owned());
        }
        Ok(groups)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn cancel_duplicates() {
    RUN.fetch_add(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_files_with_the_same_content() {
        let dir = std::env::temp_dir().join(format!("mrfilesys-dupes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("a").join("b")).unwrap();
        let big: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let mut other = big.clone();
        // Same size and same first 64 KB, different at the end.
        *other.last_mut().unwrap() ^= 1;
        fs::write(dir.join("big1.bin"), &big).unwrap();
        fs::write(dir.join("a").join("big2.bin"), &big).unwrap();
        fs::write(dir.join("a").join("b").join("other.bin"), &other).unwrap();
        fs::write(dir.join("x.txt"), "hallo").unwrap();
        fs::write(dir.join("a").join("y.txt"), "hallo").unwrap();
        fs::write(dir.join("z.txt"), "hallx").unwrap();
        fs::write(dir.join("leer1"), "").unwrap();
        fs::write(dir.join("leer2"), "").unwrap();

        let run = RUN.load(Ordering::Relaxed);
        let last = Mutex::new(None);
        let groups = find(&dir, 0, run, |p| *last.lock().unwrap() = Some((p.checked, p.total)));
        let names: Vec<Vec<String>> = groups
            .iter()
            .map(|g| g.paths.iter().map(|p| Path::new(p).file_name().unwrap().to_string_lossy().into_owned()).collect())
            .collect();
        assert_eq!(names, [vec!["big2.bin", "big1.bin"], vec!["y.txt", "x.txt"]]);
        assert_eq!(groups[0].size, 200_000);
        // Small files are not looked at with a minimum size.
        assert_eq!(find(&dir, 1000, run, |_| {}).len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
