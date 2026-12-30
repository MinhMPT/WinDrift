//! Watching download folders for browser downloads, with best-effort Chromium/Firefox DB metadata.
use crate::Post;
use smooth_core::downloads::{is_partial_name, is_tmp_name, BrowserHint, DownloadItem, FileSnap, Tracker};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_ATTRIBUTE_NORMAL, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
    FILE_NOTIFY_CHANGE_SIZE, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Threading::{CreateEventW, ResetEvent, SetEvent, WaitForMultipleObjects, INFINITE};
use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

/// Commands sent from the UI thread to the download watcher.
#[derive(Clone, Debug)]
pub enum Cmd {
    Configure { enabled: bool, custom_dir: String },
    Dismiss(String),
    ClearCompleted,
}

const MAX_DB_BYTES: u64 = 64 * 1024 * 1024;
const MAX_WAL_BYTES: u64 = 16 * 1024 * 1024;
const RECENT_SECS: i64 = 120;
const DB_POLL_MS: u64 = 3000;
const ACTIVE_WAIT_MS: u32 = 500;

type DbStamp = ((u64, i64), Option<(u64, i64)>);

/// The user's Windows Downloads folder, falling back to `%USERPROFILE%\Downloads`.
pub fn default_dir() -> Option<PathBuf> {
    unsafe {
        if let Ok(pw) = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) {
            let s = pw.to_string().ok();
            CoTaskMemFree(Some(pw.0 as _));
            if let Some(s) = s.filter(|s| !s.is_empty()) {
                return Some(PathBuf::from(s));
            }
        }
    }
    std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Downloads")).filter(|p| p.exists())
}

fn dirs_for(custom_dir: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |p: PathBuf| {
        if p.is_dir() {
            let key = p.to_string_lossy().to_ascii_lowercase();
            if seen.insert(key) {
                out.push(p);
            }
        }
    };
    if let Some(d) = default_dir() {
        push(d);
    }
    let custom = custom_dir.trim().trim_matches('"');
    if !custom.is_empty() {
        push(PathBuf::from(custom));
    }
    out
}

fn file_unix_secs(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).ok().map_or(0, |d| d.as_secs() as i64)
}

fn snapshot_dirs(dirs: &[PathBuf], now_secs: i64) -> Vec<FileSnap> {
    let mut snaps = Vec::new();
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            let modified = meta.modified().map(file_unix_secs).unwrap_or(0);
            if now_secs.saturating_sub(modified) <= RECENT_SECS {
                snaps.push(FileSnap { path: entry.path().to_string_lossy().into_owned(), name, bytes: meta.len(), modified });
            }
        }
    }
    snaps
}

/// Read-only copy of a potentially locked browser SQLite file using shared file flags.
fn copy_shared(src: &Path, dst: &Path, max_bytes: u64) -> bool {
    let Ok(meta) = std::fs::metadata(src) else { return false };
    if !meta.is_file() || meta.len() == 0 || meta.len() > max_bytes {
        return false;
    }
    let h = unsafe {
        CreateFileW(
            &HSTRING::from(src.as_os_str()),
            0x8000_0000, // GENERIC_READ
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    };
    let Ok(handle) = h else { return false };
    let mut buf = Vec::with_capacity(meta.len() as usize);
    let ok = {
        use std::io::Read;
        use std::os::windows::io::FromRawHandle;
        let mut f = unsafe { std::fs::File::from_raw_handle(handle.0) };
        f.read_to_end(&mut buf).is_ok()
    };
    ok && std::fs::write(dst, &buf).is_ok()
}

fn cleanup_probe(base: &Path) {
    let _ = std::fs::remove_file(base);
    let wal = PathBuf::from(format!("{}-wal", base.to_string_lossy()));
    let shm = PathBuf::from(format!("{}-shm", base.to_string_lossy()));
    let _ = std::fs::remove_file(wal);
    let _ = std::fs::remove_file(shm);
}

fn recent_db(p: &Path, max_bytes: u64, now_secs: i64) -> bool {
    let Ok(meta) = std::fs::metadata(p) else { return false };
    meta.is_file() && meta.len() > 0 && meta.len() <= max_bytes && now_secs.saturating_sub(meta.modified().map(file_unix_secs).unwrap_or(0)) <= 600
}

fn chromium_history_files(now_secs: i64) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        for rel in [
            r"Google\Chrome\User Data",
            r"Microsoft\Edge\User Data",
            r"BraveSoftware\Brave-Browser\User Data",
            r"CocCoc\Browser\User Data",
            r"Vivaldi\User Data",
            r"Chromium\User Data",
            r"Arc\User Data",
        ] {
            roots.push(local.join(rel));
        }
    }
    if let Some(roaming) = std::env::var_os("APPDATA").map(PathBuf::from) {
        for rel in [r"Opera Software\Opera Stable", r"Opera Software\Opera GX Stable"] {
            let p = roaming.join(rel).join("History");
            if recent_db(&p, MAX_DB_BYTES, now_secs) {
                roots.push(roaming.join(rel));
            }
        }
    }
    let mut out = Vec::new();
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        let direct = root.join("History");
        if recent_db(&direct, MAX_DB_BYTES, now_secs) {
            out.push(direct);
        }
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == "Default" || name.starts_with("Profile ") {
                let hist = entry.path().join("History");
                if recent_db(&hist, MAX_DB_BYTES, now_secs) {
                    out.push(hist);
                }
            }
        }
    }
    out
}

fn firefox_places_files(now_secs: i64) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Some(roaming) = std::env::var_os("APPDATA").map(PathBuf::from) else { return out };
    for rel in [r"Mozilla\Firefox\Profiles", r"zen\Profiles"] {
        let dir = roaming.join(rel);
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        for entry in rd.flatten() {
            let places = entry.path().join("places.sqlite");
            if recent_db(&places, MAX_DB_BYTES, now_secs) {
                out.push(places);
            }
        }
    }
    out
}

fn db_stamp(path: &Path) -> Option<DbStamp> {
    let of = |p: &Path| {
        let m = std::fs::metadata(p).ok()?;
        m.is_file().then(|| (m.len(), m.modified().map(file_unix_secs).unwrap_or(0)))
    };
    let wal = PathBuf::from(format!("{}-wal", path.to_string_lossy()));
    Some((of(path)?, of(&wal)))
}

fn query_chromium(path: &Path) -> Option<Vec<BrowserHint>> {
    let db = crate::sqlite::Db::open(path)?;
    let sql = c"SELECT current_path, target_path, received_bytes, total_bytes, state FROM downloads WHERE state IN (0, 1) ORDER BY start_time DESC LIMIT 20";
    let rows = db.rows(sql, 0)?;
    let mut hints = Vec::new();
    for r in rows {
        if r.len() < 5 {
            continue;
        }
        let received = r[2].parse::<u64>().unwrap_or(0);
        let total = r[3].parse::<i64>().ok().filter(|&v| v > 0).map(|v| v as u64);
        let completed = r[4] == "1";
        hints.push(BrowserHint { current_path: r[0].clone(), target_path: r[1].clone(), received, total, completed });
    }
    Some(hints)
}

fn probe_chromium(hist: &Path, probe: &Path) -> Vec<BrowserHint> {
    // Prefer direct read-only SQLite access to avoid copying multi-MB History DBs to disk.
    if let Some(hints) = query_chromium(hist) {
        return hints;
    }
    cleanup_probe(probe);
    if !copy_shared(hist, probe, MAX_DB_BYTES) {
        return vec![];
    }
    let wal_src = PathBuf::from(format!("{}-wal", hist.to_string_lossy()));
    if wal_src.is_file() {
        let wal_dst = PathBuf::from(format!("{}-wal", probe.to_string_lossy()));
        let _ = copy_shared(&wal_src, &wal_dst, MAX_WAL_BYTES);
    }
    let hints = query_chromium(probe).unwrap_or_default();
    cleanup_probe(probe);
    hints
}

fn query_firefox(path: &Path) -> Option<Vec<BrowserHint>> {
    let db = crate::sqlite::Db::open(path)?;
    let sql = c"SELECT a.content, (SELECT b.content FROM moz_annos b JOIN moz_anno_attributes bt ON bt.id = b.anno_attribute_id WHERE b.place_id = a.place_id AND bt.name = 'downloads/destinationFileURI' LIMIT 1) FROM moz_annos a JOIN moz_anno_attributes t ON t.id = a.anno_attribute_id WHERE t.name = 'downloads/metaData' ORDER BY a.lastModified DESC LIMIT 10";
    let rows = db.rows(sql, 0)?;
    let mut hints = Vec::new();
    for r in rows {
        if r.len() < 2 {
            continue;
        }
        let target = r[1].strip_prefix("file:///").map(|s| decode_file_uri(s).replace('/', "\\")).unwrap_or_default();
        if target.is_empty() {
            continue;
        }
        let total = parse_json_u64(&r[0], "fileSize").filter(|&v| v > 0);
        let completed = r[0].contains("\"state\":1");
        let current_path = if completed { target.clone() } else { format!("{target}.part") };
        hints.push(BrowserHint { current_path, target_path: target, received: 0, total, completed });
    }
    Some(hints)
}

fn probe_firefox(places: &Path, probe: &Path) -> Vec<BrowserHint> {
    if let Some(hints) = query_firefox(places) {
        return hints;
    }
    cleanup_probe(probe);
    if !copy_shared(places, probe, MAX_DB_BYTES) {
        return vec![];
    }
    let wal_src = PathBuf::from(format!("{}-wal", places.to_string_lossy()));
    if wal_src.is_file() {
        let wal_dst = PathBuf::from(format!("{}-wal", probe.to_string_lossy()));
        let _ = copy_shared(&wal_src, &wal_dst, MAX_WAL_BYTES);
    }
    let hints = query_firefox(probe).unwrap_or_default();
    cleanup_probe(probe);
    hints
}

fn parse_json_u64(json: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{key}\":");
    let pos = json.find(&needle)?;
    let rest = json[pos + needle.len()..].trim_start();
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn decode_file_uri(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn browser_hints(snaps: &[FileSnap], now_secs: i64, db_cache: &mut HashMap<PathBuf, (DbStamp, Vec<BrowserHint>)>) -> Vec<BrowserHint> {
    let has_partial = snaps.iter().any(|s| is_partial_name(&s.name) || is_tmp_name(&s.name));
    if !has_partial {
        return vec![];
    }
    let probe = crate::util::data_dir().join("dl_probe.db");
    let _ = std::fs::create_dir_all(crate::util::data_dir());
    let mut live_dbs: HashSet<PathBuf> = HashSet::new();
    let mut hints = Vec::new();
    for hist in chromium_history_files(now_secs) {
        let Some(stamp) = db_stamp(&hist) else { continue };
        let entry = match db_cache.get(&hist) {
            Some((prev, cached)) if *prev == stamp => cached.clone(),
            _ => {
                let fresh = probe_chromium(&hist, &probe);
                db_cache.insert(hist.clone(), (stamp, fresh.clone()));
                fresh
            }
        };
        live_dbs.insert(hist);
        hints.extend(entry);
    }
    let has_part = snaps.iter().any(|s| s.name.to_ascii_lowercase().ends_with(".part"));
    if has_part {
        for places in firefox_places_files(now_secs) {
            let Some(stamp) = db_stamp(&places) else { continue };
            let entry = match db_cache.get(&places) {
                Some((prev, cached)) if *prev == stamp => cached.clone(),
                _ => {
                    let fresh = probe_firefox(&places, &probe);
                    db_cache.insert(places.clone(), (stamp, fresh.clone()));
                    fresh
                }
            };
            live_dbs.insert(places);
            hints.extend(entry);
        }
    }
    db_cache.retain(|k, _| live_dbs.contains(k));
    hints
}

struct WatchHandle(HANDLE);
impl Drop for WatchHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = FindCloseChangeNotification(self.0);
        }
    }
}

fn open_watches(dirs: &[PathBuf]) -> Vec<WatchHandle> {
    let flags = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
    dirs.iter().filter_map(|d| unsafe { FindFirstChangeNotificationW(&HSTRING::from(d.as_os_str()), false, flags).ok().map(WatchHandle) }).collect()
}

struct WakeEvent(HANDLE);
unsafe impl Send for WakeEvent {}
unsafe impl Sync for WakeEvent {}
impl Drop for WakeEvent {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Start the background download watcher. Blocks with `INFINITE` timeout when idle (0% CPU).
pub fn start(post: Post<Vec<DownloadItem>>, mut enabled: bool, mut custom_dir: String) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    let wake = unsafe { CreateEventW(None, true, false, None).ok().map(WakeEvent) };
    let wake_raw = wake.as_ref().map(|w| w.0 .0 as isize).unwrap_or(0);

    let (cmd_tx, cmd_rx) = channel::<Cmd>();
    let relay_wake = wake_raw;
    crate::util::thread("dl-relay", move || {
        while let Ok(cmd) = cmd_rx.recv() {
            if tx.send(cmd).is_err() {
                break;
            }
            if relay_wake != 0 {
                unsafe {
                    let _ = SetEvent(HANDLE(relay_wake as _));
                }
            }
        }
    });

    crate::util::thread("downloads", move || {
        let mut tracker = Tracker::default();
        let mut last_items: Vec<DownloadItem> = Vec::new();
        let mut last_db_probe: Option<Instant> = None;
        let mut cached_hints: Vec<BrowserHint> = Vec::new();
        let mut db_cache: HashMap<PathBuf, (DbStamp, Vec<BrowserHint>)> = HashMap::new();
        cleanup_probe(&crate::util::data_dir().join("dl_probe.db"));
        let mut dirs = if enabled { dirs_for(&custom_dir) } else { vec![] };
        let mut watches = open_watches(&dirs);
        let origin = Instant::now();

        let emit = |items: Vec<DownloadItem>, last: &mut Vec<DownloadItem>| {
            if *last != items {
                *last = items.clone();
                post(items);
            }
        };

        // Initial check in case a download is already running at startup.
        if enabled && !dirs.is_empty() {
            let now_secs = crate::util::now();
            let now_ms = origin.elapsed().as_millis() as u64;
            let snaps = snapshot_dirs(&dirs, now_secs);
            if tracker.needs_hints_for(&snaps, now_secs) {
                cached_hints = browser_hints(&snaps, now_secs, &mut db_cache);
                last_db_probe = Some(Instant::now());
            }
            let items = tracker.reconcile(&snaps, &cached_hints, now_ms, now_secs);
            emit(items, &mut last_items);
        }

        loop {
            let timeout = if enabled && tracker.has_active() { ACTIVE_WAIT_MS } else { INFINITE };
            let mut handles: Vec<HANDLE> = Vec::with_capacity(1 + watches.len());
            if let Some(w) = &wake {
                handles.push(w.0);
            }
            for wh in &watches {
                handles.push(wh.0);
            }
            if handles.is_empty() {
                match rx.recv() {
                    Ok(cmd) => {
                        match cmd {
                            Cmd::Configure { enabled: e, custom_dir: c } => {
                                enabled = e;
                                custom_dir = c;
                                dirs = if enabled { dirs_for(&custom_dir) } else { vec![] };
                                watches = open_watches(&dirs);
                                if !enabled {
                                    tracker = Tracker::default();
                                    cached_hints.clear();
                                    emit(vec![], &mut last_items);
                                }
                            }
                            Cmd::Dismiss(id) => emit(tracker.dismiss(&id), &mut last_items),
                            Cmd::ClearCompleted => emit(tracker.clear_completed(), &mut last_items),
                        }
                        continue;
                    }
                    Err(_) => break,
                }
            }

            let wait = unsafe { WaitForMultipleObjects(&handles, false, timeout) };
            let wake_slot = usize::from(wake.is_some());
            if let Some(w) = &wake {
                if wait == WAIT_OBJECT_0 {
                    unsafe {
                        let _ = ResetEvent(w.0);
                    }
                }
            }
            let mut reconfigured = false;
            loop {
                match rx.try_recv() {
                    Ok(Cmd::Configure { enabled: e, custom_dir: c }) => {
                        enabled = e;
                        custom_dir = c;
                        reconfigured = true;
                    }
                    Ok(Cmd::Dismiss(id)) => emit(tracker.dismiss(&id), &mut last_items),
                    Ok(Cmd::ClearCompleted) => emit(tracker.clear_completed(), &mut last_items),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
                }
            }
            if reconfigured {
                dirs = if enabled { dirs_for(&custom_dir) } else { vec![] };
                watches = open_watches(&dirs);
                if !enabled {
                    tracker = Tracker::default();
                    cached_hints.clear();
                    emit(vec![], &mut last_items);
                    continue;
                }
            }

            // Re-arm any signaled directory change handle.
            if wait != WAIT_TIMEOUT {
                let idx = (wait.0.wrapping_sub(WAIT_OBJECT_0.0)) as usize;
                if idx >= wake_slot && idx - wake_slot < watches.len() {
                    unsafe {
                        let _ = FindNextChangeNotification(watches[idx - wake_slot].0);
                    }
                }
            }

            if !enabled || dirs.is_empty() {
                continue;
            }

            let now_secs = crate::util::now();
            let now_ms = origin.elapsed().as_millis() as u64;
            let snaps = snapshot_dirs(&dirs, now_secs);
            let has_partial = snaps.iter().any(|s| is_partial_name(&s.name) || is_tmp_name(&s.name));
            if has_partial {
                if tracker.needs_hints_for(&snaps, now_secs) && last_db_probe.is_none_or(|t| t.elapsed() >= Duration::from_millis(DB_POLL_MS)) {
                    cached_hints = browser_hints(&snaps, now_secs, &mut db_cache);
                    last_db_probe = Some(Instant::now());
                }
            } else if !cached_hints.is_empty() {
                // Keep hints for one final reconcile when a temp file vanishes into its completed file.
                let items = tracker.reconcile(&snaps, &cached_hints, now_ms, now_secs);
                cached_hints.clear();
                db_cache.clear();
                last_db_probe = None;
                emit(items, &mut last_items);
                continue;
            }
            let items = tracker.reconcile(&snaps, &cached_hints, now_ms, now_secs);
            if !tracker.has_active() && cached_hints.is_empty() {
                db_cache.clear();
            }
            emit(items, &mut last_items);
        }
    });

    cmd_tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_firefox_metadata_and_uri() {
        assert_eq!(parse_json_u64(r#"{"state":1,"fileSize":123456,"endTime":9}"#, "fileSize"), Some(123456));
        assert_eq!(parse_json_u64(r#"{"state":0}"#, "fileSize"), None);
        assert_eq!(decode_file_uri("C:/Users/me/My%20File%20%281%29.zip"), "C:/Users/me/My File (1).zip");
    }
}
