//! Notification-area icons. Programs send them to whatever window is called `Shell_TrayWnd`;
//! this one stands in front of Explorer's, keeps a copy, and passes every message on.
use crate::image::{self, Pixels};
use crate::util::{hwnd, id, text};
use crate::Post;
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Icon {
    pub hwnd: isize,
    pub uid: u32,
    guid: u128,
    /// Window handles, list positions and tooltips can all change during a session.
    pub pin_key: String,
    pub tip: String,
    pub image: Option<std::sync::Arc<Pixels>>,
    pub hidden: bool,
    callback: u32,
    version: u32,
}

impl Icon {
    pub fn available(&self) -> bool {
        !self.hidden && !self.of_windows() && self.image.is_some()
    }

    /// Volume, network, battery and notifications, which Windows itself puts there.
    pub fn of_windows(&self) -> bool {
        (0x7820_AE73..=0x7820_AE76).contains(&(self.guid as u32))
    }

    fn matches(&self, guid: u128, hwnd: isize, uid: u32) -> bool {
        if guid != 0 {
            self.guid == guid
        } else {
            self.hwnd == hwnd && self.uid == uid
        }
    }
}

fn pin_key(r: &Request, by_guid: bool) -> String {
    if by_guid {
        return format!("guid:{:032x}", r.guid);
    }
    let h = hwnd(r.hwnd);
    if let Some(path) = crate::util::process_path(crate::wins::pid(h)) {
        return format!("app:{}:{}", crate::util::file_stem(&path).to_lowercase(), r.uid);
    }
    // A higher-integrity process may not allow a query for its executable.
    let mut name = [0u16; 256];
    let len = unsafe { GetClassNameW(h, &mut name) };
    format!("class:{}:{}", String::from_utf16_lossy(&name[..len as usize]), r.uid)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Icons(Vec<Icon>),
    /// An old-style balloon: icon owner, title, text.
    Balloon {
        hwnd: isize,
        title: String,
        body: String,
    },
}

/// One request to add, change or remove an icon, as it travels between processes.
#[derive(Debug, PartialEq)]
struct Request {
    what: u32,
    hwnd: isize,
    uid: u32,
    flags: u32,
    callback: u32,
    hicon: isize,
    tip: String,
    state: u32,
    mask: u32,
    info: String,
    version: u32,
    title: String,
    guid: u128,
}
fn parse(b: &[u8]) -> Option<Request> {
    let u = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let s = |at: usize, n: usize| b.get(at..at + n * 2).map(|x| text(&x.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())).unwrap_or_default();
    if u(0)? != 0x3475_3423 {
        return None;
    }
    const N: usize = 8;
    Some(Request {
        what: u(4)?,
        // Handles travel as 32 bits and are sign-extended.
        hwnd: u(N + 4)? as i32 as isize,
        uid: u(N + 8)?,
        flags: u(N + 12)?,
        callback: u(N + 16)?,
        hicon: u(N + 20)? as i32 as isize,
        tip: s(N + 24, 128),
        state: u(N + 280).unwrap_or(0),
        mask: u(N + 284).unwrap_or(0),
        info: s(N + 288, 256),
        version: u(N + 800).unwrap_or(0),
        title: s(N + 804, 64),
        guid: b.get(N + 936..N + 952).map_or(0, |x| u128::from_le_bytes(x.try_into().unwrap())),
    })
}

/// The icon clicked last and its place on screen.
struct Clicked {
    hwnd: isize,
    uid: u32,
    guid: u128,
    place: RECT,
}
static CLICKED: Mutex<Option<Clicked>> = Mutex::new(None);

/// A program asks where its icon is (`Shell_NotifyIconGetRect`), often to put a menu there. It asks
/// twice, for the corner and for the size. Explorer would name a place on its hidden taskbar.
/// Only the icon clicked last is known. Questions about others still go to Explorer.
fn whereabouts(b: &[u8], clicked: &Clicked) -> Option<isize> {
    let u = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    if u(0)? != 0x3475_3423 {
        return None;
    }
    let guid = u128::from_le_bytes(b.get(24..40)?.try_into().unwrap());
    let same = if guid != 0 { guid == clicked.guid } else { (u(16)? as i32 as isize, u(20)?) == (clicked.hwnd, clicked.uid) };
    let (x, y) = match u(4)? {
        1 => (clicked.place.left, clicked.place.top),
        2 => (clicked.place.right - clicked.place.left, clicked.place.bottom - clicked.place.top),
        _ => return None,
    };
    same.then_some(((y as i16 as i32) << 16 | x as u16 as i32) as isize)
}

const ADD: u32 = 0;
const MODIFY: u32 = 1;
const DELETE: u32 = 2;
const SETVERSION: u32 = 4;

fn fallback_icon(w: isize) -> Option<Pixels> {
    // Avoid synchronous WM_GETICON inside WM_COPYDATA (it can re-enter the caller's UI thread).
    let target = hwnd(w);
    let class_icon = [GCLP_HICONSM, GCLP_HICON].into_iter().find_map(|idx| {
        let raw = unsafe { GetClassLongPtrW(target, idx) };
        (raw != 0).then(|| image::from_hicon(HICON(raw as _))).flatten().map(image::trim)
    });
    if class_icon.is_some() {
        return class_icon;
    }
    let path = crate::util::process_path(window_pid(w))?;
    let (mut large, mut small) = (HICON::default(), HICON::default());
    let n = unsafe { ExtractIconExW(&HSTRING::from(&path), 0, Some(&mut large), Some(&mut small), 1) };
    let out = if n > 0 {
        let pick = if !small.is_invalid() { small } else { large };
        (!pick.is_invalid()).then(|| image::from_hicon(pick)).flatten().map(image::trim)
    } else {
        None
    };
    unsafe {
        if !small.is_invalid() {
            let _ = DestroyIcon(small);
        }
        if !large.is_invalid() {
            let _ = DestroyIcon(large);
        }
    }
    out
}

/// Apply a request. Returns whether the list changed, or `None` if there was no such icon.
/// When `adopt` is true, a `MODIFY` for an unknown icon that Explorer confirmed as alive is added.
fn apply(list: &mut Vec<Icon>, r: &Request, adopt: bool, image: impl Fn(isize) -> Option<Pixels>, fallback: impl FnOnce(isize) -> Option<Pixels>, removed: impl FnOnce(Icon)) -> Option<bool> {
    let by_guid = r.flags & NIF_GUID.0 != 0 && r.guid != 0;
    let guid = if by_guid { r.guid } else { 0 };
    let at = list.iter().position(|i| i.matches(guid, r.hwnd, r.uid));
    match r.what {
        DELETE => at.map(|i| {
            removed(list.remove(i));
            true
        }),
        SETVERSION => at.map(|i| {
            list[i].version = r.version;
            false
        }),
        ADD | MODIFY => {
            if r.what == MODIFY && at.is_none() && !adopt {
                return None;
            }
            let i = at.unwrap_or_else(|| {
                list.push(Icon { hwnd: r.hwnd, uid: r.uid, guid, pin_key: pin_key(r, by_guid), ..Default::default() });
                list.len() - 1
            });
            let before = list[i].clone();
            let o = &mut list[i];
            // A program that names its icon by GUID may leave its window out of later requests.
            // Keep the one we know, or the icon is taken for dead and removed.
            if r.hwnd != 0 {
                (o.hwnd, o.uid) = (r.hwnd, r.uid);
            }
            if r.flags & NIF_MESSAGE.0 != 0 || (o.callback == 0 && r.callback != 0) {
                o.callback = r.callback;
            }
            if r.flags & NIF_TIP.0 != 0 {
                o.tip = r.tip.clone();
            }
            if r.flags & NIF_ICON.0 != 0 || (o.image.is_none() && r.hicon != 0) {
                if let Some(p) = image(r.hicon) {
                    if o.image.as_deref() != Some(&p) {
                        o.image = Some(p.into());
                    }
                }
            }
            if o.image.is_none() && o.hwnd != 0 {
                if let Some(p) = fallback(o.hwnd) {
                    o.image = Some(p.into());
                }
            }
            if r.flags & NIF_STATE.0 != 0 && r.mask & NIS_HIDDEN.0 != 0 {
                o.hidden = r.state & NIS_HIDDEN.0 != 0;
            }
            Some(before != list[i] || at.is_none())
        }
        _ => Some(false),
    }
}

/// On TaskbarCreated some programs (e.g. Proton VPN) delete their icon before adding it
/// again. The delete can come to us and the add go to Explorer's new window.
#[derive(Default)]
struct Restart {
    bar: isize,
    wait: u8,
    removed: Vec<Removed>,
}
struct Removed {
    guid: u128,
    hwnd: isize,
    uid: u32,
    pid: u32,
}
impl Restart {
    fn remember(&mut self, i: &Icon, owner: impl Fn(isize) -> u32) {
        // A delete can precede the first tick of a restart. Ignore ordinary deletes
        // while the taskbar from the last tick is still alive.
        if !i.available() || (self.wait == 0 && owner(self.bar) != 0) {
            return;
        }
        let pid = owner(i.hwnd);
        if pid != 0 && pid != std::process::id() {
            self.removed.push(Removed { guid: i.guid, hwnd: i.hwnd, uid: i.uid, pid });
        }
    }

    /// Once the new taskbar has settled, ask only owners whose icons never came back.
    fn tick(&mut self, bar: isize, in_front: bool, icons: &[Icon], pid: impl Fn(isize) -> u32) -> Vec<isize> {
        if bar != self.bar {
            self.bar = bar;
            self.wait = 2;
            return vec![];
        }
        if self.wait == 0 {
            self.removed.clear();
            return vec![];
        }
        self.wait -= 1;
        if self.wait > 0 {
            return vec![];
        }
        let mut ask = vec![];
        for r in self.removed.drain(..) {
            if bar == 0 || !in_front || icons.iter().any(|i| i.matches(r.guid, r.hwnd, r.uid)) {
                continue;
            }
            if !ask.contains(&r.hwnd) && pid(r.hwnd) == r.pid {
                ask.push(r.hwnd);
            }
        }
        ask
    }
}

const CACHE_MAGIC: &[u8; 8] = b"WDTRAY01";
const MAX_CACHED_ICONS: usize = 256;
const MAX_ICON_DIM: u32 = 512;

#[derive(Clone, Debug, PartialEq)]
struct CachedIcon {
    hwnd: isize,
    pid: u32,
    exe: String,
    uid: u32,
    guid: u128,
    pin_key: String,
    tip: String,
    hidden: bool,
    callback: u32,
    version: u32,
    image: Option<Pixels>,
}

fn cache_path() -> std::path::PathBuf {
    crate::util::data_dir().join("tray_cache.bin")
}

fn write_str(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    let len = b.len().min(u32::MAX as usize) as u32;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&b[..len as usize]);
}

fn read_bytes<'a>(data: &'a [u8], pos: &mut usize, n: usize) -> Option<&'a [u8]> {
    let end = pos.checked_add(n)?;
    let slice = data.get(*pos..end)?;
    *pos = end;
    Some(slice)
}

fn read_u8(data: &[u8], pos: &mut usize) -> Option<u8> {
    Some(read_bytes(data, pos, 1)?[0])
}

fn read_u32(data: &[u8], pos: &mut usize) -> Option<u32> {
    Some(u32::from_le_bytes(read_bytes(data, pos, 4)?.try_into().ok()?))
}

fn read_i64(data: &[u8], pos: &mut usize) -> Option<i64> {
    Some(i64::from_le_bytes(read_bytes(data, pos, 8)?.try_into().ok()?))
}

fn read_u128(data: &[u8], pos: &mut usize) -> Option<u128> {
    Some(u128::from_le_bytes(read_bytes(data, pos, 16)?.try_into().ok()?))
}

fn read_str(data: &[u8], pos: &mut usize) -> Option<String> {
    let len = read_u32(data, pos)? as usize;
    let slice = read_bytes(data, pos, len)?;
    std::str::from_utf8(slice).ok().map(str::to_string)
}

fn encode_cache(entries: &[CachedIcon]) -> Vec<u8> {
    let count = entries.len().min(MAX_CACHED_ICONS);
    let mut out = Vec::with_capacity(12 + count * 128);
    out.extend_from_slice(CACHE_MAGIC);
    out.extend_from_slice(&(count as u32).to_le_bytes());
    for e in entries.iter().take(count) {
        out.extend_from_slice(&(e.hwnd as i64).to_le_bytes());
        out.extend_from_slice(&e.pid.to_le_bytes());
        write_str(&mut out, &e.exe);
        out.extend_from_slice(&e.uid.to_le_bytes());
        out.extend_from_slice(&e.guid.to_le_bytes());
        write_str(&mut out, &e.pin_key);
        write_str(&mut out, &e.tip);
        out.push(e.hidden as u8);
        out.extend_from_slice(&e.callback.to_le_bytes());
        out.extend_from_slice(&e.version.to_le_bytes());
        match &e.image {
            Some(img) if img.w > 0 && img.h > 0 && img.w <= MAX_ICON_DIM && img.h <= MAX_ICON_DIM && img.bgra.len() == img.w as usize * img.h as usize * 4 => {
                out.push(1);
                out.extend_from_slice(&img.w.to_le_bytes());
                out.extend_from_slice(&img.h.to_le_bytes());
                out.extend_from_slice(&img.bgra);
            }
            _ => out.push(0),
        }
    }
    out
}

fn decode_cache(bytes: &[u8]) -> Option<Vec<CachedIcon>> {
    let mut pos = 0usize;
    let magic = read_bytes(bytes, &mut pos, CACHE_MAGIC.len())?;
    if magic != CACHE_MAGIC {
        return None;
    }
    let count = read_u32(bytes, &mut pos)? as usize;
    if count > MAX_CACHED_ICONS {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let hwnd = read_i64(bytes, &mut pos)? as isize;
        let pid = read_u32(bytes, &mut pos)?;
        let exe = read_str(bytes, &mut pos)?;
        let uid = read_u32(bytes, &mut pos)?;
        let guid = read_u128(bytes, &mut pos)?;
        let pin_key = read_str(bytes, &mut pos)?;
        let tip = read_str(bytes, &mut pos)?;
        let hidden = read_u8(bytes, &mut pos)? != 0;
        let callback = read_u32(bytes, &mut pos)?;
        let version = read_u32(bytes, &mut pos)?;
        let has_image = read_u8(bytes, &mut pos)?;
        let image = match has_image {
            0 => None,
            1 => {
                let w = read_u32(bytes, &mut pos)?;
                let h = read_u32(bytes, &mut pos)?;
                if w == 0 || h == 0 || w > MAX_ICON_DIM || h > MAX_ICON_DIM {
                    return None;
                }
                let byte_len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
                let bgra = read_bytes(bytes, &mut pos, byte_len)?.to_vec();
                Some(Pixels { w, h, bgra })
            }
            _ => return None,
        };
        out.push(CachedIcon { hwnd, pid, exe, uid, guid, pin_key, tip, hidden, callback, version, image });
    }
    Some(out)
}

fn restore_cached(
    entries: Vec<CachedIcon>,
    self_pid: u32,
    is_window: impl Fn(isize) -> bool,
    pid_of: impl Fn(isize) -> u32,
    exe_of: impl Fn(u32) -> Option<String>,
    fallback: impl Fn(isize) -> Option<Pixels>,
) -> Vec<Icon> {
    let mut out: Vec<Icon> = Vec::new();
    for e in entries {
        if e.hwnd == 0 || e.pid == 0 || e.pid == self_pid {
            continue;
        }
        if !is_window(e.hwnd) || pid_of(e.hwnd) != e.pid {
            continue;
        }
        if !e.exe.is_empty() {
            if let Some(cur_exe) = exe_of(e.pid) {
                if !cur_exe.eq_ignore_ascii_case(&e.exe) {
                    continue;
                }
            }
        }
        let icon = Icon {
            hwnd: e.hwnd,
            uid: e.uid,
            guid: e.guid,
            pin_key: e.pin_key,
            tip: e.tip,
            image: e.image.or_else(|| fallback(e.hwnd)).map(Into::into),
            hidden: e.hidden,
            callback: e.callback,
            version: e.version,
        };
        if icon.of_windows() {
            continue;
        }
        if out.iter().any(|existing| existing.matches(icon.guid, icon.hwnd, icon.uid)) {
            continue;
        }
        out.push(icon);
    }
    out
}

fn save_cache(icons: &[Icon]) {
    let self_pid = std::process::id();
    let entries: Vec<CachedIcon> = icons
        .iter()
        .filter(|i| !i.of_windows() && i.hwnd != 0)
        .filter_map(|i| {
            let pid = window_pid(i.hwnd);
            if pid == 0 || pid == self_pid {
                return None;
            }
            let exe = crate::util::process_path(pid).unwrap_or_default();
            Some(CachedIcon {
                hwnd: i.hwnd,
                pid,
                exe,
                uid: i.uid,
                guid: i.guid,
                pin_key: i.pin_key.clone(),
                tip: i.tip.clone(),
                hidden: i.hidden,
                callback: i.callback,
                version: i.version,
                image: i.image.as_deref().cloned(),
            })
        })
        .collect();
    let bytes = encode_cache(&entries);
    let _ = smooth_core::store::write_atomic(&cache_path(), &bytes);
}

fn load_cache() -> Vec<Icon> {
    let Ok(bytes) = std::fs::read(cache_path()) else { return vec![] };
    let Some(entries) = decode_cache(&bytes) else { return vec![] };
    restore_cached(entries, std::process::id(), |h| unsafe { IsWindow(Some(hwnd(h))).as_bool() }, window_pid, crate::util::process_path, fallback_icon)
}

struct Host {
    icons: Vec<Icon>,
    post: Post<Event>,
    explorer_hwnd: isize,
    restart: Restart,
    dirty: bool,
}
thread_local!(static HOST: RefCell<Option<Host>> = const { RefCell::new(None) });
static WINDOW: AtomicIsize = AtomicIsize::new(0);

fn explorer() -> Option<HWND> {
    crate::taskbar::explorer_bars().into_iter().next()
}
/// Explorer sends this to whichever window is called `Shell_TrayWnd` while it starts its taskbar.
/// Forwarded with `SendMessage`, Explorer runs the startup inside our synchronous send and
/// aborts; posted, Explorer handles it in its own loop, as it expects.
const START_TASKBAR: u32 = 0x574;
fn forward(m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(h) = explorer() else { return LRESULT(0) };
    if m == START_TASKBAR {
        let _ = unsafe { PostMessageW(Some(h), m, w, l) };
        return LRESULT(0);
    }
    let mut out = 0usize;
    unsafe {
        SendMessageTimeoutW(h, m, w, l, SMTO_ABORTIFHUNG | SMTO_NOTIMEOUTIFNOTHUNG, 1500, Some(&mut out));
    }
    LRESULT(out as isize)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarDataV2 {
    size: u32,
    hwnd: u32,
    callback: u32,
    edge: u32,
    rect: RECT,
    param: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarMsg {
    data: AppBarDataV2,
    message: u32,
    _pad0: u32,
    shared: i64,
    source_pid: u32,
    _pad1: u32,
}

type FarProc = unsafe extern "system" fn() -> isize;
type ShAllocSharedFn = unsafe extern "system" fn(*const c_void, u32, u32) -> *mut c_void;
type ShLockSharedFn = unsafe extern "system" fn(*mut c_void, u32) -> *mut c_void;
type ShUnlockSharedFn = unsafe extern "system" fn(*mut c_void) -> BOOL;
type ShFreeSharedFn = unsafe extern "system" fn(*mut c_void, u32) -> BOOL;

struct ShShared {
    alloc: ShAllocSharedFn,
    lock: ShLockSharedFn,
    unlock: ShUnlockSharedFn,
    free: ShFreeSharedFn,
}

fn sh_shared() -> Option<&'static ShShared> {
    static API: OnceLock<Option<ShShared>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let m = LoadLibraryExW(w!("shlwapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let alloc = std::mem::transmute::<FarProc, ShAllocSharedFn>(GetProcAddress(m, s!("SHAllocShared"))?);
        let lock = std::mem::transmute::<FarProc, ShLockSharedFn>(GetProcAddress(m, s!("SHLockShared"))?);
        let unlock = std::mem::transmute::<FarProc, ShUnlockSharedFn>(GetProcAddress(m, s!("SHUnlockShared"))?);
        let free = std::mem::transmute::<FarProc, ShFreeSharedFn>(GetProcAddress(m, s!("SHFreeShared"))?);
        Some(ShShared { alloc, lock, unlock, free })
    })
    .as_ref()
}

fn appbar_needs_remarshal(cb_data: u32, msg: &AppBarMsg) -> bool {
    cb_data as usize == size_of::<AppBarMsg>() && msg.data.size as usize == size_of::<AppBarDataV2>() && msg.shared != 0 && msg.source_pid != 0
}

/// `SHAppBarMessage` allocates its shared `APPBARDATA` block for whichever process owns the
/// topmost `Shell_TrayWnd` (us). Re-allocate it for Explorer's process before forwarding so
/// in-process, elevated, and third-party AppBar calls (`ABM_QUERYPOS`, `ABM_SETPOS`, etc.) all
/// succeed and receive Explorer's updated rectangle back.
unsafe fn forward_appbar(w: WPARAM, c: &COPYDATASTRUCT) -> LRESULT {
    let raw = || forward(WM_COPYDATA, w, LPARAM(c as *const _ as isize));
    if c.lpData.is_null() || c.cbData as usize != size_of::<AppBarMsg>() {
        return raw();
    }
    let mut msg = unsafe { std::ptr::read_unaligned(c.lpData as *const AppBarMsg) };
    if !appbar_needs_remarshal(c.cbData, &msg) {
        return raw();
    }
    let (Some(eh), Some(sh)) = (explorer(), sh_shared()) else {
        return raw();
    };
    let mut explorer_pid = 0u32;
    unsafe { GetWindowThreadProcessId(eh, Some(&mut explorer_pid)) };
    if explorer_pid == 0 {
        return raw();
    }
    let old = unsafe { (sh.lock)(msg.shared as *mut c_void, msg.source_pid) };
    if old.is_null() {
        return raw();
    }
    let new_h = unsafe { (sh.alloc)(old, size_of::<AppBarDataV2>() as u32, explorer_pid) };
    if new_h.is_null() {
        unsafe {
            let _ = (sh.unlock)(old);
        }
        return raw();
    }
    msg.shared = new_h as isize as i64;
    msg.source_pid = explorer_pid;
    let fwd = COPYDATASTRUCT { dwData: c.dwData, cbData: size_of::<AppBarMsg>() as u32, lpData: &mut msg as *mut _ as *mut c_void };
    let mut out = 0usize;
    let sent = unsafe { SendMessageTimeoutW(eh, WM_COPYDATA, w, LPARAM(&fwd as *const _ as isize), SMTO_ABORTIFHUNG | SMTO_NOTIMEOUTIFNOTHUNG, 1500, Some(&mut out)) };
    if sent.0 != 0 {
        let back = unsafe { (sh.lock)(new_h, explorer_pid) };
        if !back.is_null() {
            unsafe {
                std::ptr::copy_nonoverlapping(back as *const u8, old as *mut u8, size_of::<AppBarDataV2>());
                let _ = (sh.unlock)(back);
            }
        }
    }
    unsafe {
        let _ = (sh.free)(new_h, explorer_pid);
        let _ = (sh.unlock)(old);
    }
    LRESULT(out as isize)
}

/// Programs look on the first taskbar for the window that keeps the list of tasks. Without it `ITaskbarList` refuses to
/// work at all, which some programs do not survive. Explorer still has one, and a new one whenever it starts again.
unsafe fn lend_tasks(h: HWND) -> isize {
    const NAME: PCWSTR = w!("TaskbandHWND");
    unsafe {
        let bar = explorer();
        let real = bar.map(|e| GetPropW(e, NAME)).unwrap_or_default();
        if real != GetPropW(h, NAME) {
            let _ = if real.is_invalid() { RemovePropW(h, NAME).map(|_| ()) } else { SetPropW(h, NAME, Some(real)) };
        }
        bar.map_or(0, id)
    }
}

const RAISE: usize = 1;

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_COPYDATA => {
                let c = &*(l.0 as *const COPYDATASTRUCT);
                if c.dwData == 3 && !c.lpData.is_null() {
                    let bytes = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                    if let Some(at) = CLICKED.lock().unwrap().as_ref().and_then(|i| whereabouts(bytes, i)) {
                        return LRESULT(at);
                    }
                }
                let through = if c.dwData == 0 { forward_appbar(w, c) } else { forward(m, w, l) };
                if c.dwData != 1 || c.lpData.is_null() {
                    return through;
                }
                let bytes = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                let Some(r) = parse(bytes) else { return through };
                let mut ok = through;
                let mut events = vec![];
                let adopt = through != LRESULT(0) && r.hwnd != 0 && IsWindow(Some(hwnd(r.hwnd))).as_bool();
                HOST.with_borrow_mut(|host| {
                    let Some(host) = host else { return };
                    match apply(&mut host.icons, &r, adopt, |i| image::from_hicon(HICON(i as _)), fallback_icon, |i| host.restart.remember(&i, window_pid)) {
                        Some(changed) => {
                            ok = LRESULT(1);
                            if changed {
                                host.dirty = true;
                                events.push((host.post.clone(), Event::Icons(host.icons.clone())));
                            }
                        }
                        None => ok = through,
                    }
                    if r.what <= MODIFY && r.flags & NIF_INFO.0 != 0 && !r.info.is_empty() {
                        events.push((host.post.clone(), Event::Balloon { hwnd: r.hwnd, title: r.title.clone(), body: r.info.clone() }));
                    }
                });
                for (p, e) in events {
                    p(e);
                }
                ok
            }
            WM_TIMER => {
                let bar = lend_tasks(h);
                // Explorer raises its own window now and then; whoever is in front gets the icons.
                let mut first = FindWindowW(w!("Shell_TrayWnd"), None).ok();
                if first.is_some_and(|f| f != h) {
                    let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                    first = FindWindowW(w!("Shell_TrayWnd"), None).ok();
                }
                let mut rebroadcast = false;
                let mut known_hwnds = vec![];
                let mut ask = vec![];
                let mut snapshot = None;
                let dead = HOST.with_borrow_mut(|host| {
                    let host = host.as_mut()?;
                    let cur = explorer().map_or(0, id);
                    if cur != 0 && cur != host.explorer_hwnd && first == Some(h) {
                        host.explorer_hwnd = cur;
                        rebroadcast = true;
                    }
                    let n = host.icons.len();
                    host.icons.retain(|i| IsWindow(Some(hwnd(i.hwnd))).as_bool());
                    if rebroadcast {
                        known_hwnds = host.icons.iter().map(|i| i.hwnd).collect();
                    }
                    let dropped = n != host.icons.len();
                    if dropped {
                        host.dirty = true;
                    }
                    if host.dirty {
                        host.dirty = false;
                        snapshot = Some(host.icons.clone());
                    }
                    ask = host.restart.tick(bar, first == Some(h), &host.icons, window_pid);
                    dropped.then(|| (host.post.clone(), host.icons.clone()))
                });
                if let Some(icons) = snapshot {
                    save_cache(&icons);
                }
                if rebroadcast {
                    broadcast_taskbar_created_local(&known_hwnds);
                    let _ = crate::keys::broadcast_taskbar_created();
                }
                if let Some((p, i)) = dead {
                    p(Event::Icons(i));
                }
                for owner in ask {
                    let _ = PostMessageW(Some(hwnd(owner)), RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(h);
                LRESULT(0)
            }
            WM_DESTROY => {
                let snapshot = HOST.with_borrow(|host| host.as_ref().map(|h| h.icons.clone()));
                if let Some(icons) = snapshot {
                    save_cache(&icons);
                }
                let _ = RemovePropW(h, w!("TaskbandHWND"));
                PostQuitMessage(0);
                LRESULT(0)
            }
            // Everything else that programs ask of the taskbar goes to the real one.
            _ if m >= WM_USER => forward(m, w, l),
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

fn should_post_taskbar_created(h: isize, pid: u32, self_pid: u32, self_elevated: bool, target_elevated: bool, skip_hwnds: &[isize]) -> bool {
    pid != 0 && pid != self_pid && !skip_hwnds.contains(&h) && (self_elevated || !target_elevated)
}

/// Queue `TaskbarCreated` via `PostMessageW` (non-reentrant) instead of `SendNotifyMessageW(HWND_BROADCAST)`
/// so Rust GUI/tray apps cannot deadlock inside `WndProc`, and skip elevated windows when not elevated
/// (handled separately by the elevated helper) as well as HWNDs already restored from cache.
fn broadcast_taskbar_created_local(skip_hwnds: &[isize]) {
    unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    if msg == 0 {
        return;
    }
    let mut windows: Vec<HWND> = Vec::with_capacity(256);
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut windows as *mut _ as isize));
    }
    let self_pid = std::process::id();
    let self_elevated = crate::wins::elevated(self_pid);
    let mut elevated_cache = std::collections::HashMap::<u32, bool>::new();
    for w in windows {
        let h = id(w);
        let pid = window_pid(h);
        if pid == 0 || pid == self_pid || skip_hwnds.contains(&h) {
            continue;
        }
        let target_elevated = *elevated_cache.entry(pid).or_insert_with(|| crate::wins::elevated(pid));
        if should_post_taskbar_created(h, pid, self_pid, self_elevated, target_elevated, skip_hwnds) {
            let _ = unsafe { PostMessageW(Some(w), msg, WPARAM(0), LPARAM(0)) };
        }
    }
}

/// Whether our `Shell_TrayWnd` host is currently running.
pub fn active() -> bool {
    WINDOW.load(Relaxed) != 0
}

/// Start collecting icons. Programs are asked to send theirs again.
pub fn start(post: Post<Event>) {
    if WINDOW.load(Relaxed) != 0 {
        return;
    }
    crate::util::thread("tray", move || unsafe {
        let Ok(hi) = GetModuleHandleW(None) else { return };
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() };
        RegisterClassW(&wc);
        let restored = load_cache();
        let known_hwnds: Vec<isize> = restored.iter().map(|i| i.hwnd).collect();
        HOST.set(Some(Host { icons: restored.clone(), post: post.clone(), explorer_hwnd: explorer().map_or(0, id), restart: Restart::default(), dirty: false }));
        if !restored.is_empty() {
            post(Event::Icons(restored));
        }
        let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None) else { return };
        // Programs look for the notification area inside.
        let _ = CreateWindowExW(Default::default(), w!("Static"), None, WS_CHILD, 0, 0, 0, 0, Some(h), None, Some(hi.into()), None);
        // Programs running as administrator are allowed to talk to us, and so are the ones below.
        let _ = ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, None);
        let bar = lend_tasks(h);
        HOST.with_borrow_mut(|host| {
            if let Some(host) = host {
                host.restart.bar = bar;
            }
        });
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        WINDOW.store(id(h), Relaxed);
        SetTimer(Some(h), RAISE, 2000, None);
        broadcast_taskbar_created_local(&known_hwnds);
        let _ = crate::keys::broadcast_taskbar_created();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
        WINDOW.store(0, Relaxed);
        let _ = UnregisterClassW(w!("Shell_TrayWnd"), Some(hi.into()));
    });
}
pub fn stop() {
    let h = WINDOW.load(Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        for _ in 0..100 {
            if WINDOW.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    Left,
    /// The second click; the first was already sent.
    Double,
    Right,
    Middle,
}

/// Tell the icon's owner it was clicked at a point on screen. `place`: where the icon itself is.
pub fn click(i: &Icon, c: Click, x: i32, y: i32, place: RECT) {
    unsafe {
        if i.callback == 0 || !IsWindow(Some(hwnd(i.hwnd))).as_bool() {
            return;
        }
        *CLICKED.lock().unwrap() = Some(Clicked { hwnd: i.hwnd, uid: i.uid, guid: i.guid, place });
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd(i.hwnd), Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        let modern = i.version >= 4;
        let send = |msg: u32| {
            let (w, l) = if modern { (((y as u16 as usize) << 16) | x as u16 as usize, ((i.uid << 16) | msg) as isize) } else { (i.uid as usize, msg as isize) };
            if SendNotifyMessageW(hwnd(i.hwnd), i.callback, WPARAM(w), LPARAM(l)).is_err() {
                let _ = crate::keys::tray_notify(i.hwnd, i.callback, w, l);
            }
        };
        send(WM_MOUSEMOVE);
        match c {
            Click::Left => {
                send(WM_LBUTTONDOWN);
                send(WM_LBUTTONUP);
                if i.version >= 3 {
                    send(NIN_SELECT);
                }
            }
            Click::Double => {
                send(WM_LBUTTONDBLCLK);
                send(WM_LBUTTONUP);
            }
            Click::Right => {
                send(WM_RBUTTONDOWN);
                send(WM_RBUTTONUP);
                if i.version >= 3 {
                    send(WM_CONTEXTMENU);
                }
            }
            Click::Middle => {
                send(WM_MBUTTONDOWN);
                send(WM_MBUTTONUP);
            }
        }
    }
}
fn window_pid(w: isize) -> u32 {
    crate::wins::pid(hwnd(w))
}
pub fn owner_pid(i: &Icon) -> u32 {
    window_pid(i.hwnd)
}
pub fn double_click_time() -> std::time::Duration {
    std::time::Duration::from_millis(unsafe { GetDoubleClickTime() } as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wire(what: u32, uid: u32, flags: u32, tip: &str) -> Vec<u8> {
        let mut b = vec![0u8; 8 + 956];
        let mut put = |at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(0, 0x3475_3423);
        put(4, what);
        put(8 + 4, 0xFFFF_FF00);
        put(8 + 8, uid);
        put(8 + 12, flags);
        put(8 + 16, 1234);
        for (i, u) in tip.encode_utf16().enumerate() {
            b[8 + 24 + i * 2..][..2].copy_from_slice(&u.to_le_bytes());
        }
        b
    }
    #[test]
    fn life_of_an_icon() {
        let mut l = vec![];
        let go = |l: &mut Vec<Icon>, b: Vec<u8>| apply(l, &parse(&b).unwrap(), false, |_| None, |_| None, drop);
        assert_eq!(go(&mut l, wire(MODIFY, 7, 5, "x")), None, "changing an unknown icon fails");
        assert_eq!(go(&mut l, wire(ADD, 7, 5, "Zażółć")), Some(true));
        assert_eq!((l[0].tip.as_str(), l[0].hwnd, l[0].callback), ("Zażółć", -256, 1234));
        assert_eq!(go(&mut l, wire(MODIFY, 7, 4, "Zażółć")), Some(false), "same tip, nothing to redraw");
        assert_eq!(go(&mut l, wire(DELETE, 7, 0, "")), Some(true));
        assert!(l.is_empty());
    }
    #[test]
    fn adopts_existing_icon_on_modify_when_explorer_confirms_with_fallback_icon() {
        let mut l = vec![];
        let px = Pixels { w: 1, h: 1, bgra: vec![255; 4] };
        let modify = parse(&wire(MODIFY, 1, NIF_TIP.0, "Taskbar Hero AFK")).unwrap();
        assert_eq!(apply(&mut l, &modify, false, |_| None, |_| Some(px.clone()), drop), None);
        assert!(l.is_empty());
        assert_eq!(apply(&mut l, &modify, true, |_| None, |_| Some(px), drop), Some(true));
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].tip, "Taskbar Hero AFK");
        assert_eq!(l[0].callback, 1234);
        assert!(l[0].available());
    }
    #[test]
    fn add_falls_back_to_process_icon_when_hicon_fails() {
        let mut l = vec![];
        let px = Pixels { w: 1, h: 1, bgra: vec![255; 4] };
        let add = parse(&wire(ADD, 1, NIF_MESSAGE.0 | NIF_ICON.0 | NIF_TIP.0, "Elevated App")).unwrap();
        assert_eq!(apply(&mut l, &add, false, |_| None, |_| Some(px), drop), Some(true));
        assert_eq!(l.len(), 1);
        assert!(l[0].available());
    }
    /// As Proton VPN does it: the window comes with the icon and is left out afterwards.
    #[test]
    fn an_icon_named_by_guid_keeps_its_window() {
        let named = |what: u32, window: u32, state: u32| {
            let mut b = wire(what, 0, NIF_GUID.0 | NIF_STATE.0, "");
            let mut put = |at: usize, v: u32| b[8 + at..][..4].copy_from_slice(&v.to_le_bytes());
            put(4, window);
            put(280, state);
            put(284, NIS_HIDDEN.0);
            put(936, 0x5048_7227);
            b
        };
        let mut l = vec![];
        let go = |l: &mut Vec<Icon>, b: Vec<u8>| apply(l, &parse(&b).unwrap(), false, |_| None, |_| None, drop);
        assert_eq!(go(&mut l, named(ADD, 67296, NIS_HIDDEN.0)), Some(true));
        let key = l[0].pin_key.clone();
        assert_eq!(go(&mut l, named(MODIFY, 0, 0)), Some(true), "it comes out of hiding");
        assert_eq!((l.len(), l[0].hwnd, l[0].hidden), (1, 67296, false));
        go(&mut l, named(DELETE, 67296, 0));
        go(&mut l, named(ADD, 72951, 0));
        assert_eq!(l[0].pin_key, key);
    }
    #[test]
    fn ask_once_for_an_icon_that_went_to_explorer() {
        let mut restart = Restart { bar: 10, ..Default::default() };
        let owner = |h| if h == 42 { 7 } else { 0 };
        let icon = Icon { hwnd: 42, guid: 123, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() };
        let mut list = vec![icon.clone()];
        let mut delete = parse(&wire(DELETE, 0, NIF_GUID.0, "")).unwrap();
        delete.hwnd = 0;
        delete.guid = 123;
        // The old bar is gone, but we haven't had a timer tick yet.
        assert_eq!(apply(&mut list, &delete, false, |_| None, |_| None, |i| restart.remember(&i, owner)), Some(true));
        assert!(list.is_empty());
        assert_eq!(restart.removed.len(), 1);
        assert!(restart.tick(0, true, &list, owner).is_empty());
        assert!(restart.tick(0, true, &list, owner).is_empty());
        assert!(restart.tick(11, false, &list, owner).is_empty());
        restart.remember(&Icon { guid: 456, ..icon }, owner);
        assert!(restart.tick(12, false, &list, owner).is_empty());
        assert!(restart.tick(12, true, &list, owner).is_empty());
        assert_eq!(restart.tick(12, true, &list, owner), [42], "one message even for two icons");
        assert!(restart.tick(12, true, &list, owner).is_empty());
    }
    #[test]
    fn skip_normal_deletes_returned_icons_and_reused_windows() {
        let mut restart = Restart { bar: 10, ..Default::default() };
        let icon = Icon { hwnd: 42, guid: 123, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() };
        restart.remember(&icon, |_| 7);
        assert!(restart.removed.is_empty(), "old taskbar still alive");
        let owner = |h| if h == 10 { 0 } else { 7 };
        restart.remember(&icon, owner);
        restart.remember(&Icon { hwnd: 43, guid: 0, ..icon.clone() }, owner);
        assert_eq!(restart.removed.len(), 2);
        let list = [Icon { hwnd: 44, ..icon }];
        for _ in 0..3 {
            assert!(restart.tick(11, true, &list, |h| if h == 43 { 8 } else { 7 }).is_empty());
        }
        assert!(restart.removed.is_empty());
    }
    #[test]
    fn a_program_learns_where_its_icon_was_clicked() {
        let ask = |what: u32, window: u32, uid: u32, guid: u128| {
            let mut b: Vec<u8> = [0x3475_3423, what, 40, 0, window, uid].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
            b.extend(guid.to_le_bytes());
            b
        };
        // On a screen to the left of the main one.
        let mut i = Clicked { hwnd: -256, uid: 7, guid: 0, place: RECT { left: -300, top: 1030, right: -268, bottom: 1062 } };
        let pair = |v: Option<isize>| v.map(|v| (v as i16, (v >> 16) as i16));
        assert_eq!(pair(whereabouts(&ask(1, 0xFFFF_FF00, 7, 0), &i)), Some((-300, 1030)));
        assert_eq!(pair(whereabouts(&ask(2, 0xFFFF_FF00, 7, 0), &i)), Some((32, 32)), "the size and not the other corner");
        assert_eq!(whereabouts(&ask(1, 0xFFFF_FF00, 8, 0), &i), None, "another icon");
        assert_eq!(whereabouts(&ask(1, 0, 0, 5), &i), None);
        i.guid = 5;
        assert_eq!(pair(whereabouts(&ask(1, 0, 0, 5), &i)), Some((-300, 1030)));
        assert_eq!(whereabouts(&ask(1, 0, 0, 5)[..30], &i), None);
        assert_eq!(whereabouts(&[], &i), None);
    }
    #[test]
    fn rubbish_is_refused() {
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(&[1; 40]), None);
        assert!(parse(&wire(ADD, 1, 0, "a")[..40]).is_some_and(|r| r.tip.is_empty()));
    }
    #[test]
    fn duplicate_add_on_taskbar_created_updates_without_duplicating() {
        let mut l = vec![];
        let go = |l: &mut Vec<Icon>, b: Vec<u8>| apply(l, &parse(&b).unwrap(), false, |_| None, |_| None, drop);
        assert_eq!(go(&mut l, wire(ADD, 1, NIF_MESSAGE.0 | NIF_TIP.0, "AutoClicker")), Some(true));
        assert_eq!(l.len(), 1);
        assert_eq!(go(&mut l, wire(ADD, 1, NIF_MESSAGE.0 | NIF_TIP.0, "AutoClicker v2")), Some(true));
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].tip, "AutoClicker v2");
        assert_eq!(go(&mut l, wire(ADD, 1, NIF_MESSAGE.0 | NIF_TIP.0, "AutoClicker v2")), Some(false));
        assert_eq!(l.len(), 1);
    }
    #[test]
    fn appbar_wire_layout_matches_windows() {
        assert_eq!(size_of::<AppBarDataV2>(), 40);
        assert_eq!(size_of::<AppBarMsg>(), 64);
        assert_eq!(std::mem::offset_of!(AppBarDataV2, rect), 16);
        assert_eq!(std::mem::offset_of!(AppBarMsg, message), 40);
        assert_eq!(std::mem::offset_of!(AppBarMsg, shared), 48);
        assert_eq!(std::mem::offset_of!(AppBarMsg, source_pid), 56);
        let mut msg =
            AppBarMsg { data: AppBarDataV2 { size: 40, hwnd: 1, callback: 0, edge: 3, rect: RECT::default(), param: 0 }, message: ABM_SETPOS, _pad0: 0, shared: 0x1234, source_pid: 42, _pad1: 0 };
        assert!(appbar_needs_remarshal(64, &msg));
        assert!(!appbar_needs_remarshal(32, &msg));
        msg.shared = 0;
        assert!(!appbar_needs_remarshal(64, &msg));
        msg.shared = 0x1234;
        msg.data.size = 48;
        assert!(!appbar_needs_remarshal(64, &msg));
    }
    #[test]
    fn tray_cache_round_trips_and_rejects_corrupt_data() {
        let px = Pixels { w: 2, h: 1, bgra: vec![1, 2, 3, 255, 4, 5, 6, 128] };
        let entries = vec![
            CachedIcon {
                hwnd: 0x1234,
                pid: 4242,
                exe: r"C:\Apps\ctdozlite.exe".into(),
                uid: 7,
                guid: 0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10,
                pin_key: "guid:0102030405060708090a0b0c0d0e0f10".into(),
                tip: "ctdozlite — Đang chạy".into(),
                hidden: false,
                callback: 0x8001,
                version: 4,
                image: Some(px),
            },
            CachedIcon {
                hwnd: 0x5678,
                pid: 9001,
                exe: String::new(),
                uid: 2,
                guid: 0,
                pin_key: "class:Tray:2".into(),
                tip: "Elevated".into(),
                hidden: true,
                callback: 0x8002,
                version: 0,
                image: None,
            },
        ];
        let encoded = encode_cache(&entries);
        assert_eq!(decode_cache(&encoded), Some(entries));
        assert_eq!(decode_cache(b"BADMAGIC"), None);
        assert_eq!(decode_cache(&encoded[..encoded.len() - 3]), None);
    }
    #[test]
    fn restore_cached_validates_owners_and_deduplicates_with_nim_add() {
        let px = Pixels { w: 1, h: 1, bgra: vec![9, 9, 9, 255] };
        let make = |hwnd: isize, pid: u32, exe: &str, uid: u32, guid: u128, img: Option<Pixels>| CachedIcon {
            hwnd,
            pid,
            exe: exe.into(),
            uid,
            guid,
            pin_key: format!("k:{uid}"),
            tip: format!("tip:{uid}"),
            hidden: false,
            callback: 1234,
            version: 4,
            image: img,
        };
        let entries = vec![
            make(100, 10, r"C:\Apps\ctdozlite.exe", 1, 0, Some(px.clone())), // valid
            make(100, 10, r"C:\Apps\ctdozlite.exe", 1, 0, Some(px.clone())), // duplicate
            make(101, 20, r"C:\Apps\old.exe", 2, 0, Some(px.clone())),       // dead window
            make(102, 30, r"C:\Apps\reused.exe", 3, 0, Some(px.clone())),    // pid mismatch
            make(103, 99, r"C:\Apps\self.exe", 4, 0, Some(px.clone())),      // self pid
            make(104, 40, r"C:\Apps\a.exe", 5, 0, Some(px.clone())),         // exe mismatch
            make(105, 50, r"C:\Apps\elevated.exe", 6, 0, None),              // elevated (exe_of == None), uses fallback
        ];
        let mut restored = restore_cached(
            entries,
            99,
            |h| h != 101,
            |h| match h {
                100 => 10,
                102 => 31,
                103 => 99,
                104 => 40,
                105 => 50,
                _ => 0,
            },
            |p| match p {
                10 => Some(r"c:\apps\ctdozlite.exe".into()),
                40 => Some(r"C:\Apps\b.exe".into()),
                _ => None,
            },
            |_| Some(px.clone()),
        );
        assert_eq!(restored.len(), 2);
        assert_eq!(restored[0].hwnd, 100);
        assert_eq!(restored[1].hwnd, 105);
        assert!(restored[1].image.is_some());

        // Subsequent NIM_ADD for the restored icon updates in place instead of duplicating.
        let mut b = wire(ADD, 1, NIF_MESSAGE.0 | NIF_TIP.0, "ctdozlite updated");
        b[8 + 4..16].copy_from_slice(&100u32.to_le_bytes());
        assert_eq!(apply(&mut restored, &parse(&b).unwrap(), false, |_| None, |_| None, drop), Some(true));
        assert_eq!(restored.len(), 2);
        assert_eq!(restored[0].tip, "ctdozlite updated");
    }
    #[test]
    fn taskbar_created_filter_skips_cached_self_and_elevated_when_unelevated() {
        let skip = [100isize, 200];
        assert!(!should_post_taskbar_created(300, 0, 99, false, false, &skip), "zero pid");
        assert!(!should_post_taskbar_created(300, 99, 99, false, false, &skip), "self pid");
        assert!(!should_post_taskbar_created(100, 42, 99, false, false, &skip), "already cached");
        assert!(!should_post_taskbar_created(300, 50, 99, false, true, &skip), "elevated target from medium main");
        assert!(should_post_taskbar_created(300, 50, 99, true, true, &skip), "elevated target from elevated process");
        assert!(should_post_taskbar_created(300, 42, 99, false, false, &skip), "normal unknown app");
    }
}
