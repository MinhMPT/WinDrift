//! Pure download tracking and reconciliation across browsers without extensions.
use std::collections::{HashMap, HashSet};

/// Whether opening the file starts something, which nobody should do by a click on what has just come up in the pill.
pub fn starts_something(name: &str) -> bool {
    const PROGRAMS: &str = "exe com scr pif cpl msc msi msp msix msixbundle appx appxbundle appinstaller application appref-ms \
        bat cmd ps1 psm1 vbs vbe js jse wsf wsh ws wsc sct hta chm jar jnlp py pyw ahk xll reg inf diagcab \
        lnk url rdp website library-ms search-ms settingcontent-ms iso img vhd vhdx";
    name.rsplit_once('.').is_some_and(|(_, end)| PROGRAMS.split_whitespace().any(|p| p == end.trim_end().to_lowercase()))
}

/// Current lifecycle state of a tracked download.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadState {
    Active,
    Completed,
}

/// A download shown in the pill and the floating Downloads panel.
#[derive(Clone, Debug, PartialEq)]
pub struct DownloadItem {
    /// Canonical lowercase key derived from the target path (or temp path when unknown).
    pub id: String,
    /// Display filename without browser partial suffixes.
    pub name: String,
    /// Final destination path (or temp path while the real name is not yet confirmed).
    pub path: String,
    /// Active browser temporary file path, if still downloading.
    pub temp_path: Option<String>,
    pub received: u64,
    pub total: Option<u64>,
    /// Smoothed transfer rate in bytes per second.
    pub speed: f64,
    pub state: DownloadState,
    pub updated_at: i64,
    pub completed_at: Option<i64>,
}

impl DownloadItem {
    pub fn progress(&self) -> Option<f32> {
        let total = self.total.filter(|&t| t > 0)?;
        Some((self.received as f64 / total as f64).clamp(0.0, 1.0) as f32)
    }
    pub fn is_active(&self) -> bool {
        self.state == DownloadState::Active
    }
    pub fn is_completed(&self) -> bool {
        self.state == DownloadState::Completed
    }
}

/// Snapshot of a single file in a watched Downloads folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSnap {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub modified: i64,
}

/// Optional metadata read from a browser's local downloads database.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserHint {
    pub current_path: String,
    pub target_path: String,
    pub received: u64,
    pub total: Option<u64>,
    pub completed: bool,
}

const PARTIAL_SUFFIXES: &[&str] = &[".crdownload", ".part", ".opdownload", ".download", ".partial", ".bc!", ".!ut", ".fdmdownload", ".idm"];
const MAX_ITEMS: usize = 12;
/// Partial files older than this without growth are treated as abandoned until resumed.
pub const STALE_PARTIAL_SECS: i64 = 120;

/// Whether a filename ends with a well-known browser or downloader partial suffix.
pub fn is_partial_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    PARTIAL_SUFFIXES.iter().any(|s| low.ends_with(s) && low.len() > s.len())
}

/// Whether a filename is a `.tmp` file (only treated as a download when backed by a browser hint or growth).
pub fn is_tmp_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    low.ends_with(".tmp") && low.len() > 4
}

/// Strip a known partial suffix (or `.tmp`) from a filename.
pub fn strip_partial_suffix(name: &str) -> &str {
    let low = name.to_ascii_lowercase();
    for s in PARTIAL_SUFFIXES.iter().chain(&[".tmp"]) {
        if low.ends_with(s) && name.len() > s.len() {
            return &name[..name.len() - s.len()];
        }
    }
    name
}

/// Whether a filename matches Chrome/Edge/Brave's temporary `Unconfirmed <digits>.crdownload` name.
pub fn is_unconfirmed_temp(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    let Some(rest) = low.strip_prefix("unconfirmed ") else { return false };
    let Some(digits) = rest.strip_suffix(".crdownload") else { return false };
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

fn norm_key(path: &str) -> String {
    path.trim().replace('/', "\\").to_ascii_lowercase()
}

fn basename(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn sibling_target(temp_path: &str) -> String {
    let name = basename(temp_path);
    let stripped = strip_partial_suffix(name);
    if stripped.len() == name.len() {
        return temp_path.to_string();
    }
    let dir_len = temp_path.len() - name.len();
    format!("{}{}", &temp_path[..dir_len], stripped)
}

#[derive(Clone, Debug)]
struct ActiveTrack {
    id: String,
    name: String,
    target_path: String,
    temp_path: String,
    received: u64,
    total: Option<u64>,
    speed: f64,
    last_ms: u64,
    updated_at: i64,
    last_bytes: u64,
    last_growth_at: i64,
    /// True once confirmed as a real download (always true for known partial suffixes or matched browser hints).
    confirmed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Tracker {
    active: HashMap<String, ActiveTrack>,
    /// Tracks `.tmp` sizes before they grow or match a browser hint.
    tmp_seen: HashMap<String, u64>,
    completed: Vec<DownloadItem>,
    dismissed: HashSet<String>,
}

impl Tracker {
    pub fn has_active(&self) -> bool {
        self.active.values().any(|a| a.confirmed)
    }

    /// True only while at least one fresh partial file still lacks a confirmed filename or total size.
    pub fn needs_hints_for(&self, snaps: &[FileSnap], now_secs: i64) -> bool {
        for s in snaps {
            if !is_partial_name(&s.name) && !is_tmp_name(&s.name) {
                continue;
            }
            if now_secs.saturating_sub(s.modified) > STALE_PARTIAL_SECS {
                continue;
            }
            let temp_key = norm_key(&s.path);
            match self.active.get(&temp_key) {
                Some(a) => {
                    if a.total.is_none() || is_unconfirmed_temp(basename(&a.target_path)) {
                        return true;
                    }
                }
                None => {
                    let derived = norm_key(&sibling_target(&s.path));
                    if !self.dismissed.contains(&derived) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn dismiss(&mut self, id: &str) -> Vec<DownloadItem> {
        let key = norm_key(id);
        self.dismissed.insert(key.clone());
        self.completed.retain(|i| norm_key(&i.id) != key);
        self.active.retain(|_, a| norm_key(&a.id) != key);
        self.items()
    }

    pub fn clear_completed(&mut self) -> Vec<DownloadItem> {
        for c in &self.completed {
            self.dismissed.insert(norm_key(&c.id));
        }
        self.completed.clear();
        self.items()
    }

    pub fn items(&self) -> Vec<DownloadItem> {
        let mut active: Vec<DownloadItem> = self
            .active
            .values()
            .filter(|a| a.confirmed)
            .map(|a| DownloadItem {
                id: a.id.clone(),
                name: a.name.clone(),
                path: a.target_path.clone(),
                temp_path: Some(a.temp_path.clone()),
                received: a.received,
                total: a.total,
                speed: a.speed,
                state: DownloadState::Active,
                updated_at: a.updated_at,
                completed_at: None,
            })
            .collect();
        active.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then_with(|| a.name.cmp(&b.name)));

        let mut completed = self.completed.clone();
        completed.sort_by(|a, b| b.completed_at.unwrap_or(0).cmp(&a.completed_at.unwrap_or(0)).then_with(|| a.name.cmp(&b.name)));

        let mut out = Vec::with_capacity(MAX_ITEMS);
        out.extend(active);
        out.extend(completed);
        out.truncate(MAX_ITEMS);
        out
    }

    pub fn reconcile(&mut self, snaps: &[FileSnap], hints: &[BrowserHint], now_ms: u64, now_secs: i64) -> Vec<DownloadItem> {
        let by_path: HashMap<String, &FileSnap> = snaps.iter().map(|s| (norm_key(&s.path), s)).collect();
        let mut seen_temps: HashSet<String> = HashSet::new();
        let mut hint_by_current: HashMap<String, &BrowserHint> = HashMap::new();
        let mut hint_by_target: HashMap<String, &BrowserHint> = HashMap::new();
        for h in hints {
            if !h.current_path.is_empty() {
                hint_by_current.insert(norm_key(&h.current_path), h);
            }
            if !h.target_path.is_empty() {
                hint_by_target.insert(norm_key(&h.target_path), h);
            }
        }

        // Update/create active tracks from current partial files.
        let mut stale_temps: Vec<String> = Vec::new();
        for s in snaps {
            let temp_key = norm_key(&s.path);
            let partial = is_partial_name(&s.name);
            let tmp = !partial && is_tmp_name(&s.name);
            if !partial && !tmp {
                continue;
            }
            let is_existing = self.active.contains_key(&temp_key);
            if !is_existing && now_secs.saturating_sub(s.modified) > STALE_PARTIAL_SECS {
                continue;
            }
            let hint = hint_by_current.get(&temp_key).copied();
            let confirmed = if partial {
                true
            } else {
                let prev = self.tmp_seen.insert(temp_key.clone(), s.bytes);
                hint.is_some() || self.active.get(&temp_key).is_some_and(|a| a.confirmed) || prev.is_some_and(|b| s.bytes > b)
            };
            if !confirmed {
                continue;
            }
            seen_temps.insert(temp_key.clone());

            let target_path = hint.filter(|h| !h.target_path.is_empty()).map(|h| h.target_path.clone()).unwrap_or_else(|| {
                if let Some(prev) = self.active.get(&temp_key) {
                    if !prev.target_path.is_empty() && !is_partial_name(basename(&prev.target_path)) {
                        return prev.target_path.clone();
                    }
                }
                sibling_target(&s.path)
            });
            let id = norm_key(&target_path);
            // If user explicitly dismissed this active item, only bring it back if bytes changed after dismissal.
            let target_name = basename(&target_path);
            let name = if is_unconfirmed_temp(&s.name) && target_path == s.path {
                "Downloading…".to_string()
            } else if target_name.is_empty() {
                strip_partial_suffix(&s.name).to_string()
            } else {
                strip_partial_suffix(target_name).to_string()
            };

            let received = hint.map_or(s.bytes, |h| h.received.max(s.bytes));
            let total = hint.and_then(|h| h.total.filter(|&t| t > 0)).or_else(|| self.active.get(&temp_key).and_then(|a| a.total));

            if let Some(cur) = self.active.get_mut(&temp_key) {
                let grew = received > cur.last_bytes;
                if grew || s.modified > cur.last_growth_at {
                    cur.last_growth_at = now_secs.max(s.modified);
                } else if now_secs.saturating_sub(s.modified.max(cur.last_growth_at)) > STALE_PARTIAL_SECS {
                    stale_temps.push(temp_key.clone());
                    continue;
                }
                let dt = now_ms.saturating_sub(cur.last_ms) as f64 / 1000.0;
                if dt >= 0.2 {
                    let delta = received.saturating_sub(cur.last_bytes) as f64;
                    let instant = delta / dt;
                    cur.speed = if cur.speed <= 0.0 { instant } else { cur.speed * 0.65 + instant * 0.35 };
                    cur.last_ms = now_ms;
                    cur.last_bytes = received;
                }
                cur.id = id;
                cur.name = name;
                cur.target_path = target_path;
                cur.received = received;
                cur.total = total;
                cur.updated_at = now_secs;
                cur.confirmed = true;
            } else if !self.dismissed.contains(&id) {
                self.active.insert(
                    temp_key.clone(),
                    ActiveTrack {
                        id,
                        name,
                        target_path,
                        temp_path: s.path.clone(),
                        received,
                        total,
                        speed: 0.0,
                        last_ms: now_ms,
                        updated_at: now_secs,
                        last_bytes: received,
                        last_growth_at: s.modified.max(0),
                        confirmed: true,
                    },
                );
            }
        }

        // Drop stale partial files without marking them completed so resumed downloads re-enter cleanly.
        for temp_key in stale_temps {
            self.active.remove(&temp_key);
        }

        // Remove stale `.tmp` entries that vanished without ever becoming active.
        self.tmp_seen.retain(|k, _| by_path.contains_key(k));

        // Transition disappeared temp files to completed or cancelled.
        let disappeared: Vec<String> = self.active.keys().filter(|k| !seen_temps.contains(*k)).cloned().collect();
        for temp_key in disappeared {
            let Some(mut track) = self.active.remove(&temp_key) else { continue };
            let target_key = norm_key(&track.target_path);
            let mut final_snap = by_path.get(&target_key).copied();
            let hint_done = hint_by_target.get(&target_key).copied().or_else(|| hint_by_current.get(&temp_key).copied());

            // For `Unconfirmed <digits>.crdownload` without an earlier DB hint, match a completed hint or new final file.
            if final_snap.is_none() && is_unconfirmed_temp(basename(&track.temp_path)) {
                if let Some(h) = hints.iter().find(|h| h.completed && !h.target_path.is_empty() && by_path.contains_key(&norm_key(&h.target_path))) {
                    track.target_path = h.target_path.clone();
                    track.name = basename(&h.target_path).to_string();
                    track.id = norm_key(&h.target_path);
                    final_snap = by_path.get(&track.id).copied();
                } else {
                    // Fallback: pick a recent non-partial file matching the tracked size closely.
                    let candidate = snaps.iter().filter(|s| !is_partial_name(&s.name) && !is_tmp_name(&s.name) && s.bytes > 0).find(|s| {
                        let same_size = s.bytes == track.received || (track.received > 0 && s.bytes.abs_diff(track.received) <= 64 * 1024);
                        same_size && !self.completed.iter().any(|c| norm_key(&c.path) == norm_key(&s.path))
                    });
                    if let Some(c) = candidate {
                        track.target_path = c.path.clone();
                        track.name = c.name.clone();
                        track.id = norm_key(&c.path);
                        final_snap = Some(c);
                    }
                }
            }

            let finished_bytes = final_snap.map(|s| s.bytes).filter(|&b| b > 0).or_else(|| hint_done.filter(|h| h.completed).map(|h| h.received.max(track.received)).filter(|&b| b > 0));
            if let Some(bytes) = finished_bytes {
                let id = norm_key(&track.target_path);
                self.dismissed.remove(&id);
                self.completed.retain(|c| norm_key(&c.id) != id);
                self.completed.push(DownloadItem {
                    id,
                    name: track.name,
                    path: track.target_path,
                    temp_path: None,
                    received: bytes,
                    total: Some(bytes),
                    speed: 0.0,
                    state: DownloadState::Completed,
                    updated_at: now_secs,
                    completed_at: Some(now_secs),
                });
            }
        }

        // Prune dismissed IDs that no longer correspond to anything present.
        let live_targets: HashSet<String> = self.active.values().map(|a| a.id.clone()).chain(self.completed.iter().map(|c| c.id.clone())).collect();
        self.dismissed.retain(|id| live_targets.contains(id) || by_path.contains_key(id));

        // Ensure Firefox-style paired 0-byte placeholder files never confuse callers; keep completed list capped.
        if self.completed.len() > MAX_ITEMS {
            self.completed.sort_by_key(|a| std::cmp::Reverse(a.completed_at.unwrap_or(0)));
            self.completed.truncate(MAX_ITEMS);
        }

        self.items()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(path: &str, bytes: u64, modified: i64) -> FileSnap {
        FileSnap { path: path.into(), name: basename(path).into(), bytes, modified }
    }

    #[test]
    fn suffixes_and_unconfirmed_detection() {
        assert!(is_partial_name("setup.exe.crdownload"));
        assert!(is_partial_name("ARCHIVE.ZIP.PART"));
        assert!(is_partial_name("video.mp4.opdownload"));
        assert!(is_partial_name("file.download"));
        assert!(is_partial_name("iso.partial"));
        assert!(!is_partial_name("document.pdf"));
        assert!(!is_partial_name(".crdownload"));
        assert!(is_tmp_name("abc.tmp"));
        assert!(!is_tmp_name(".tmp"));
        assert_eq!(strip_partial_suffix("report.pdf.crdownload"), "report.pdf");
        assert_eq!(strip_partial_suffix("game.zip.part"), "game.zip");
        assert!(is_unconfirmed_temp("Unconfirmed 482913.crdownload"));
        assert!(!is_unconfirmed_temp("Unconfirmed foo.crdownload"));
    }

    #[test]
    fn chrome_unconfirmed_with_browser_hint_and_completion() {
        let mut t = Tracker::default();
        let temp = r"C:\Users\me\Downloads\Unconfirmed 12345.crdownload";
        let target = r"C:\Users\me\Downloads\Windrift.zip";
        let hint = BrowserHint { current_path: temp.into(), target_path: target.into(), received: 500, total: Some(1000), completed: false };

        let items = t.reconcile(&[snap(temp, 500, 10)], std::slice::from_ref(&hint), 1000, 10);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "Windrift.zip");
        assert_eq!(items[0].progress(), Some(0.5));
        assert!(items[0].is_active());

        let hint2 = BrowserHint { received: 800, ..hint };
        let items = t.reconcile(&[snap(temp, 800, 11)], &[hint2], 2000, 11);
        assert!((items[0].speed - 300.0).abs() < 1.0);
        assert_eq!(items[0].progress(), Some(0.8));

        let done_hint = BrowserHint { current_path: target.into(), target_path: target.into(), received: 1000, total: Some(1000), completed: true };
        let items = t.reconcile(&[snap(target, 1000, 12)], &[done_hint], 3000, 12);
        assert_eq!(items.len(), 1);
        assert!(items[0].is_completed());
        assert_eq!(items[0].received, 1000);
        assert_eq!(items[0].progress(), Some(1.0));
        assert_eq!(items[0].path, target);
    }

    #[test]
    fn firefox_part_with_zero_byte_placeholder_tracks_once_and_completes() {
        let mut t = Tracker::default();
        let placeholder = r"C:\Users\me\Downloads\ubuntu.iso";
        let part = r"C:\Users\me\Downloads\ubuntu.iso.part";

        let items = t.reconcile(&[snap(placeholder, 0, 10), snap(part, 2048, 10)], &[], 1000, 10);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "ubuntu.iso");
        assert_eq!(items[0].received, 2048);
        assert_eq!(items[0].total, None);
        assert_eq!(items[0].progress(), None);

        let items = t.reconcile(&[snap(placeholder, 4096, 12)], &[], 3000, 12);
        assert_eq!(items.len(), 1);
        assert!(items[0].is_completed());
        assert_eq!(items[0].received, 4096);
    }

    #[test]
    fn cancelled_download_is_dropped_and_tmp_requires_growth_or_hint() {
        let mut t = Tracker::default();
        let static_tmp = r"C:\Users\me\Downloads\notes.tmp";
        assert!(t.reconcile(&[snap(static_tmp, 100, 10)], &[], 1000, 10).is_empty());
        // Growing .tmp becomes tracked.
        let items = t.reconcile(&[snap(static_tmp, 500, 11)], &[], 2000, 11);
        assert_eq!(items.len(), 1);
        // Disappears without final file -> cancelled, dropped.
        assert!(t.reconcile(&[], &[], 3000, 12).is_empty());
    }

    #[test]
    fn dismiss_and_clear_completed_keep_active_items() {
        let mut t = Tracker::default();
        let a_part = r"C:\DL\a.zip.crdownload";
        let b_part = r"C:\DL\b.zip.part";
        let b_final = r"C:\DL\b.zip";
        t.reconcile(&[snap(a_part, 100, 1), snap(b_part, 200, 1)], &[], 1000, 1);
        let items = t.reconcile(&[snap(a_part, 300, 2), snap(b_final, 500, 2)], &[], 2000, 2);
        assert_eq!(items.len(), 2);
        assert!(items[0].is_active() && items[1].is_completed());

        let after_clear = t.clear_completed();
        assert_eq!(after_clear.len(), 1);
        assert_eq!(after_clear[0].name, "a.zip");

        let after_dismiss = t.dismiss(&after_clear[0].id);
        assert!(after_dismiss.is_empty());
    }

    #[test]
    fn stale_partial_file_is_ignored_until_it_resumes() {
        let mut t = Tracker::default();
        let part = r"C:\DL\old.iso.crdownload";
        // Old abandoned partial file is ignored immediately.
        assert!(t.reconcile(&[snap(part, 1024, 100)], &[], 1000, 100 + STALE_PARTIAL_SECS + 1).is_empty());

        // Active download that stops growing is evicted without completing.
        assert_eq!(t.reconcile(&[snap(part, 1024, 500)], &[], 2000, 500).len(), 1);
        assert!(t.reconcile(&[snap(part, 1024, 500)], &[], 3000, 500 + STALE_PARTIAL_SECS + 1).is_empty());

        // Resuming the download (newer mtime and/or size) tracks it again.
        let resumed = t.reconcile(&[snap(part, 2048, 700)], &[], 4000, 700);
        assert_eq!(resumed.len(), 1);
        assert!(resumed[0].is_active());
    }

    #[test]
    fn needs_hints_stops_once_metadata_is_resolved() {
        let mut t = Tracker::default();
        let temp = r"C:\DL\Unconfirmed 999.crdownload";
        let target = r"C:\DL\app.zip";
        let s = snap(temp, 512, 100);
        assert!(t.needs_hints_for(std::slice::from_ref(&s), 100));
        // Stale files never request browser DB hints.
        assert!(!t.needs_hints_for(std::slice::from_ref(&s), 100 + STALE_PARTIAL_SECS + 1));

        let hint = BrowserHint { current_path: temp.into(), target_path: target.into(), received: 512, total: Some(4096), completed: false };
        let items = t.reconcile(std::slice::from_ref(&s), &[hint], 1000, 100);
        assert_eq!(items.len(), 1);
        // Both target name and total size are now known -> no further DB polling needed.
        assert!(!t.needs_hints_for(&[s], 105));
    }
}
