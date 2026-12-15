//! Search in the contents of the files below a folder – read on the fly (in parallel, like ripgrep),
//! nothing is indexed. Text files in UTF-8, UTF-16 (with BOM) or a single-byte code page; binary files
//! are skipped. Optionally also the text of PDF, Word, Excel, PowerPoint and OpenDocument files.
//! Hits are streamed to the window in batches while the search runs.

use crate::search::{skipped, wildcard};
use serde::Serialize;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant, UNIX_EPOCH},
};
use tauri::{ipc::Channel, AppHandle, Manager};

/// Larger files are left out – logs and dumps of that size are rarely what is searched for.
const MAX_TEXT: u64 = 64 << 20;
const MAX_DOCUMENT: u64 = 100 << 20;
/// Matching lines sent per file; the rest is only counted.
const LINES_PER_FILE: usize = 3;
/// Characters of a matching line shown around the match.
const SNIPPET: usize = 160;
const DOCUMENTS: [&str; 7] = ["pdf", "docx", "xlsx", "pptx", "odt", "ods", "odp"];

/// Folders that are never searched: version control data and installed packages.
fn excluded(name: &str) -> bool {
    skipped(name) || name.eq_ignore_ascii_case(".git") || name.eq_ignore_ascii_case("node_modules")
}

fn extension(name: &str) -> String {
    Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// `*.ts, md .log` → wildcard patterns; a bare `md` or `.md` means the extension.
fn patterns(text: &str) -> Vec<Vec<char>> {
    text.split([',', ';', ' '])
        .map(|p| p.trim().to_lowercase())
        .filter(|p| !p.is_empty())
        .map(|p| {
            let p = if p.contains(['*', '?']) {
                p
            } else if p.starts_with('.') {
                format!("*{p}")
            } else {
                format!("*.{p}")
            };
            p.chars().collect()
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Reading text

/// The text of a file's bytes, `None` for binary data.
fn decode(bytes: &[u8]) -> Option<String> {
    let utf16 = |bytes: &[u8], read: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| read(*c)).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => return Some(utf16(rest, u16::from_le_bytes)),
        [0xFE, 0xFF, rest @ ..] => return Some(utf16(rest, u16::from_be_bytes)),
        _ => {}
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if bytes[..bytes.len().min(8192)].contains(&0) {
        return None;
    }
    Some(match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        // Not UTF-8: most likely Windows-1252 – read as Latin-1, close enough for searching.
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    })
}

/// The text of an XML part of an Office file: tag contents dropped, a line per paragraph.
fn xml_text(xml: &str, paragraph_end: &str) -> String {
    let mut text = String::with_capacity(xml.len() / 4);
    let mut rest = xml;
    while let Some(open) = rest.find('<') {
        text.push_str(&unescape(&rest[..open]));
        let Some(close) = rest[open..].find('>') else { break };
        let tag = &rest[open + 1..open + close];
        if tag == paragraph_end {
            text.push('\n');
        } else if tag.ends_with(":tab/") || tag.starts_with("w:tab ") {
            text.push('\t');
        }
        rest = &rest[open + close + 1..];
    }
    text.push_str(&unescape(rest));
    text
}

fn unescape(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains('&') {
        return text.into();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let Some(semi) = rest.find(';').filter(|&s| s <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..semi];
        let char = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .map(|hex| u32::from_str_radix(hex, 16))
                .or_else(|| entity.strip_prefix('#').map(|dec| dec.parse()))
                .and_then(Result::ok)
                .and_then(char::from_u32),
        };
        match char {
            Some(c) => {
                out.push(c);
                rest = &rest[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out.into()
}

/// The text of an Office or OpenDocument file (a zip of XML parts).
fn office_text(bytes: &[u8], ext: &str) -> Option<String> {
    type Zip<'a> = zip::ZipArchive<std::io::Cursor<&'a [u8]>>;
    fn part(zip: &mut Zip, name: &str) -> Option<String> {
        let mut xml = String::new();
        zip.by_name(name).ok()?.read_to_string(&mut xml).ok()?;
        Some(xml)
    }
    let mut zip: Zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    match ext {
        "docx" => Some(xml_text(&part(&mut zip, "word/document.xml")?, "/w:p")),
        "xlsx" => Some(xml_text(&part(&mut zip, "xl/sharedStrings.xml")?, "/si")),
        "odt" | "ods" | "odp" => Some(xml_text(&part(&mut zip, "content.xml")?, "/text:p")),
        "pptx" => {
            // ppt/slides/slide1.xml, slide2.xml, … in slide order.
            let mut slides: Vec<(u32, String)> = zip
                .file_names()
                .filter_map(|n| {
                    let number = n.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?.parse().ok()?;
                    Some((number, n.to_owned()))
                })
                .collect();
            slides.sort();
            Some(slides.iter().filter_map(|(_, name)| part(&mut zip, name)).map(|xml| xml_text(&xml, "/a:p")).collect())
        }
        _ => None,
    }
}

/// Argument that makes the app print the text of a PDF and exit (see `pdf_text`).
pub const PDF_ARG: &str = "--pdf-text";
/// A PDF that takes longer is not searched.
const PDF_TIMEOUT: Duration = Duration::from_secs(20);

/// For `mrfilesys --pdf-text <file>`: prints the text of the PDF; true if the app was started for that.
pub fn pdf_child() -> bool {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.len() != 3 || args[1] != PDF_ARG {
        return false;
    }
    let text = fs::read(&args[2]).ok().and_then(|bytes| pdf_extract::extract_text_from_mem(&bytes).ok());
    if let Some(text) = text {
        use std::io::Write;
        let _ = std::io::stdout().write_all(text.as_bytes());
    }
    true
}

/// The text of a PDF, read by a second copy of the app: the PDF parser panics on some broken files
/// (which ends the whole process – the app is built with `panic = "abort"`) and takes very long on
/// some others. Such a file is just not searched.
fn pdf_text(path: &Path) -> Option<String> {
    use std::process::{Command, Stdio};
    let mut command = Command::new(std::env::current_exe().ok()?);
    command.arg(PDF_ARG).arg(path).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    // Read while it runs – a full pipe would stop it.
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        stdout.read_to_end(&mut text).map(|_| text).ok()
    });
    let deadline = Instant::now() + PDF_TIMEOUT;
    let finished = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let text = reader.join().ok()??;
    finished.then(|| String::from_utf8(text).ok()).flatten().filter(|t| !t.is_empty())
}

fn file_text(path: &Path, size: u64, ext: &str, documents: bool) -> Option<String> {
    let document = DOCUMENTS.contains(&ext);
    if document && !documents || size > if document { MAX_DOCUMENT } else { MAX_TEXT } {
        return None;
    }
    if ext == "pdf" {
        return pdf_text(path);
    }
    if document {
        return office_text(&fs::read(path).ok()?, ext);
    }
    // The start first: binary files (most of a build folder) are recognized there without reading them.
    let mut file = fs::File::open(path).ok()?;
    let mut bytes = vec![0; 8192];
    let start = read_full(&mut file, &mut bytes)?;
    bytes.truncate(start);
    if !bytes.starts_with(b"\xFF\xFE") && !bytes.starts_with(b"\xFE\xFF") && bytes.contains(&0) {
        return None;
    }
    if start == 8192 {
        file.read_to_end(&mut bytes).ok()?;
    }
    decode(&bytes)
}

/// Reads until `buffer` is full or the file ends; how much was read.
fn read_full(file: &mut fs::File, buffer: &mut [u8]) -> Option<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match file.read(&mut buffer[filled..]).ok()? {
            0 => break,
            n => filled += n,
        }
    }
    Some(filled)
}

// ---------------------------------------------------------------------------
// Matching

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// From 1.
    line: u32,
    /// The line (around the match, if it is long), trimmed.
    text: String,
}

/// The first matching lines of `text` (case-insensitive, `needle` in lower case) and how many lines match.
fn find_lines(text: &str, needle: &str) -> (Vec<Line>, u32) {
    let mut lines = Vec::new();
    let mut count = 0;
    for (number, line) in text.lines().enumerate() {
        let lower = line.to_lowercase();
        let Some(pos) = lower.find(needle) else { continue };
        count += 1;
        if lines.len() < LINES_PER_FILE {
            lines.push(Line { line: number as u32 + 1, text: snippet(line, lower[..pos].chars().count()) });
        }
    }
    (lines, count)
}

/// The line trimmed, and cut to `SNIPPET` characters around the match at char `at` if it is longer.
fn snippet(line: &str, at: usize) -> String {
    let chars: Vec<char> = line.chars().collect();
    let first = chars.iter().position(|c| !c.is_whitespace()).unwrap_or(chars.len());
    let from = first.max(at.saturating_sub(SNIPPET / 3));
    let to = (from + SNIPPET).min(chars.len());
    let mut text: String = chars[from..to].iter().collect::<String>().trim_end().to_owned();
    if from > first {
        text.insert(0, '…');
    }
    if to < chars.len() {
        text.push('…');
    }
    text
}

// ---------------------------------------------------------------------------
// Searching

#[derive(Default)]
pub struct Contents {
    /// Counts up with each search; a running one stops when it is no longer the latest.
    generation: Arc<AtomicU64>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    name: String,
    path: String,
    is_dir: bool,
    size: u64,
    modified: u64,
    matches: Vec<Line>,
    /// Matching lines in the file.
    count: u32,
}

#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all_fields = "camelCase")]
pub enum Event {
    /// New hits, and files searched so far.
    Hits { hits: Vec<Hit>, total: u64, files: u64 },
    Done { total: u64, files: u64, elapsed_ms: u64 },
}

struct Job {
    needle: String,
    patterns: Vec<Vec<char>>,
    documents: bool,
    limit: usize,
    generation: Arc<AtomicU64>,
    mine: u64,
    /// Files searched.
    files: AtomicU64,
    /// Files with a match.
    total: AtomicU64,
    /// Hits not sent yet.
    found: Mutex<Vec<Hit>>,
}

impl Job {
    fn cancelled(&self) -> bool {
        self.generation.load(Ordering::Relaxed) != self.mine
    }

    fn wants(&self, lower_name: &str) -> bool {
        self.patterns.is_empty() || self.patterns.iter().any(|p| wildcard(p, lower_name))
    }

    fn search_file(&self, path: PathBuf, name: String, meta: fs::Metadata) {
        if self.cancelled() {
            return;
        }
        let ext = extension(&name);
        let text = file_text(&path, meta.len(), &ext, self.documents);
        self.files.fetch_add(1, Ordering::Relaxed);
        let Some(text) = text else { return };
        // Most files do not match – one pass over the whole text before going line by line.
        if !text.to_lowercase().contains(&self.needle) {
            return;
        }
        let (matches, count) = find_lines(&text, &self.needle);
        if count == 0 {
            return;
        }
        if self.total.fetch_add(1, Ordering::Relaxed) as usize >= self.limit {
            return;
        }
        let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        self.found.lock().unwrap().push(Hit {
            name,
            path: path.to_string_lossy().into_owned(),
            is_dir: false,
            size: meta.len(),
            modified: modified.map_or(0, |d| d.as_millis() as u64),
            matches,
            count,
        });
    }

    fn walk<'s>(&'s self, scope: &rayon::Scope<'s>, dir: PathBuf) {
        let Ok(entries) = fs::read_dir(&dir) else { return };
        for entry in entries.flatten() {
            if self.cancelled() {
                return;
            }
            // Not following links (junctions could lead in circles).
            let Ok(kind) = entry.file_type() else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            if kind.is_dir() && !kind.is_symlink() {
                if !excluded(&name) {
                    scope.spawn(move |scope| self.walk(scope, entry.path()));
                }
            } else if kind.is_file() && self.wants(&name.to_lowercase()) {
                let Ok(meta) = entry.metadata() else { continue };
                scope.spawn(move |_| self.search_file(entry.path(), name, meta));
            }
        }
    }

    fn take(&self) -> Vec<Hit> {
        std::mem::take(&mut *self.found.lock().unwrap())
    }
}

/// Reading the files can keep its threads busy for a long time – in a pool of its own, so other
/// searches (which use the global one) answer meanwhile.
fn content_pool() -> &'static rayon::ThreadPool {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().thread_name(|i| format!("content-{i}")).build().unwrap())
}

/// Searches the files below `within` for `query` (case-insensitive) and streams the hits to `events`;
/// `patterns` limits the files searched (e.g. `*.ts, md`), `documents` includes PDF and Office files.
/// At most `limit` files are reported, all are counted. A new search stops the one running.
#[tauri::command]
pub async fn search_content(
    app: AppHandle,
    query: String,
    within: String,
    patterns: String,
    documents: bool,
    limit: usize,
    events: Channel<Event>,
) -> Result<(), String> {
    let needle = query.trim().to_lowercase();
    let contents = app.state::<Contents>();
    let generation = contents.generation.clone();
    let mine = generation.fetch_add(1, Ordering::Relaxed) + 1;
    if needle.is_empty() {
        return Ok(());
    }
    let job = Arc::new(Job {
        needle,
        patterns: self::patterns(&patterns),
        documents,
        limit,
        generation,
        mine,
        files: AtomicU64::new(0),
        total: AtomicU64::new(0),
        found: Mutex::default(),
    });
    tauri::async_runtime::spawn_blocking(move || {
        let started = Instant::now();
        let finished = Arc::new(AtomicBool::new(false));
        {
            let (job, finished) = (job.clone(), finished.clone());
            std::thread::spawn(move || {
                content_pool().scope(|scope| job.walk(scope, PathBuf::from(within)));
                finished.store(true, Ordering::Release);
            });
        }
        // Hits go out in batches, a few times a second.
        loop {
            let done = finished.load(Ordering::Acquire);
            if job.cancelled() {
                return;
            }
            let hits = job.take();
            let (total, files) = (job.total.load(Ordering::Relaxed), job.files.load(Ordering::Relaxed));
            if !hits.is_empty() || !done {
                let _ = events.send(Event::Hits { hits, total, files });
            }
            if done {
                let elapsed_ms = started.elapsed().as_millis() as u64;
                let _ = events.send(Event::Done { total, files, elapsed_ms });
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Stops the content search that is running, if any.
#[tauri::command]
pub fn cancel_content_search(app: AppHandle) {
    app.state::<Contents>().generation.fetch_add(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_text_and_skips_binary_data() {
        assert_eq!(decode(b"\xEF\xBB\xBFhallo").as_deref(), Some("hallo"));
        assert_eq!(decode("grüß".as_bytes()).as_deref(), Some("grüß"));
        // Windows-1252
        assert_eq!(decode(b"gr\xFC\xDF").as_deref(), Some("grüß"));
        assert_eq!(decode(b"\xFF\xFEh\0i\0").as_deref(), Some("hi"));
        assert_eq!(decode(b"\xFE\xFF\0h\0i").as_deref(), Some("hi"));
        assert_eq!(decode(b"MZ\x90\0\x03\0"), None);
    }

    #[test]
    fn finds_matching_lines() {
        let (lines, count) = find_lines("eins\n  Zwei Treffer\ndrei\nnoch ein treffer\n", "treffer");
        assert_eq!(count, 2);
        assert_eq!(
            lines,
            [Line { line: 2, text: "Zwei Treffer".into() }, Line { line: 4, text: "noch ein treffer".into() }]
        );
        let (lines, count) = find_lines(&"treffer\n".repeat(10), "treffer");
        assert_eq!((lines.len(), count), (LINES_PER_FILE, 10));
    }

    #[test]
    fn cuts_long_lines_around_the_match() {
        let line = format!("{}Treffer{}", "a".repeat(500), "b".repeat(500));
        let text = snippet(&line, 500);
        assert!(text.starts_with('…') && text.ends_with('…'));
        assert!(text.contains("Treffer"));
        assert_eq!(text.chars().count(), SNIPPET + 2);
    }

    #[test]
    fn sends_events_as_the_window_expects_them() {
        let done = Event::Done { total: 1, files: 2, elapsed_ms: 3 };
        assert_eq!(
            serde_json::to_string(&done).unwrap(),
            r#"{"kind":"Done","total":1,"files":2,"elapsedMs":3}"#
        );
        let hits = Event::Hits { hits: vec![], total: 0, files: 0 };
        assert_eq!(serde_json::to_string(&hits).unwrap(), r#"{"kind":"Hits","hits":[],"total":0,"files":0}"#);
    }

    #[test]
    fn reads_file_patterns() {
        let wants = |p: &str, name: &str| patterns(p).iter().any(|p| wildcard(p, name));
        assert!(wants("*.ts, md", "a.ts"));
        assert!(wants("*.ts, md", "readme.md"));
        assert!(wants(".log", "app.log"));
        assert!(!wants("*.ts; md", "a.tsx"));
        assert!(wants("test*", "test_a.rs"));
    }

    #[test]
    fn reads_the_text_of_office_xml() {
        let xml = r#"<w:body><w:p><w:r><w:t>Hallo &amp; </w:t><w:tab/><w:t xml:space="preserve">Welt</w:t></w:r></w:p><w:p><w:t>&#228;&#x00FC;</w:t></w:p></w:body>"#;
        assert_eq!(xml_text(xml, "/w:p"), "Hallo & \tWelt\näü\n");
    }

    #[test]
    fn reads_office_files() {
        use std::io::Write;
        let mut bytes = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
            zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(b"<w:p><w:t>Rechnung 2026</w:t></w:p>").unwrap();
            zip.finish().unwrap();
        }
        assert_eq!(office_text(&bytes, "docx").as_deref(), Some("Rechnung 2026\n"));
        assert_eq!(office_text(b"kein zip", "docx"), None);
    }

    #[test]
    fn searches_a_folder() {
        let dir = std::env::temp_dir().join(format!("mrfilesys-content-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::create_dir_all(dir.join("node_modules")).unwrap();
        fs::write(dir.join("a.txt"), "nichts\nGesuchtes Wort\n").unwrap();
        fs::write(dir.join("sub").join("b.md"), "gesuchtes wort").unwrap();
        fs::write(dir.join("sub").join("c.bin"), b"gesuchtes wort\0\0").unwrap();
        fs::write(dir.join("node_modules").join("d.txt"), "gesuchtes wort").unwrap();

        let run = |patterns: &str| {
            let job = Job {
                needle: "gesuchtes wort".into(),
                patterns: self::patterns(patterns),
                documents: false,
                limit: 100,
                generation: Arc::default(),
                mine: 0,
                files: AtomicU64::new(0),
                total: AtomicU64::new(0),
                found: Mutex::default(),
            };
            rayon::scope(|scope| job.walk(scope, dir.clone()));
            let mut found: Vec<(String, u32)> =
                job.take().into_iter().map(|h| (h.name, h.matches.first().map_or(0, |l| l.line))).collect();
            found.sort();
            found
        };
        assert_eq!(run(""), [("a.txt".to_owned(), 2), ("b.md".to_owned(), 1)]);
        assert_eq!(run("md"), [("b.md".to_owned(), 1)]);
        let _ = fs::remove_dir_all(dir);
    }
}
