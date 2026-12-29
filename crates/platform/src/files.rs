//! Finding files through the index Windows already keeps, plus a lightweight local cache for
//! Desktop, Downloads, and Documents (fast accentless Vietnamese & unindexed file matching).
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use windows::core::*;
use windows::Storage::Search::*;
use windows::Storage::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub size: Option<u64>,
    pub modified: Option<i64>,
}

/// Files and folders under the user's profile whose name contains every word of `query`.
pub fn search(query: &str, max: usize) -> Result<Vec<Hit>> {
    let Some((home, names)) = home().zip(names(query)) else { return Ok(vec![]) };
    find(&home, &names, max)
}
/// The same everywhere else, for those who let Windows index more than their own folders. A disk it does not index has
/// nothing to say, and says so at once.
pub fn elsewhere(query: &str, max: usize) -> Vec<Hit> {
    let Some((home, names)) = home().zip(names(query)) else { return vec![] };
    let filter = format!("{names} AND NOT System.ItemPathDisplay:~<\"{home}\\\"");
    let mut out = vec![];
    for disk in crate::stats::fixed() {
        if out.len() < max {
            out.extend(find(&format!("{disk}:\\"), &filter, max - out.len()).unwrap_or_default());
        }
    }
    out
}

/// Fast accent-insensitive local search across Desktop, Downloads, and Documents (depth <= 2).
pub fn quick_local(query: &str, max: usize) -> Vec<Hit> {
    let q = query.trim();
    if q.is_empty() || max == 0 {
        return vec![];
    }
    let snapshot = cached_local_entries();
    let now = crate::util::local_now();
    let mut scored: Vec<(i32, Hit)> = snapshot
        .into_iter()
        .filter_map(|h| {
            let s = smooth_core::search::score_file(q, &h.name, h.folder, h.modified, now)?;
            Some((s, h))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.len().cmp(&b.1.name.len())));
    scored.into_iter().take(max).map(|(_, h)| h).collect()
}

fn known_dir(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let pw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = pw.to_string().ok();
        CoTaskMemFree(Some(pw.0 as _));
        s.filter(|s| !s.is_empty()).map(PathBuf::from)
    }
}

fn local_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for (id, fallback) in [(&FOLDERID_Desktop, "Desktop"), (&FOLDERID_Downloads, "Downloads"), (&FOLDERID_Documents, "Documents")] {
        let p = known_dir(id).or_else(|| home().map(|h| PathBuf::from(h).join(fallback)));
        if let Some(p) = p.filter(|p| p.is_dir()) {
            if !out.iter().any(|x: &PathBuf| x == &p) {
                out.push(p);
            }
        }
    }
    out
}

fn cached_local_entries() -> Vec<Hit> {
    const TTL_SECS: u64 = 30;
    const CAP: usize = 800;
    static CACHE: Mutex<Option<(Instant, Vec<Hit>)>> = Mutex::new(None);
    {
        let guard = CACHE.lock().unwrap();
        if let Some((at, entries)) = &*guard {
            if at.elapsed().as_secs() < TTL_SECS {
                return entries.clone();
            }
        }
    }
    let mut entries = Vec::new();
    for root in local_roots() {
        scan_dir(&root, 0, 2, CAP, &mut entries);
        if entries.len() >= CAP {
            break;
        }
    }
    *CACHE.lock().unwrap() = Some((Instant::now(), entries.clone()));
    entries
}

fn scan_dir(dir: &Path, depth: usize, max_depth: usize, cap: usize, out: &mut Vec<Hit>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        if out.len() >= cap {
            return;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini") || matches!(name.as_str(), "node_modules" | "target" | ".git") {
            continue;
        }
        let Ok(ft) = entry.file_type() else { continue };
        let folder = ft.is_dir();
        if !folder && !ft.is_file() {
            continue;
        }
        let path = entry.path();
        let (size, modified) = read_meta(&path, folder);
        out.push(Hit { name, path: path.to_string_lossy().into_owned(), folder, size, modified });
        if folder && depth < max_depth && out.len() < cap {
            scan_dir(&path, depth + 1, max_depth, cap, out);
        }
    }
}

fn read_meta(path: &Path, folder: bool) -> (Option<u64>, Option<i64>) {
    let Ok(meta) = std::fs::metadata(path) else { return (None, None) };
    let size = (!folder).then_some(meta.len());
    let modified = meta.modified().ok().and_then(to_local_unix);
    (size, modified)
}

fn to_local_unix(t: SystemTime) -> Option<i64> {
    let utc = t.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    Some(crate::util::to_local(utc))
}

/// What programs keep for themselves, and shortcuts to apps, which are found as apps.
const OF_NO_USE: [&str; 2] = [r"\AppData\", r"\Start Menu\"];

fn home() -> Option<String> {
    std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty())
}
/// The question to the index: every word somewhere in the name.
fn names(query: &str) -> Option<String> {
    let words: Vec<String> = query.split_whitespace().map(|w| w.replace(['"', '*', '(', ')', ':'], "")).filter(|w| !w.is_empty()).collect();
    (!words.is_empty()).then(|| words.iter().map(|w| format!("System.FileName:~=\"{w}\"")).collect::<Vec<_>>().join(" AND "))
}
fn find(dir: &str, filter: &str, max: usize) -> Result<Vec<Hit>> {
    let o = QueryOptions::new()?;
    o.SetFolderDepth(FolderDepth::Deep)?;
    o.SetIndexerOption(IndexerOption::OnlyUseIndexer)?;
    o.SetUserSearchFilter(&HSTRING::from(filter))?;
    let sort = o.SortOrder()?;
    sort.Clear()?;
    sort.Append(&SortEntry { PropertyName: h!("System.DateModified").clone(), AscendingOrder: false })?;
    let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir))?.join()?;
    let items = dir.CreateItemQueryWithOptions(&o)?.GetItemsAsync(0, max as u32)?.join()?;
    Ok(items
        .into_iter()
        .filter_map(|i| {
            let name = i.Name().ok()?.to_string();
            let path = i.Path().ok()?.to_string();
            let folder = i.IsOfType(StorageItemTypes::Folder).unwrap_or(false);
            let (size, modified) = read_meta(Path::new(&path), folder);
            Some(Hit { name, path, folder, size, modified })
        })
        .filter(|h| !h.path.is_empty() && !OF_NO_USE.iter().any(|p| h.path.contains(p)))
        .collect())
}
