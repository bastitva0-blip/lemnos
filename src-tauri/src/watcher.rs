//! Initial scan of transcript files, then live tailing as they grow.

use crate::model::{Session, SessionDetail, Snapshot};
use crate::parser::{AgentSource, SessionCtx};
use crate::paths::session_key;
use crate::store::Store;
use chrono::{Datelike, Duration, Local, TimeZone, Utc};
use notify_debouncer_full::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

/// Sessions with activity in this window are listed.
pub const LIST_WINDOW: Duration = Duration::days(7);

/// Longest line kept in memory. Longer ones (a runaway or corrupt write) are skipped whole.
const MAX_LINE: usize = if cfg!(test) { 1024 } else { 64 << 20 };

#[derive(Default)]
struct FileState {
    offset: u64,
    partial: Vec<u8>,
    /// Inside a line longer than `MAX_LINE`, dropping bytes until its newline.
    discarding: bool,
    ctx: SessionCtx,
}

/// Remembers how far each file has been read, so only appended bytes are parsed.
#[derive(Default)]
pub struct Tailer {
    files: HashMap<PathBuf, FileState>,
}

impl Tailer {
    /// Calls `on_line` for every complete line appended since the last call.
    /// A trailing line without a newline is kept until the rest arrives.
    /// A file that shrank was truncated or replaced, so it is read again from the start.
    pub fn read_new(
        &mut self,
        path: &Path,
        mut on_line: impl FnMut(&mut SessionCtx, &str),
    ) -> io::Result<()> {
        let len = fs::metadata(path)?.len();
        let st = self.files.entry(path.to_path_buf()).or_default();
        if len < st.offset {
            st.offset = 0;
            st.partial.clear();
            st.discarding = false;
        }
        if len == st.offset {
            return Ok(());
        }
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(st.offset))?;
        let mut reader = BufReader::with_capacity(1 << 16, file.take(len - st.offset));
        let mut buf = std::mem::take(&mut st.partial);
        loop {
            let chunk = reader.fill_buf()?;
            if chunk.is_empty() {
                break;
            }
            let newline = chunk.iter().position(|b| *b == b'\n');
            let used = newline.map_or(chunk.len(), |i| i + 1);
            if !st.discarding {
                buf.extend_from_slice(&chunk[..used]);
            }
            reader.consume(used);
            if newline.is_some() {
                if !std::mem::take(&mut st.discarding) {
                    on_line(&mut st.ctx, &String::from_utf8_lossy(&buf));
                }
                buf.clear();
            } else if buf.len() > MAX_LINE {
                buf.clear();
                st.discarding = true;
                st.ctx.skipped += 1;
            }
        }
        st.offset = len;
        st.partial = buf;
        Ok(())
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    pub fn skipped_lines(&self) -> u64 {
        self.files.values().map(|f| f.ctx.skipped).sum()
    }
}

struct Inner {
    store: Store,
    tailer: Tailer,
    /// Folders the last scan could not read.
    unreadable: Vec<String>,
    /// Each session's own transcript file (not its subagents'), for the history index.
    transcripts: HashMap<String, PathBuf>,
}

/// Owns the store, the tailer and the file watcher for one agent source.
pub struct Engine {
    source: Box<dyn AgentSource>,
    roots: Vec<PathBuf>,
    inner: Mutex<Inner>,
    watcher: Mutex<Option<Debouncer<RecommendedWatcher, RecommendedCache>>>,
    /// Set when state changed since the UI last got a snapshot.
    pub dirty: AtomicBool,
}

impl Engine {
    pub fn new(source: Box<dyn AgentSource>, mut store: Store) -> Arc<Self> {
        let roots = source.discover_roots();
        store.set_agent(source.id(), source.capabilities());
        Arc::new(Self {
            source,
            roots,
            inner: Mutex::new(Inner {
                store,
                tailer: Tailer::default(),
                unreadable: Vec::new(),
                transcripts: HashMap::new(),
            }),
            watcher: Mutex::new(None),
            dirty: AtomicBool::new(true),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // A panic while holding the lock leaves usable data; keep serving it.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Forgets everything and reads every recent transcript from the start.
    /// Covers the list window and the whole current month, so month totals are complete.
    pub fn scan(&self) {
        let now = Local::now();
        let month_start = Local
            .with_ymd_and_hms(now.year(), now.month(), 1, 0, 0, 0)
            .earliest()
            .unwrap_or(now);
        let since: SystemTime = (now - LIST_WINDOW).min(month_start).into();

        let mut files = Vec::new();
        let mut unreadable = Vec::new();
        for root in &self.roots {
            collect_jsonl(root, &mut files, &mut unreadable);
        }
        // Oldest first, so a session that was resumed elsewhere keeps the cost of its history.
        files.sort_by_cached_key(|(_, p)| fs::metadata(p).and_then(|m| m.modified()).ok());
        let mut inner = self.lock();
        inner.store.clear();
        inner.tailer = Tailer::default();
        inner.unreadable = unreadable;
        let Inner {
            store,
            tailer,
            transcripts,
            ..
        } = &mut *inner;
        for (root, path) in files {
            let recent = fs::metadata(&path)
                .and_then(|m| m.modified())
                .is_ok_and(|t| t >= since);
            if recent && let Some(key) = ingest(self.source.as_ref(), store, tailer, &root, &path) {
                note_transcript(transcripts, key, &path);
            }
        }
        self.dirty.store(true, Ordering::Release);
    }

    /// Reads whatever was appended to these files and marks their sessions active now.
    pub fn on_paths(&self, paths: &[PathBuf]) {
        let now = Utc::now();
        let mut inner = self.lock();
        let Inner {
            store,
            tailer,
            transcripts,
            ..
        } = &mut *inner;
        let mut changed = false;
        for path in paths {
            if let Some(root) = self.roots.iter().find(|r| path.starts_with(r))
                && let Some(key) = ingest(self.source.as_ref(), store, tailer, root, path)
            {
                store.touch(&key, now);
                note_transcript(transcripts, key, path);
                changed = true;
            }
        }
        if changed {
            self.dirty.store(true, Ordering::Release);
        }
    }

    /// Starts watching every root that exists. Missing roots are skipped.
    pub fn watch(self: &Arc<Self>) {
        let engine = Arc::clone(self);
        let handler = move |res: DebounceEventResult| {
            if let Ok(events) = res {
                let paths: Vec<PathBuf> = events
                    .iter()
                    .flat_map(|e| e.event.paths.iter().cloned())
                    .collect();
                engine.on_paths(&paths);
            }
        };
        let Ok(mut debouncer) = new_debouncer(std::time::Duration::from_millis(250), None, handler)
        else {
            return;
        };
        for root in self.roots.iter().filter(|r| r.is_dir()) {
            let _ = debouncer.watch(root, RecursiveMode::Recursive);
        }
        *self.watcher.lock().unwrap_or_else(|e| e.into_inner()) = Some(debouncer);
    }

    pub fn snapshot(&self) -> Snapshot {
        let inner = self.lock();
        let mut snap = inner.store.snapshot(Local::now(), LIST_WINDOW);
        snap.debug.roots = self.roots.iter().map(|r| r.display().to_string()).collect();
        snap.debug.files = inner.tailer.file_count();
        snap.debug.skipped_lines = inner.tailer.skipped_lines();
        snap.debug.missing_roots = self
            .roots
            .iter()
            .filter(|r| !r.exists())
            .map(|r| r.display().to_string())
            .collect();
        snap.debug.unreadable = inner.unreadable.clone();
        snap
    }

    pub fn detail(&self, id: &str) -> Option<SessionDetail> {
        self.lock().store.detail(id, Utc::now())
    }

    /// Every session read so far, however old, with its transcript file when known.
    pub fn all_sessions(&self) -> Vec<(Session, Option<PathBuf>)> {
        let inner = self.lock();
        inner
            .store
            .all_sessions(Utc::now())
            .into_iter()
            .map(|s| {
                let path = inner.transcripts.get(&s.id).cloned();
                (s, path)
            })
            .collect()
    }

    /// Reads an older transcript that the scan skipped, so its detail can be shown.
    /// Returns false when the file is gone or outside the agent's log folders.
    pub fn load_transcript(&self, path: &Path) -> bool {
        let Some(root) = self.roots.iter().find(|r| path.starts_with(r)) else {
            return false;
        };
        if !path.is_file() {
            return false;
        }
        let mut inner = self.lock();
        let Inner {
            store,
            tailer,
            transcripts,
            ..
        } = &mut *inner;
        match ingest(self.source.as_ref(), store, tailer, root, path) {
            Some(key) => {
                note_transcript(transcripts, key, path);
                true
            }
            None => false,
        }
    }
}

/// Parses new lines of one transcript into the store. Returns the session key if the
/// file belongs to a session.
fn ingest(
    source: &dyn AgentSource,
    store: &mut Store,
    tailer: &mut Tailer,
    root: &Path,
    path: &Path,
) -> Option<String> {
    let key = session_key(root, path)?;
    // Unreadable or vanished files are skipped; the next event or rescan retries them.
    let _ = tailer.read_new(path, |ctx, line| {
        let events = source.parse_line(ctx, line);
        store.apply(&key, events);
    });
    Some(key)
}

/// Remembers the file named after the session itself; subagent files share the session key.
fn note_transcript(map: &mut HashMap<String, PathBuf>, key: String, path: &Path) {
    let own = path
        .file_stem()
        .is_some_and(|s| key.ends_with(&*s.to_string_lossy()));
    if own {
        map.insert(key, path.to_path_buf());
    }
}

fn collect_jsonl(root: &Path, out: &mut Vec<(PathBuf, PathBuf)>, unreadable: &mut Vec<String>) {
    if !root.exists() {
        return;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue, // removed mid-scan
            Err(_) => {
                unreadable.push(dir.display().to_string());
                continue;
            }
        };
        for entry in entries.flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push(path),
                Ok(t) if t.is_file() && path.extension().is_some_and(|e| e == "jsonl") => {
                    out.push((root.to_path_buf(), path))
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lemnos-test-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir.join("t.jsonl")
    }

    fn read(t: &mut Tailer, p: &Path) -> Vec<String> {
        let mut lines = Vec::new();
        t.read_new(p, |_, l| lines.push(l.trim_end().to_owned()))
            .unwrap();
        lines
    }

    #[test]
    fn tails_appends_buffers_partial_lines_and_handles_truncation() {
        let p = temp_file("tail");
        fs::write(&p, "a\nb\npart").unwrap();
        let mut t = Tailer::default();
        assert_eq!(read(&mut t, &p), ["a", "b"]);
        assert!(read(&mut t, &p).is_empty());

        let mut f = fs::OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(b"ial\r\nc\n").unwrap();
        drop(f);
        assert_eq!(read(&mut t, &p), ["partial", "c"]);

        fs::write(&p, "x\n").unwrap(); // shorter than what was read: truncated
        assert_eq!(read(&mut t, &p), ["x"]);
        fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_line_longer_than_the_cap_is_skipped_without_holding_it() {
        let p = temp_file("long");
        let long = "y".repeat(MAX_LINE * 3);
        fs::write(&p, format!("a\n{long}")).unwrap();
        let mut t = Tailer::default();
        assert_eq!(read(&mut t, &p), ["a"]);
        let mut f = fs::OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(format!("{long}\nb\n").as_bytes()).unwrap();
        drop(f);
        assert_eq!(
            read(&mut t, &p),
            ["b"],
            "the long line is dropped, the next one kept"
        );
        assert_eq!(t.skipped_lines(), 1);
        assert!(
            t.files
                .values()
                .all(|f| f.partial.capacity() <= MAX_LINE * 2 + (1 << 16))
        );
        fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }
}
