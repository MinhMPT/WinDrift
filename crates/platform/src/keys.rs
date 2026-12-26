//! The keys the shell answers instead of Windows. The hook has a thread to itself: whatever the
//! rest of the program does, typing stays immediate.
use crate::key_hook::{self, Bridge, MainToHelper};
use crate::Post;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use windows::Win32::Foundation::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    /// The Windows key on its own.
    Win,
    /// Win+1…9, counted from 0; with Shift: a new window.
    App(usize, bool),
    Quick,
    Tray,
    Search,
    /// Win+X: Windows power user menu.
    WinX,
    /// Win+V: what was copied.
    Clips,
    /// Alt+Tab pressed; true goes backwards.
    Switch(bool),
    /// Alt released: go to the chosen window.
    SwitchDone,
    /// Clicked outside the switcher overlay: cancel without switching windows.
    SwitchCancel,
    /// A key pressed while the switcher is open.
    SwitchKey(u16),
    VolumeUp,
    VolumeDown,
    Mute,
}

pub static WIN: AtomicBool = AtomicBool::new(false);
pub static ALT_TAB: AtomicBool = AtomicBool::new(false);
pub static VOLUME: AtomicBool = AtomicBool::new(false);
pub static CLIPS: AtomicBool = AtomicBool::new(false);
/// Set by the shell while the window switcher is open.
pub static SWITCHING: AtomicBool = AtomicBool::new(false);
static SWITCHER_OPEN: AtomicBool = AtomicBool::new(false);
static SWITCHER_RECT: [AtomicI32; 4] = [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];
static THREAD: AtomicU32 = AtomicU32::new(0);
static WANT_ACTIVE: AtomicBool = AtomicBool::new(false);
static HELPER_ELEVATED: AtomicBool = AtomicBool::new(false);
static UAC_DECLINED: AtomicBool = AtomicBool::new(false);
static RETRY_USED: AtomicBool = AtomicBool::new(false);

const WM_SET_HOOKS: u32 = WM_APP + 10;
const WM_REFRESH_HOOKS: u32 = WM_APP + 11;

struct HelperState {
    bridge: Bridge,
    post: Post<Key>,
    status: Option<Post<bool>>,
}
fn bridge_slot() -> &'static Mutex<Option<HelperState>> {
    static SLOT: OnceLock<Mutex<Option<HelperState>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}
fn current_flags(active: bool) -> MainToHelper {
    MainToHelper::SetFlags {
        active,
        win: WIN.load(Relaxed),
        alt_tab: ALT_TAB.load(Relaxed),
        volume: VOLUME.load(Relaxed),
        clips: CLIPS.load(Relaxed),
    }
}
fn sync_switching_from_key(k: Key) {
    match k {
        Key::Switch(_) => SWITCHING.store(true, Relaxed),
        Key::SwitchDone | Key::SwitchCancel => {
            SWITCHING.store(false, Relaxed);
            SWITCHER_OPEN.store(false, Relaxed);
        }
        _ => {}
    }
}
fn send_helper(msg: MainToHelper) -> bool {
    if !HELPER_ELEVATED.load(Relaxed) {
        return false;
    }
    bridge_slot().lock().ok().and_then(|g| g.as_ref().map(|h| h.bridge.send(msg))).unwrap_or(false)
}
/// Update the enabled shortcut flags locally and sync them to the elevated helper if active.
pub fn configure(win: bool, alt_tab: bool, volume: bool, clips: bool) {
    WIN.store(win, Relaxed);
    ALT_TAB.store(alt_tab, Relaxed);
    VOLUME.store(volume, Relaxed);
    CLIPS.store(clips, Relaxed);
    send_helper(current_flags(WANT_ACTIVE.load(Relaxed)));
}
/// Update the switcher active flag locally and sync it to the elevated helper if active.
pub fn set_switching(on: bool) {
    SWITCHING.store(on, Relaxed);
    send_helper(MainToHelper::SetSwitching(on));
}
/// Whether global shortcuts are currently intercepted at High (Administrator) integrity.
pub fn elevated_active() -> bool {
    crate::wins::elevated(std::process::id()) || HELPER_ELEVATED.load(Relaxed)
}

/// Set the physical screen rect `(left, top, right, bottom)` of the visible switcher overlay,
/// or `None` when closed so outside mouse clicks cancel it cleanly.
pub fn set_switcher_rect(rect: Option<(i32, i32, i32, i32)>) {
    set_switcher_rect_local(rect);
    let (open, r) = match rect {
        Some((l, t, r, b)) => (true, [l, t, r, b]),
        None => (false, [0, 0, 0, 0]),
    };
    send_helper(MainToHelper::SetSwitcherRect { open, rect: r });
}
pub(crate) fn set_switcher_rect_local(rect: Option<(i32, i32, i32, i32)>) {
    match rect {
        Some((l, t, r, b)) => {
            SWITCHER_RECT[0].store(l, Relaxed);
            SWITCHER_RECT[1].store(t, Relaxed);
            SWITCHER_RECT[2].store(r, Relaxed);
            SWITCHER_RECT[3].store(b, Relaxed);
            SWITCHER_OPEN.store(true, Relaxed);
        }
        None => SWITCHER_OPEN.store(false, Relaxed),
    }
}
fn point_in_rect(x: i32, y: i32, r: [i32; 4]) -> bool {
    x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3]
}
/// When keys for a screenshot were pressed last, in milliseconds since the start of Windows; 0 for never.
static SNIP: AtomicU64 = AtomicU64::new(0);

/// Seconds since keys for a screenshot were pressed: Print Screen or Win+Shift+S.
pub fn since_snip() -> Option<u64> {
    let t = SNIP.load(Relaxed);
    (t != 0).then(|| unsafe { GetTickCount64() }.saturating_sub(t) / 1000)
}

/// What to do with one key event. No system calls, so it can be tested.
#[derive(Debug)]
struct Machine {
    win: bool,
    /// Something else was pressed while Win was down, and Windows saw it.
    used: bool,
    /// Something was pressed and we kept it, so Windows thinks Win was pressed alone.
    kept: bool,
    alt: bool,
    shift: bool,
    alt_kept: bool,
    down: [bool; 256],
    /// Keys whose press never got to Windows.
    eaten: [bool; 256],
}
impl Default for Machine {
    fn default() -> Self {
        Self { win: false, used: false, kept: false, alt: false, shift: false, alt_kept: false, down: [false; 256], eaten: [false; 256] }
    }
}
#[derive(Debug, PartialEq, Default)]
struct Verdict {
    swallow: bool,
    /// Slip a meaningless key in, so that releasing Win or Alt does not count as pressing it alone.
    mask: bool,
    key: Option<Key>,
}
struct On {
    win: bool,
    alt_tab: bool,
    volume: bool,
    clips: bool,
    switching: bool,
}

/// The modifiers as Windows sees them.
struct Held {
    win: bool,
    alt: bool,
    shift: bool,
    ctrl: bool,
}

impl Machine {
    /// Reset stuck modifiers and eaten-key bookkeeping (e.g. after sleep/unlock/hook refresh).
    fn reset(&mut self) {
        *self = Self::default();
    }
    /// Some releases never arrive: after Win+L they go to the lock screen, and a program
    /// running as administrator keeps its keys to itself. Without this the letters typed next
    /// would be taken for shortcuts.
    fn agree(&mut self, vk: u16, h: Held) {
        if matches!(VIRTUAL_KEY(vk), VK_LWIN | VK_RWIN | VK_LMENU | VK_RMENU | VK_MENU | VK_LSHIFT | VK_RSHIFT | VK_SHIFT | VK_LCONTROL | VK_RCONTROL) {
            // These change with this very event.
            return;
        }
        self.win &= h.win;
        self.alt &= h.alt;
        self.shift &= h.shift;
        if !h.ctrl {
            self.down[VK_LCONTROL.0 as usize] = false;
            self.down[VK_RCONTROL.0 as usize] = false;
        }
        if !h.win {
            self.down[VK_LWIN.0 as usize] = false;
            self.down[VK_RWIN.0 as usize] = false;
        }
    }
    /// A release has to go where the press went. If Windows saw one and not the other, the key
    /// would stay down for every program.
    fn step(&mut self, vk: u16, down: bool, on: &On) -> Verdict {
        let i = vk as usize & 255;
        let was = std::mem::replace(&mut self.down[i], down);
        let mut out = self.decide(vk, down, was, on);
        if !down {
            out.swallow = std::mem::take(&mut self.eaten[i]);
        } else if !out.swallow {
            self.eaten[i] = false;
        } else if !was {
            self.eaten[i] = true;
        }
        out
    }
    fn decide(&mut self, vk: u16, down: bool, was: bool, on: &On) -> Verdict {
        let v = VIRTUAL_KEY(vk);
        let mut out = Verdict::default();
        match v {
            VK_LWIN | VK_RWIN => {
                if down {
                    if !was {
                        (self.win, self.used, self.kept) = (true, false, false);
                    }
                } else {
                    self.win = false;
                    if !self.used && (on.win || self.kept) {
                        out.mask = true;
                        if !self.kept {
                            out.key = Some(Key::Win);
                        }
                    }
                }
                return out;
            }
            VK_LMENU | VK_RMENU | VK_MENU => {
                if !down {
                    if on.switching {
                        out.key = Some(Key::SwitchDone);
                    }
                    out.mask = std::mem::take(&mut self.alt_kept);
                }
                self.alt = down;
                if self.win {
                    self.used = true;
                }
                return out;
            }
            VK_LSHIFT | VK_RSHIFT | VK_SHIFT => {
                self.shift = down;
                return out;
            }
            VK_LCONTROL | VK_RCONTROL | VK_CONTROL => {
                self.used |= self.win && down;
                return out;
            }
            _ => {}
        }
        if on.volume && !self.win {
            let k = match v {
                VK_VOLUME_UP => Some(Key::VolumeUp),
                VK_VOLUME_DOWN => Some(Key::VolumeDown),
                VK_VOLUME_MUTE => Some(Key::Mute),
                _ => None,
            };
            if let Some(k) = k {
                return Verdict { swallow: true, mask: false, key: (down && !(was && k == Key::Mute)).then_some(k) };
            }
        }
        if v == VK_TAB && self.alt && !self.win && on.alt_tab {
            self.alt_kept = true;
            return Verdict { swallow: true, mask: false, key: down.then_some(Key::Switch(self.shift)) };
        }
        if on.switching && self.alt {
            self.alt_kept = true;
            return Verdict { swallow: true, mask: false, key: down.then_some(Key::SwitchKey(vk)) };
        }
        if self.win {
            if !self.alt && !self.down[VK_LCONTROL.0 as usize] && !self.down[VK_RCONTROL.0 as usize] {
                let k = match vk {
                    0x56 if on.clips && !self.shift => Some(Key::Clips),
                    _ if !on.win => None,
                    0x31..=0x39 => Some(Key::App(vk as usize - 0x31, self.shift)),
                    0x41 if !self.shift => Some(Key::Quick),
                    0x42 if !self.shift => Some(Key::Tray),
                    // Win+Shift+S is a screenshot and stays with Windows.
                    0x53 | 0x51 if !self.shift => Some(Key::Search),
                    0x58 if !self.shift => Some(Key::WinX),
                    _ => None,
                };
                if let Some(k) = k {
                    self.kept = true;
                    return Verdict { swallow: true, mask: false, key: (down && !was).then_some(k) };
                }
            }
            if down {
                self.used = true;
            }
        }
        out
    }
}

thread_local! {
    static STATE: RefCell<(Machine, Option<Post<Key>>, Option<Post<u64>>)> = RefCell::new((Machine::default(), None, None));
}

const OURS: usize = 0x534d_4f4f;

fn mask_key() {
    const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
    unsafe {
        SendInput(&[press(NOTHING, false), press(NOTHING, true)], size_of::<INPUT>() as i32);
    }
}

fn press(v: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, dwExtraInfo: OURS, ..Default::default() } } }
}
pub(crate) fn send_paste_local() {
    unsafe {
        SendInput(&[press(VK_CONTROL, false), press(VK_V, false), press(VK_V, true), press(VK_CONTROL, true)], size_of::<INPUT>() as i32);
    }
}
pub(crate) fn send_show_desktop_local() {
    unsafe {
        SendInput(&[press(VK_LWIN, false), press(VK_D, false), press(VK_D, true), press(VK_LWIN, true)], size_of::<INPUT>() as i32);
    }
}
/// Press Ctrl+V for the user (routed through the elevated helper when active).
pub fn paste() {
    if !send_helper(MainToHelper::Paste) {
        send_paste_local();
    }
}
/// Press Win+D to toggle the desktop (works even while the Explorer taskbar is hidden).
pub fn show_desktop() {
    if !send_helper(MainToHelper::ShowDesktop) {
        send_show_desktop_local();
    }
}
/// Ask the elevated helper to grant foreground and focus `h`. Returns `true` if sent to helper.
pub fn focus_window(h: isize) -> bool {
    send_helper(MainToHelper::FocusWindow(h))
}
/// Ask the elevated helper to restore and activate `h`. Returns `true` if sent to helper.
pub fn activate_window(h: isize) -> bool {
    send_helper(MainToHelper::ActivateWindow(h))
}
/// Ask the elevated helper to minimize `h`. Returns `true` if sent to helper.
pub fn minimize_window(h: isize) -> bool {
    send_helper(MainToHelper::MinimizeWindow(h))
}
/// Is something held down that would turn Ctrl+V into something else, or Enter, which would repeat?
pub fn busy() -> bool {
    [VK_LWIN, VK_RWIN, VK_SHIFT, VK_CONTROL, VK_MENU, VK_RETURN, VK_V].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != OURS {
                let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                let on = On { win: WIN.load(Relaxed), alt_tab: ALT_TAB.load(Relaxed), volume: VOLUME.load(Relaxed), clips: CLIPS.load(Relaxed), switching: SWITCHING.load(Relaxed) };
                let v = STATE.with_borrow_mut(|(m, post, on_snip)| {
                    let held = |v: VIRTUAL_KEY| GetAsyncKeyState(v.0 as i32) < 0;
                    let v = VIRTUAL_KEY(k.vkCode as u16);
                    if v == VK_SNAPSHOT || down && v == VK_S && held(VK_SHIFT) && (held(VK_LWIN) || held(VK_RWIN)) {
                        let t = GetTickCount64();
                        SNIP.store(t, Relaxed);
                        if let Some(s) = on_snip.as_ref() {
                            s(t);
                        }
                    }
                    m.agree(k.vkCode as u16, Held { win: held(VK_LWIN) || held(VK_RWIN), alt: held(VK_MENU), shift: held(VK_SHIFT), ctrl: held(VK_CONTROL) });
                    if on.switching && !m.alt && !held(VK_MENU) {
                        // Alt was released where we could not see it.
                        sync_switching_from_key(Key::SwitchDone);
                        if let Some(p) = post.as_ref() {
                            p(Key::SwitchDone);
                        }
                    }
                    let v = m.step(k.vkCode as u16, down, &on);
                    if let (Some(key), Some(p)) = (v.key, post.as_ref()) {
                        // Before the shell gets to it, so the next key already goes to the switcher.
                        sync_switching_from_key(key);
                        p(key);
                    }
                    v
                });
                if v.mask {
                    mask_key();
                }
                if v.swallow {
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

unsafe extern "system" fn mouse_hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && SWITCHER_OPEN.load(Relaxed) && matches!(w.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
            let m = &*(l.0 as *const MSLLHOOKSTRUCT);
            let rect = [SWITCHER_RECT[0].load(Relaxed), SWITCHER_RECT[1].load(Relaxed), SWITCHER_RECT[2].load(Relaxed), SWITCHER_RECT[3].load(Relaxed)];
            if !point_in_rect(m.pt.x, m.pt.y, rect) {
                SWITCHING.store(false, Relaxed);
                SWITCHER_OPEN.store(false, Relaxed);
                STATE.with_borrow(|(_, post, _)| {
                    if let Some(p) = post.as_ref() {
                        p(Key::SwitchCancel);
                    }
                });
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// Core message loop for the low-level keyboard/mouse hook thread.
/// Supports pausing (`WM_SET_HOOKS` with 0/1) and zero-gap refresh (`WM_REFRESH_HOOKS`).
fn run_hook_thread(post: Post<Key>, on_snip: Option<Post<u64>>, start_active: bool, tid_out: Option<&AtomicU32>, ready: std::sync::mpsc::Sender<u32>) {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        STATE.set((Machine::default(), Some(post), on_snip));
        let mut h: Option<HHOOK> = None;
        let mut mh: Option<HHOOK> = None;
        let install = |h: &mut Option<HHOOK>, mh: &mut Option<HHOOK>| {
            // Zero-gap swap: only replace and unhook the previous handle if the new one succeeded.
            if let Ok(new_h) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) {
                if !new_h.is_invalid() {
                    if let Some(old) = h.replace(new_h) {
                        let _ = UnhookWindowsHookEx(old);
                    }
                }
            }
            if let Ok(new_mh) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), None, 0) {
                if !new_mh.is_invalid() {
                    if let Some(old) = mh.replace(new_mh) {
                        let _ = UnhookWindowsHookEx(old);
                    }
                }
            }
        };
        let uninstall = |h: &mut Option<HHOOK>, mh: &mut Option<HHOOK>| {
            if let Some(old) = mh.take() {
                let _ = UnhookWindowsHookEx(old);
            }
            if let Some(old) = h.take() {
                let _ = UnhookWindowsHookEx(old);
            }
        };
        let mut active = start_active;
        if active {
            install(&mut h, &mut mh);
        }
        let tid = GetCurrentThreadId();
        if let Some(out) = tid_out {
            out.store(tid, Relaxed);
        }
        let _ = ready.send(tid);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            match m.message {
                WM_SET_HOOKS => {
                    let want = m.wParam.0 != 0;
                    if want && !active {
                        STATE.with_borrow_mut(|(mach, _, _)| mach.reset());
                        install(&mut h, &mut mh);
                        active = true;
                    } else if !want && active {
                        uninstall(&mut h, &mut mh);
                        STATE.with_borrow_mut(|(mach, _, _)| mach.reset());
                        SWITCHING.store(false, Relaxed);
                        SWITCHER_OPEN.store(false, Relaxed);
                        active = false;
                    }
                }
                WM_REFRESH_HOOKS if active => {
                    install(&mut h, &mut mh);
                    STATE.with_borrow_mut(|(mach, _, _)| mach.reset());
                }
                _ => {}
            }
        }
        uninstall(&mut h, &mut mh);
        if let Some(out) = tid_out {
            out.store(0, Relaxed);
        }
    }
}

pub(crate) fn start_helper_hooks(post: Post<Key>, on_snip: Post<u64>) -> u32 {
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("keys-helper", move || {
        run_hook_thread(post, Some(on_snip), false, None, tx);
    });
    rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap_or(0)
}
pub(crate) fn set_hook_thread_active(tid: u32, active: bool) {
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_SET_HOOKS, WPARAM(active as usize), LPARAM(0));
        }
    }
}
pub(crate) fn refresh_hook_thread(tid: u32) {
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_REFRESH_HOOKS, WPARAM(0), LPARAM(0));
        }
    }
}
pub(crate) fn quit_hook_thread(tid: u32) {
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

fn start_local(post: Post<Key>) {
    if THREAD.load(Relaxed) != 0 {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("keys", move || {
        run_hook_thread(post, None, true, Some(&THREAD), tx);
    });
    let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
}
fn stop_local() {
    let t = THREAD.load(Relaxed);
    if t != 0 {
        quit_hook_thread(t);
        for _ in 0..50 {
            if THREAD.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        SWITCHING.store(false, Relaxed);
        SWITCHER_OPEN.store(false, Relaxed);
    }
}

fn launch_bridge(post: Post<Key>, allow_uac: bool, status: Option<Post<bool>>) {
    {
        let Ok(guard) = bridge_slot().lock() else { return };
        if guard.is_some() {
            return;
        }
    }
    let base = key_hook::pipe_base();
    let post_ready = post.clone();
    let on_key: Post<Key> = Arc::new(move |k| {
        sync_switching_from_key(k);
        post_ready(k);
    });
    let post_disc = post.clone();
    let status_ready = status.clone();
    let status_disc = status.clone();
    let on_ready = move |_pid: u32| {
        HELPER_ELEVATED.store(true, Relaxed);
        RETRY_USED.store(false, Relaxed);
        stop_local();
        // Sync current flags and switcher rect immediately.
        send_helper(current_flags(WANT_ACTIVE.load(Relaxed)));
        if SWITCHING.load(Relaxed) {
            send_helper(MainToHelper::SetSwitching(true));
        }
        if SWITCHER_OPEN.load(Relaxed) {
            let rect = [SWITCHER_RECT[0].load(Relaxed), SWITCHER_RECT[1].load(Relaxed), SWITCHER_RECT[2].load(Relaxed), SWITCHER_RECT[3].load(Relaxed)];
            send_helper(MainToHelper::SetSwitcherRect { open: true, rect });
        }
        if let Some(s) = status_ready.as_ref() {
            s(true);
        }
    };
    let on_snip = move |t: u64| {
        SNIP.store(t, Relaxed);
    };
    let on_disconnect = move |was_connected: bool| {
        let was_elevated = HELPER_ELEVATED.swap(false, Relaxed);
        let had_slot = bridge_slot().lock().ok().and_then(|mut g| g.take()).is_some();
        if !had_slot {
            return;
        }
        if WANT_ACTIVE.load(Relaxed) {
            start_local(post_disc.clone());
        }
        if was_elevated {
            if let Some(s) = status_disc.as_ref() {
                s(false);
            }
        }
        if was_connected && WANT_ACTIVE.load(Relaxed) && !RETRY_USED.swap(true, Relaxed) {
            // Unexpected crash/exit: try one silent Task Scheduler relaunch (no UAC nag).
            launch_bridge(post_disc, false, status_disc);
        } else if !was_connected && allow_uac {
            UAC_DECLINED.store(true, Relaxed);
        }
    };
    if let Some(bridge) = key_hook::spawn_bridge(base, allow_uac, on_ready, on_key, on_snip, on_disconnect) {
        if let Ok(mut g) = bridge_slot().lock() {
            *g = Some(HelperState { bridge, post, status });
        }
    }
}

/// Install local hooks, and optionally start the elevated helper bridge for administrator windows.
pub fn start_with_options(post: Post<Key>, elevated: bool, allow_uac: bool, on_status: Option<Post<bool>>) {
    WANT_ACTIVE.store(true, Relaxed);
    let self_elevated = crate::wins::elevated(std::process::id());
    if self_elevated {
        start_local(post);
        return;
    }
    if HELPER_ELEVATED.load(Relaxed) {
        if let Ok(mut g) = bridge_slot().lock() {
            if let Some(h) = g.as_mut() {
                h.post = post;
                h.status = on_status;
                let _ = h.bridge.send(current_flags(true));
                return;
            }
        }
        HELPER_ELEVATED.store(false, Relaxed);
    }
    // Always ensure local hooks run immediately for normal apps (zero downtime).
    start_local(post.clone());
    if elevated && !UAC_DECLINED.load(Relaxed) {
        launch_bridge(post, allow_uac, on_status);
    }
}

/// Install local hooks only (backward-compatible entrypoint).
pub fn start(post: Post<Key>) {
    start_with_options(post, false, false, None);
}

/// Explicitly retry starting the elevated helper with UAC permission (e.g. from Settings button).
pub fn retry_elevated(post: Post<Key>, on_status: Post<bool>) {
    UAC_DECLINED.store(false, Relaxed);
    RETRY_USED.store(false, Relaxed);
    if !crate::wins::elevated(std::process::id()) && !HELPER_ELEVATED.load(Relaxed) {
        launch_bridge(post, true, Some(on_status));
    } else {
        on_status(true);
    }
}

/// Disable the elevated helper (when user turns off the setting) while keeping local hooks if active.
pub fn disable_elevated() {
    let old = bridge_slot().lock().ok().and_then(|mut g| g.take());
    HELPER_ELEVATED.store(false, Relaxed);
    if let Some(h) = old {
        h.bridge.shutdown();
        if WANT_ACTIVE.load(Relaxed) {
            start_local(h.post);
        }
        if let Some(s) = h.status {
            s(false);
        }
    }
}

/// Pause keyboard/mouse hooks (e.g. while a fullscreen game runs).
/// Keeps the elevated helper alive so exiting the game needs zero UAC prompts.
pub fn stop() {
    WANT_ACTIVE.store(false, Relaxed);
    if HELPER_ELEVATED.load(Relaxed) {
        send_helper(current_flags(false));
        SWITCHING.store(false, Relaxed);
        SWITCHER_OPEN.store(false, Relaxed);
    }
    stop_local();
}

/// Stop hooks and shut down the elevated helper process cleanly (called when WinDrift exits).
pub fn shutdown() {
    WANT_ACTIVE.store(false, Relaxed);
    let old = bridge_slot().lock().ok().and_then(|mut g| g.take());
    HELPER_ELEVATED.store(false, Relaxed);
    if let Some(h) = old {
        h.bridge.shutdown();
    }
    stop_local();
}

/// Zero-gap reinstall of hooks and reset of modifier state (after sleep/resume, unlock, Explorer restart).
pub fn refresh() {
    if !WANT_ACTIVE.load(Relaxed) {
        return;
    }
    if HELPER_ELEVATED.load(Relaxed) {
        send_helper(MainToHelper::RefreshHooks);
    } else {
        refresh_hook_thread(THREAD.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: On = On { win: true, alt_tab: true, volume: true, clips: true, switching: false };
    fn run(m: &mut Machine, on: &On, keys: &[(u16, bool)]) -> Vec<Verdict> {
        keys.iter().map(|k| m.step(k.0, k.1, on)).collect()
    }
    const LWIN: u16 = VK_LWIN.0;
    const ALT: u16 = VK_LMENU.0;
    const TAB: u16 = VK_TAB.0;

    #[test]
    fn win_alone_opens_start_and_hides_it_from_windows() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (LWIN, true), (LWIN, false)]);
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(Key::Win) });
        assert!(v.iter().all(|v| !v.swallow));
    }
    #[test]
    fn windows_shortcuts_stay_with_windows() {
        // Win+E, Win+Shift+S
        for keys in [&[(LWIN, true), (0x45, true), (0x45, false), (LWIN, false)][..], &[(LWIN, true), (VK_LSHIFT.0, true), (0x53, true), (0x53, false), (VK_LSHIFT.0, false), (LWIN, false)]] {
            assert!(run(&mut Machine::default(), &ALL, keys).iter().all(|v| *v == Verdict::default()));
        }
    }
    #[test]
    fn win_x_opens_power_user_menu_and_masks_win() {
        const X: u16 = 0x58;
        let press = [(LWIN, true), (X, true), (X, false), (LWIN, false)];
        let v = run(&mut Machine::default(), &ALL, &press);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::WinX) });
        assert!(v[2].swallow);
        assert_eq!(v[3], Verdict { swallow: false, mask: true, key: None });
        // Win+Shift+X and Win+X with win_key off remain untouched.
        for (on, keys) in [(On { win: false, ..ALL }, &press[..]), (ALL, &[(LWIN, true), (VK_LSHIFT.0, true), (X, true), (X, false), (LWIN, false)])] {
            assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
        }
    }
    #[test]
    fn numbered_apps() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (0x33, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::App(2, false)) });
        assert_eq!(v[2], Verdict { swallow: true, ..Default::default() }, "holding the key does not repeat");
        assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None }, "start must not open afterwards");
    }
    #[test]
    fn what_was_copied() {
        const V: u16 = 0x56;
        let press = [(LWIN, true), (V, true), (V, true), (V, false), (LWIN, false)];
        // With and without the Windows key itself; neither opens the Start menu of Windows afterwards.
        for on in [ALL, On { win: false, ..ALL }] {
            let v = run(&mut Machine::default(), &on, &press);
            assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::Clips) });
            assert_eq!((v[2].key, v[2].swallow, v[3].swallow), (None, true, true));
            assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None });
        }
        // Otherwise the list of Windows opens, and Win+Shift+V is somebody else's.
        for (on, keys) in [(On { clips: false, ..ALL }, &press[..]), (ALL, &[(LWIN, true), (VK_LSHIFT.0, true), (V, true), (V, false)])] {
            assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
        }
        // Nothing else is touched when only this is on.
        let v = run(&mut Machine::default(), &On { win: false, ..ALL }, &[(LWIN, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn alt_tab() {
        let mut m = Machine::default();
        let v = run(&mut m, &ALL, &[(ALT, true), (TAB, true)]);
        assert_eq!(v[1].key, Some(Key::Switch(false)));
        let on = On { switching: true, ..ALL };
        let v = run(&mut m, &on, &[(TAB, false), (0x31, true), (ALT, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::SwitchKey(0x31)) });
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(Key::SwitchDone) });
    }
    #[test]
    fn alt_release_after_switcher_ended_does_not_switch_again() {
        let mut m = Machine::default();
        let v = run(&mut m, &ALL, &[(ALT, true), (TAB, true)]);
        assert_eq!(v[1].key, Some(Key::Switch(false)));
        let on = On { switching: true, ..ALL };
        assert!(run(&mut m, &on, &[(TAB, false)])[0].swallow);
        // Shell ended the switcher (e.g. mouse click on a tile) while Alt is still held.
        let v = run(&mut m, &ALL, &[(0x41, true), (0x41, false), (ALT, false)]);
        assert_eq!(v[0], Verdict::default(), "keys while Alt is held should not go to the closed switcher");
        assert_eq!(v[1], Verdict::default());
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: None }, "no second SwitchDone, but still mask Alt");
    }
    #[test]
    fn releases_follow_their_presses() {
        const CTRL: u16 = VK_LCONTROL.0;
        const W: u16 = 0x57;
        let mut m = Machine::default();
        // AltGr is Ctrl and Alt together; W was held before.
        run(&mut m, &ALL, &[(W, true), (CTRL, true), (VK_RMENU.0, true), (TAB, true)]);
        let on = On { switching: true, ..ALL };
        let v = run(&mut m, &on, &[(W, true), (W, false), (CTRL, false), (TAB, false), (0x31, true), (VK_RMENU.0, false)]);
        assert!(v[0].swallow, "repeats belong to the switcher");
        assert!(!v[1].swallow && !v[2].swallow, "Windows saw these go down");
        assert!(v[3].swallow, "and this one it did not");
        assert!(run(&mut m, &ALL, &[(0x31, false)])[0].swallow, "even when the switcher is gone");
        // Win+3, and Win is let go first: what repeats now is typed.
        let v = run(&mut m, &ALL, &[(LWIN, true), (0x33, true), (LWIN, false), (0x33, true), (0x33, false)]);
        assert!(v[1].swallow && !v[3].swallow && !v[4].swallow);
    }
    #[test]
    fn a_release_that_never_came() {
        let mut m = Machine::default();
        // Win+L; Win is let go on the lock screen.
        run(&mut m, &ALL, &[(LWIN, true), (0x4C, true)]);
        m.agree(0x41, Held { win: false, alt: false, shift: false, ctrl: false });
        assert_eq!(m.step(0x41, true, &ALL), Verdict::default(), "just the letter a");
    }
    #[test]
    fn everything_off_changes_nothing() {
        let off = On { win: false, alt_tab: false, volume: false, clips: false, switching: false };
        let v = run(&mut Machine::default(), &off, &[(LWIN, true), (0x31, true), (0x56, true), (LWIN, false), (ALT, true), (TAB, true), (ALT, false), (VK_VOLUME_UP.0, true)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn outside_click_helper_detects_bounds() {
        let r = [100, 200, 500, 400];
        assert!(point_in_rect(100, 200, r));
        assert!(point_in_rect(300, 300, r));
        assert!(point_in_rect(500, 400, r));
        assert!(!point_in_rect(99, 300, r));
        assert!(!point_in_rect(501, 300, r));
        assert!(!point_in_rect(300, 199, r));
        assert!(!point_in_rect(300, 401, r));
    }
    #[test]
    fn reset_clears_stuck_modifiers_and_eaten_keys() {
        let mut m = Machine::default();
        run(&mut m, &ALL, &[(LWIN, true), (0x33, true), (ALT, true)]);
        assert!(m.win && m.alt && m.kept && m.eaten[0x33]);
        m.reset();
        assert!(!m.win && !m.alt && !m.shift && !m.kept && !m.used && !m.alt_kept);
        assert!(m.eaten.iter().all(|&e| !e));
        assert!(m.down.iter().all(|&d| !d));
        assert_eq!(m.step(0x41, true, &ALL), Verdict::default());
    }
    #[test]
    fn switching_state_syncs_from_remote_key_events() {
        SWITCHING.store(false, Relaxed);
        SWITCHER_OPEN.store(false, Relaxed);

        sync_switching_from_key(Key::Switch(false));
        assert!(SWITCHING.load(Relaxed));

        SWITCHER_OPEN.store(true, Relaxed);
        sync_switching_from_key(Key::SwitchKey(0x31));
        assert!(SWITCHING.load(Relaxed) && SWITCHER_OPEN.load(Relaxed));

        sync_switching_from_key(Key::SwitchDone);
        assert!(!SWITCHING.load(Relaxed) && !SWITCHER_OPEN.load(Relaxed));

        sync_switching_from_key(Key::Switch(true));
        SWITCHER_OPEN.store(true, Relaxed);
        assert!(SWITCHING.load(Relaxed));

        sync_switching_from_key(Key::SwitchCancel);
        assert!(!SWITCHING.load(Relaxed) && !SWITCHER_OPEN.load(Relaxed));
    }
}
