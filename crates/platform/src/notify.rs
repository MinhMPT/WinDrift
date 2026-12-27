//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::looks::Looks;
use smooth_core::toast::{face, lines, link, silent, Face};
use std::collections::HashSet;
use std::ffi::CStr;
use std::fs::File;
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
use windows::core::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    /// Where a click leads, when the notification says so itself.
    pub link: Option<String>,
    /// Whether the notification asked not to play a sound (`<audio silent="true"/>`).
    pub silent: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Look,
    Remove(u32),
    Clear,
}

/// The list that Windows itself keeps.
fn database() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}
type Stamp = (u64, SystemTime);
/// Changes whenever a notification comes or goes, and costs next to nothing to ask for. The time in the
/// folder lags behind, only an open file tells the real one.
fn stamp() -> Option<(Stamp, Option<Stamp>)> {
    let of = |p: PathBuf| {
        let m = File::open(p).ok()?.metadata().ok()?;
        Some((m.len(), m.modified().ok()?))
    };
    let db = database()?;
    // New entries go to a second file first, which is not always there.
    Some((of(db.clone())?, of(db.with_extension("db-wal"))))
}

/// Read them from the list that Windows itself keeps. The official way to the words of a notification brings
/// some builds of Windows 11 down, along with whoever asked, as soon as there are three of them. It also leaves
/// out the pictures. `None` when the list cannot be read or looks different than expected. `known` are those
/// from the last time.
fn read(ids: &[u32], known: &[Note]) -> Option<Vec<Note>> {
    const ONE: &CStr = c"SELECT n.Payload, h.PrimaryId, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 ORDER BY n.ArrivalTime DESC LIMIT 1";
    let db = Db::open(&database()?)?;
    let mut out = vec![];
    for id in ids {
        let Some([xml, sender, at]) = db.rows(ONE, *id as i64)?.pop().and_then(|r| <[String; 3]>::try_from(r).ok()) else { continue };
        let mut lines = lines(&xml);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        out.push(Note {
            id: *id,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            aumid: sender,
            title,
            body: lines.join("\n"),
            at: at.parse::<i64>().unwrap_or(0) / 10_000_000 - 11_644_473_600,
            face: face(&xml),
            link: link(&xml),
            silent: silent(&xml),
        });
    }
    Some(out)
}
/// The official way, in case the other one stops working.
fn ask(n: &UserNotification) -> Result<Note> {
    // Windows does not say who sent it when the program was not installed as a package.
    let info = n.AppInfo().ok();
    let mut lines = vec![];
    for b in n.Notification()?.Visual()?.Bindings()? {
        for t in b.GetTextElements()? {
            let t = t.Text()?.to_string();
            if !t.trim().is_empty() {
                lines.push(t.trim().to_string());
            }
        }
    }
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Ok(Note {
        id: n.Id()?,
        app: info.as_ref().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default(),
        aumid: info.and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default(),
        title,
        body: lines.join("\n"),
        at: n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        face: None,
        link: None,
        silent: false,
    })
}

/// Plays the Windows notification sound asynchronously without blocking the UI thread.
/// Uses the active Windows Sound Scheme (`Notification.Default`) and falls back to
/// `%SystemRoot%\Media\Windows Notify System Generic.wav` if the scheme alias is silent/unset.
pub fn play_sound() {
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};
    unsafe {
        if PlaySoundW(w!("Notification.Default"), None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT).as_bool() {
            return;
        }
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let wav = root.join(r"Media\Windows Notify System Generic.wav");
        if wav.is_file() {
            let path = HSTRING::from(wav.as_os_str());
            let _ = PlaySoundW(&path, None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT);
        }
    }
}

/// Removing or clearing a notification through the listener does not always take: Windows keeps handing
/// the same ones back, so they would reappear. We remember the ids the user got rid of and leave them out
fn windows_quiet_hours() -> bool {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    const WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED: u64 = 0x0D83_063E_A3BF_1C75;
    type NtQueryWnfStateDataFn = unsafe extern "system" fn(*const u64, *const std::ffi::c_void, *const std::ffi::c_void, *mut u32, *mut u32, *mut u32) -> i32;
    unsafe {
        let Ok(ntdll) = GetModuleHandleW(w!("ntdll.dll")) else { return false };
        let Some(proc) = GetProcAddress(ntdll, s!("NtQueryWnfStateData")) else { return false };
        let query: NtQueryWnfStateDataFn = std::mem::transmute(proc);
        let (mut stamp, mut profile, mut len) = (0u32, 0u32, size_of::<u32>() as u32);
        let status = query(&WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED, std::ptr::null(), std::ptr::null(), &mut stamp, &mut profile, &mut len);
        status == 0 && len >= size_of::<u32>() as u32 && profile != 0
    }
}

fn windows_sound_enabled() -> bool {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut val = 1u32;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings"),
            w!("NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut val as *mut _ as *mut _),
            Some(&mut size),
        )
    };
    if status == ERROR_SUCCESS {
        val != 0
    } else {
        true
    }
}

fn windows_accepts_notifications() -> bool {
    use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_ACCEPTS_NOTIFICATIONS};
    matches!(unsafe { SHQueryUserNotificationState() }, Ok(QUNS_ACCEPTS_NOTIFICATIONS) | Err(_))
}

fn is_windows_silenced(quiet_hours: bool, sound_enabled: bool, accepts: bool) -> bool {
    quiet_hours || !sound_enabled || !accepts
}

const CLSID_QUIET_HOURS_SETTINGS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
const IID_I_QUIET_HOURS_SETTINGS: GUID = GUID::from_u128(0x6bff4732_81ec_4ffb_ae67_b6c1bc29631f);
const SUPPRESSED_PROFILE: &str = "Microsoft.QuietHoursProfile.AlarmsOnly";
const DEFAULT_PROFILE: &str = "Microsoft.QuietHoursProfile.Unrestricted";

#[repr(C)]
struct IQuietHoursSettingsVtbl {
    base: IUnknown_Vtbl,
    get_user_selected_profile: unsafe extern "system" fn(*mut std::ffi::c_void, *mut PWSTR) -> HRESULT,
    put_user_selected_profile: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR) -> HRESULT,
}

fn with_quiet_hours<T>(f: impl FnOnce(*mut std::ffi::c_void, &IQuietHoursSettingsVtbl) -> Option<T>) -> Option<T> {
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED};
    unsafe {
        let init_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let res = (|| {
            let unk: IUnknown = CoCreateInstance(&CLSID_QUIET_HOURS_SETTINGS, None, CLSCTX_LOCAL_SERVER).ok()?;
            let mut raw = std::ptr::null_mut();
            let hr = (Interface::vtable(&unk).QueryInterface)(unk.as_raw(), &IID_I_QUIET_HOURS_SETTINGS, &mut raw);
            if hr.is_err() || raw.is_null() {
                return None;
            }
            let vtbl = &**(raw as *const *const IQuietHoursSettingsVtbl);
            let out = f(raw, vtbl);
            (vtbl.base.Release)(raw);
            out
        })();
        if init_ok {
            CoUninitialize();
        }
        res
    }
}

fn get_quiet_profile() -> Option<String> {
    use windows::Win32::System::Com::CoTaskMemFree;
    with_quiet_hours(|raw, vtbl| unsafe {
        let mut ptr = PWSTR::null();
        let hr = (vtbl.get_user_selected_profile)(raw, &mut ptr);
        if hr.is_err() || ptr.is_null() {
            return None;
        }
        let s = ptr.to_string().ok();
        CoTaskMemFree(Some(ptr.0 as _));
        s
    })
}

fn set_quiet_profile(profile: &str) -> bool {
    let wide = HSTRING::from(profile);
    with_quiet_hours(|raw, vtbl| unsafe { (vtbl.put_user_selected_profile)(raw, PCWSTR(wide.as_ptr())).is_ok().then_some(()) }).is_some()
}

fn quiet_note() -> PathBuf {
    crate::util::data_dir().join("quiet.txt")
}

fn quiet_restore_target(saved: &str) -> &str {
    let trimmed = saved.trim();
    if trimmed.is_empty() {
        DEFAULT_PROFILE
    } else {
        trimmed
    }
}

static QUIET_LOCK: Mutex<()> = Mutex::new(());

/// Whether WinDrift has saved and overridden Windows' Do Not Disturb profile.
pub fn windows_banners_suppressed() -> bool {
    quiet_note().exists()
}

/// Switches Windows Do Not Disturb to Alarms Only while WinDrift runs so only WinDrift shows
/// banners and plays chimes, saving the previous profile to `quiet.txt` for safe restoration.
pub fn suppress_windows_banners() {
    let _g = QUIET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = quiet_note();
    if !path.exists() {
        let Some(prev) = get_quiet_profile().filter(|s| !s.trim().is_empty()) else { return };
        if smooth_core::store::write_atomic(&path, prev.trim().as_bytes()).is_err() {
            return;
        }
    }
    let _ = set_quiet_profile(SUPPRESSED_PROFILE);
}

/// Restores Windows' previous Do Not Disturb profile from `quiet.txt` if WinDrift overrode it.
pub fn restore_windows_banners() {
    let _g = QUIET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = quiet_note();
    let Ok(saved) = std::fs::read_to_string(&path) else { return };
    let target = quiet_restore_target(&saved);
    let _ = set_quiet_profile(target);
    let _ = std::fs::remove_file(path);
}

/// Whether Windows is currently suppressing its own toast sound (Do Not Disturb / Focus Assist,
/// global notification sound disabled, or non-accepting user notification state).
pub fn windows_silenced() -> bool {
    windows_banners_suppressed() || is_windows_silenced(windows_quiet_hours(), windows_sound_enabled(), windows_accepts_notifications())
}

/// until Windows drops them for good. `present` are the ids it lists now; `cleared` means the user just
/// cleared everything.
fn still_gone(gone: &mut HashSet<u32>, present: &[u32], cleared: bool) {
    if cleared {
        gone.extend(present.iter().copied());
    }
    // Once Windows forgets one, so do we, so a later notification may reuse its id.
    gone.retain(|id| present.contains(id));
}

/// Tracks dismissed/cleared notification IDs so stale snapshots from Windows never resurrect them.
#[derive(Default)]
struct Filter {
    dismissed: HashSet<u32>,
    seen: Option<HashSet<u32>>,
    looked: Vec<u32>,
}

impl Filter {
    fn dismiss(&mut self, id: u32) {
        self.dismissed.insert(id);
        self.looked.clear();
    }
    fn clear(&mut self, ids: impl IntoIterator<Item = u32>) {
        let seen = self.seen.get_or_insert_with(HashSet::new);
        for id in ids {
            self.dismissed.insert(id);
            seen.insert(id);
        }
        self.looked.clear();
    }
    /// Prunes dismissed IDs that Windows has finally dropped, returning only currently visible IDs.
    fn visible_ids(&mut self, raw: &[u32]) -> Vec<u32> {
        still_gone(&mut self.dismissed, raw, false);
        raw.iter().copied().filter(|id| !self.dismissed.contains(id)).collect()
    }
    fn record_seen(&mut self, ids: HashSet<u32>) -> Vec<u32> {
        let new = self.seen.as_ref().map_or(vec![], |s| ids.difference(s).copied().collect());
        let seen = self.seen.get_or_insert_with(HashSet::new);
        seen.extend(ids);
        new
    }
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("notifications", move || {
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join())) {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        let mut filter = Filter::default();
        let mut late: u32 = 0;
        let mut forced = false;
        let mut looks = Looks::default();
        loop {
            // The change event only works for packaged apps, so look every now and then. Every notification
            // there is costs several calls into another process, so ask first whether anything was written.
            match rx.recv_timeout(Duration::from_millis(1500)) {
                Ok(Cmd::Remove(id)) => {
                    filter.dismiss(id);
                    let _ = l.RemoveNotification(id);
                    forced = true;
                    looks.again();
                    let before = last.len();
                    last.retain(|n| n.id != id);
                    if last.len() != before {
                        post(Event::All(last.clone(), vec![]));
                    }
                }
                Ok(Cmd::Clear) => {
                    let mut all: Vec<u32> = last.iter().map(|n| n.id).chain(filter.looked.iter().copied()).collect();
                    let mut queried = false;
                    if allowed(l.GetAccessStatus()) {
                        if let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) {
                            queried = true;
                            all.extend((&list).into_iter().filter_map(|n| n.Id().ok()));
                        }
                    }
                    all.sort_unstable();
                    all.dedup();
                    filter.clear(all.iter().copied());
                    let _ = l.ClearNotifications();
                    for id in all {
                        let _ = l.RemoveNotification(id);
                    }
                    if !queried {
                        forced = true;
                        looks.again();
                    }
                    if !last.is_empty() {
                        last.clear();
                        post(Event::All(vec![], vec![]));
                    }
                }
                Ok(Cmd::Look) => looks.again(),
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            // Before the look: what is written during it counts for the next one.
            if !looks.due(stamp()) {
                continue;
            }
            if !allowed(l.GetAccessStatus()) {
                looks.again();
                continue;
            }
            let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) else {
                looks.again();
                continue;
            };
            let raw_ids: Vec<u32> = (&list).into_iter().filter_map(|n| n.Id().ok()).collect();
            let ids = filter.visible_ids(&raw_ids);
            if !forced && filter.seen.is_some() && ids.len() == filter.looked.len() && ids.iter().all(|i| filter.looked.contains(i)) {
                continue;
            }
            let mut now = match read(&ids, &last) {
                Some(v) => v,
                None if late < 5 => {
                    late += 1;
                    looks.again();
                    continue;
                }
                None => list.into_iter().filter_map(|n| ask(&n).ok()).filter(|n| !filter.dismissed.contains(&n.id)).collect(),
            };
            // One that is not written down yet is there the next time. If it never is, that is that.
            late = if now.len() < ids.len() && late < 5 { late + 1 } else { 0 };
            filter.looked = if late == 0 {
                ids
            } else {
                looks.again();
                vec![]
            };
            forced = false;
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            now.retain(|n| !filter.dismissed.contains(&n.id));
            now.sort_by_key(|n| std::cmp::Reverse(n.at));
            let visible_set: HashSet<u32> = now.iter().map(|n| n.id).collect();
            let new = filter.record_seen(visible_set);
            if now != last {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_suppresses_stale_ids_while_allowing_new_notifications() {
        let mut f = Filter::default();
        assert_eq!(f.visible_ids(&[1, 2]), vec![1, 2]);
        assert!(f.record_seen([1, 2].into_iter().collect()).is_empty());
        f.clear([1, 2]);
        assert!(f.visible_ids(&[1, 2]).is_empty());
        let vis = f.visible_ids(&[1, 2, 3]);
        assert_eq!(vis, vec![3]);
        let new = f.record_seen(vis.into_iter().collect());
        assert_eq!(new, vec![3]);
    }

    #[test]
    fn dismissed_ids_prune_once_windows_drops_them() {
        let mut f = Filter::default();
        f.dismiss(10);
        assert_eq!(f.visible_ids(&[10, 11]), vec![11]);
        assert!(f.dismissed.contains(&10));
        assert_eq!(f.visible_ids(&[11]), vec![11]);
        assert!(!f.dismissed.contains(&10));
    }

    #[test]
    fn cleared_notifications_stay_gone_until_windows_drops_them() {
        let mut gone = HashSet::new();
        still_gone(&mut gone, &[1, 2, 3], true);
        assert_eq!(gone, HashSet::from([1, 2, 3]));
        still_gone(&mut gone, &[3, 2, 1], false);
        assert_eq!(gone, HashSet::from([1, 2, 3]));
        still_gone(&mut gone, &[1, 3], false);
        assert_eq!(gone, HashSet::from([1, 3]));
        still_gone(&mut gone, &[1, 3, 4], false);
        assert!(!gone.contains(&4));
        still_gone(&mut gone, &[], false);
        assert!(gone.is_empty());
    }

    #[test]
    fn one_removed_notification_does_not_come_back() {
        let mut gone = HashSet::from([7]);
        still_gone(&mut gone, &[7, 8], false);
        assert!(gone.contains(&7), "held back while Windows still lists it");
        still_gone(&mut gone, &[8], false);
        assert!(gone.is_empty(), "forgotten once Windows drops it");
    }

    #[test]
    fn windows_silenced_combines_dnd_sound_and_quns_states() {
        assert!(!is_windows_silenced(false, true, true));
        assert!(is_windows_silenced(true, true, true));
        assert!(is_windows_silenced(false, false, true));
        assert!(is_windows_silenced(false, true, false));
        assert!(is_windows_silenced(true, false, false));
    }

    #[test]
    fn quiet_restore_target_falls_back_to_unrestricted() {
        assert_eq!(quiet_restore_target("Microsoft.QuietHoursProfile.PriorityOnly\n"), "Microsoft.QuietHoursProfile.PriorityOnly");
        assert_eq!(quiet_restore_target("   \r\n "), DEFAULT_PROFILE);
        assert_eq!(quiet_restore_target(""), DEFAULT_PROFILE);
    }
}
