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
    /// Win+N: the notifications in the home panel.
    Notifications,
    Tray,
    Search,
    /// Win+X: Windows power user menu.
    WinX,
    /// Win+V: what was copied.
    Clips,
    /// Ctrl+Win+V: the volume of each app, and where the sound goes.
    Sound,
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
    /// A shortcut that belongs to Windows, but Windows did not get to see it. With Shift?
    Native(u16, bool),
}

/// Handle standalone Win while leaving Win combinations to Windows.
pub static WIN_ONLY: AtomicBool = AtomicBool::new(false);
pub static WIN: AtomicBool = AtomicBool::new(false);
pub static ALT_TAB: AtomicBool = AtomicBool::new(false);
pub static VOLUME: AtomicBool = AtomicBool::new(false);
pub static CLIPS: AtomicBool = AtomicBool::new(false);
pub static NOTES: AtomicBool = AtomicBool::new(false);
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
        win_only: WIN_ONLY.load(Relaxed),
        win: WIN.load(Relaxed),
        alt_tab: ALT_TAB.load(Relaxed),
        volume: VOLUME.load(Relaxed),
        clips: CLIPS.load(Relaxed),
        notes: NOTES.load(Relaxed),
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
/// Sync the current shortcut atomic flags (`WIN_ONLY`, `WIN`, `ALT_TAB`, `VOLUME`, `CLIPS`, `NOTES`)
/// to the elevated helper if active.
pub fn sync_flags() {
    send_helper(current_flags(WANT_ACTIVE.load(Relaxed)));
}
/// Update the enabled shortcut flags locally and sync them to the elevated helper if active.
pub fn configure(win: bool, alt_tab: bool, volume: bool, clips: bool) {
    WIN.store(win, Relaxed);
    ALT_TAB.store(alt_tab, Relaxed);
    VOLUME.store(volume, Relaxed);
    CLIPS.store(clips, Relaxed);
    sync_flags();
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
    /// By a finger, not by a program.
    by_hand: bool,
    /// Windows itself has seen a Win key held during this press.
    win_async: bool,
    /// Hardware timestamp when `win` became true.
    win_at: u32,
    /// Something else was pressed while Win was down, and Windows saw it.
    used: bool,
    /// Something was pressed and we kept it, so Windows thinks Win was pressed alone.
    kept: bool,
    /// Ctrl, Alt or Shift was held too, as at the beginning of a shortcut. Then letting go of Win does not mean Start.
    with: bool,
    alt: bool,
    shift: bool,
    alt_kept: bool,
    /// Windows does not know that Win is down, see `On::deaf`.
    hidden: bool,
    down: [bool; 256],
    /// Keys whose press never got to Windows.
    eaten: [bool; 256],
}
impl Default for Machine {
    fn default() -> Self {
        Self {
            win: false,
            by_hand: false,
            win_async: false,
            win_at: 0,
            used: false,
            kept: false,
            with: false,
            alt: false,
            shift: false,
            alt_kept: false,
            hidden: false,
            down: [false; 256],
            eaten: [false; 256],
        }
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
    win_only: bool,
    win: bool,
    alt_tab: bool,
    volume: bool,
    clips: bool,
    notes: bool,
    switching: bool,
    /// Windows refuses the keys we would slip in. Some games see to that, even while they are minimised. Then the only
    /// way to keep its Start menu closed is not to tell it about Win at all.
    deaf: bool,
}

/// The modifiers as Windows sees them.
#[derive(Clone, Copy)]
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
    fn agree(&mut self, vk: u16, h: Held, now: u32) {
        let win = matches!(VIRTUAL_KEY(vk), VK_LWIN | VK_RWIN);
        if matches!(VIRTUAL_KEY(vk), VK_LMENU | VK_RMENU | VK_MENU | VK_LSHIFT | VK_RSHIFT | VK_SHIFT | VK_LCONTROL | VK_RCONTROL) {
            // These change with this very event.
            return;
        }
        if self.win && !win && self.hidden {
            // Windows is no help here. Long after the last key it was let go of where we could not see it.
            if now.wrapping_sub(self.win_at) >= 5000 {
                (self.win, self.used, self.hidden) = (false, true, false);
                self.down[VK_LWIN.0 as usize] = false;
                self.down[VK_RWIN.0 as usize] = false;
            }
        } else if self.win && !win {
            if h.win {
                self.win_async = true;
            } else if self.win_async || self.used || now.wrapping_sub(self.win_at) >= 2000 {
                self.used = true;
                self.win = false;
                self.win_async = false;
                self.down[VK_LWIN.0 as usize] = false;
                self.down[VK_RWIN.0 as usize] = false;
            }
        }
        self.alt &= h.alt;
        self.shift &= h.shift;
        if !h.ctrl {
            self.down[VK_LCONTROL.0 as usize] = false;
            self.down[VK_RCONTROL.0 as usize] = false;
        }
    }
    /// A release has to go where the press went. If Windows saw one and not the other, the key
    /// would stay down for every program.
    fn step(&mut self, vk: u16, down: bool, on: &On, now: u32, injected: bool) -> Verdict {
        let i = vk as usize & 255;
        if matches!(VIRTUAL_KEY(vk), VK_LWIN | VK_RWIN) {
            // Whoever keeps Win back for a moment sends it again while the finger is still on it. Without a finger on it,
            // it is a press like any other: from a remote desktop, or the button of a mouse.
            if injected && (self.win && self.by_hand || !down && !self.down[i]) {
                return Verdict::default();
            }
            if down && !self.win {
                self.by_hand = !injected;
            }
        }
        let was = std::mem::replace(&mut self.down[i], down);
        let mut out = self.decide(vk, down, was, on, now);
        if !down {
            out.swallow = std::mem::take(&mut self.eaten[i]);
        } else if !out.swallow {
            self.eaten[i] = false;
        } else if !was {
            self.eaten[i] = true;
        }
        out
    }
    fn decide(&mut self, vk: u16, down: bool, was: bool, on: &On, now: u32) -> Verdict {
        let v = VIRTUAL_KEY(vk);
        let mut out = Verdict::default();
        match v {
            VK_LWIN | VK_RWIN => {
                if down {
                    if !was && !self.win {
                        let with = self.alt || self.shift || self.down[VK_LCONTROL.0 as usize] || self.down[VK_RCONTROL.0 as usize];
                        (self.win, self.win_async, self.used, self.with, self.kept, self.win_at) = (true, false, false, with, false, now);
                        self.hidden = on.deaf && (on.win || on.win_only);
                    }
                    if self.hidden {
                        self.win_at = now;
                        out.swallow = true;
                    }
                } else if !self.down[VK_LWIN.0 as usize] && !self.down[VK_RWIN.0 as usize] {
                    self.win_async = false;
                    let active = std::mem::replace(&mut self.win, false);
                    if active && !self.used && (on.win || on.win_only || self.kept) {
                        // Again, for those who hold Win back and give it to Windows only after the other key.
                        out.mask = true;
                        if !self.kept && !self.with {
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
                self.with |= self.win && down;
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
        // Ctrl+Esc is the standard Windows fallback for Start; Ctrl+Shift+Esc stays Task Manager.
        if on.win && v == VK_ESCAPE && !self.win && !self.alt && !self.shift && (self.down[VK_LCONTROL.0 as usize] || self.down[VK_RCONTROL.0 as usize]) {
            return Verdict { swallow: true, mask: false, key: (down && !was).then_some(Key::Win) };
        }
        if on.switching && self.alt {
            self.alt_kept = true;
            return Verdict { swallow: true, mask: false, key: down.then_some(Key::SwitchKey(vk)) };
        }
        if self.win {
            let ctrl = self.down[VK_LCONTROL.0 as usize] || self.down[VK_RCONTROL.0 as usize];
            if !self.alt && ctrl && !self.shift && vk == 0x56 && on.win {
                self.kept = true;
                return Verdict { swallow: true, mask: down && !was, key: (down && !was).then_some(Key::Sound) };
            }
            if !self.alt && !ctrl {
                let k = match vk {
                    0x56 if on.clips && !self.shift => Some(Key::Clips),
                    _ if !on.win => None,
                    0x31..=0x39 => Some(Key::App(vk as usize - 0x31, self.shift)),
                    0x41 if !self.shift => Some(Key::Quick),
                    0x42 if !self.shift => Some(Key::Tray),
                    0x4E if on.notes && !self.shift => Some(Key::Notifications),
                    // Win+Shift+S is a screenshot and stays with Windows.
                    0x53 | 0x51 if !self.shift => Some(Key::Search),
                    0x58 if !self.shift => Some(Key::WinX),
                    _ => None,
                };
                if let Some(k) = k {
                    self.kept = true;
                    // At once: under load the release of Win may get to Windows without us.
                    return Verdict { swallow: true, mask: down && !was, key: (down && !was).then_some(k) };
                }
            }
            if down {
                self.used = true;
            }
            if self.hidden {
                self.win_at = now;
                let alone = !self.alt && !self.down[VK_LCONTROL.0 as usize] && !self.down[VK_RCONTROL.0 as usize];
                if alone && native(v, self.shift) {
                    return Verdict { swallow: true, mask: false, key: (down && !was).then_some(Key::Native(vk, self.shift)) };
                }
            }
        }
        out
    }
}

type HookState = (Machine, Option<Post<Key>>, Option<Post<u64>>);

/// The shortcuts of Windows that the shell can carry out by itself.
fn native(v: VIRTUAL_KEY, shift: bool) -> bool {
    if shift {
        v == VK_S
    } else {
        matches!(v, VK_D | VK_E | VK_G | VK_I | VK_L | VK_M | VK_P | VK_R | VK_UP | VK_DOWN)
    }
}

thread_local! {
    static STATE: RefCell<HookState> = RefCell::new((Machine::default(), None, None));
}

const OURS: usize = 0x534d_4f4f;

/// False if Windows did not take it.
fn mask_key() -> bool {
    const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
    unsafe { SendInput(&[press(NOTHING, false), press(NOTHING, true)], size_of::<INPUT>() as i32) == 2 }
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
                let injected = k.flags.contains(LLKHF_INJECTED);
                let on = On {
                    win_only: WIN_ONLY.load(Relaxed),
                    win: WIN.load(Relaxed),
                    alt_tab: ALT_TAB.load(Relaxed),
                    volume: VOLUME.load(Relaxed),
                    clips: CLIPS.load(Relaxed),
                    notes: NOTES.load(Relaxed),
                    switching: SWITCHING.load(Relaxed),
                    // Tried out before it matters: once Windows has seen Win it is too late.
                    deaf: down && matches!(VIRTUAL_KEY(k.vkCode as u16), VK_LWIN | VK_RWIN) && !mask_key(),
                };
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
                    m.agree(k.vkCode as u16, Held { win: held(VK_LWIN) || held(VK_RWIN), alt: held(VK_MENU), shift: held(VK_SHIFT), ctrl: held(VK_CONTROL) }, k.time);
                    if on.switching && !m.alt && !held(VK_MENU) {
                        // Alt was released where we could not see it.
                        sync_switching_from_key(Key::SwitchDone);
                        if let Some(p) = post.as_ref() {
                            p(Key::SwitchDone);
                        }
                    }
                    let v = m.step(k.vkCode as u16, down, &on, k.time, injected);
                    if v.key == Some(Key::Native(VK_S.0, true)) {
                        let t = GetTickCount64();
                        SNIP.store(t, Relaxed);
                        if let Some(s) = on_snip.as_ref() {
                            s(t);
                        }
                    }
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
        if crate::tray::active() {
            send_helper(MainToHelper::BroadcastTaskbarCreated);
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

/// Ask the elevated helper to broadcast `TaskbarCreated` at high integrity so admin tray apps re-register.
pub fn broadcast_taskbar_created() -> bool {
    send_helper(MainToHelper::BroadcastTaskbarCreated)
}

/// Ask the elevated helper to deliver a tray callback message to an admin window past UIPI.
pub fn tray_notify(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> bool {
    send_helper(MainToHelper::TrayNotify { hwnd, msg, wparam, lparam })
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
    const ALL: On = On { win_only: false, win: true, alt_tab: true, volume: true, clips: true, notes: true, switching: false, deaf: false };
    fn run(m: &mut Machine, on: &On, keys: &[(u16, bool)]) -> Vec<Verdict> {
        keys.iter().map(|k| m.step(k.0, k.1, on, 0, false)).collect()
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
        assert_eq!(v[1], Verdict { swallow: true, mask: true, key: Some(Key::WinX) });
        assert!(v[2].swallow);
        assert_eq!(v[3], Verdict { swallow: false, mask: true, key: None });
        // Win+Shift+X and Win+X with win_key off remain untouched.
        for (on, keys) in [(On { win: false, ..ALL }, &press[..]), (ALL, &[(LWIN, true), (VK_LSHIFT.0, true), (X, true), (X, false), (LWIN, false)])] {
            assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
        }
    }
    #[test]
    fn game_mode_keeps_win_combinations_native() {
        let on = On { win_only: true, win: false, alt_tab: false, volume: false, clips: false, notes: false, switching: false, deaf: false };
        for win in [LWIN, VK_RWIN.0] {
            let press = [(win, true), (win, false)];
            assert_eq!(run(&mut Machine::default(), &on, &press)[1], Verdict { swallow: false, mask: true, key: Some(Key::Win) });
            for key in [VK_A.0, VK_S.0, VK_V.0, VK_E.0, VK_1.0] {
                let chord = [(win, true), (key, true), (key, false), (win, false)];
                assert!(run(&mut Machine::default(), &on, &chord).iter().all(|v| *v == Verdict::default()));
            }
        }
        let keys = [(ALT, true), (TAB, true), (TAB, false), (ALT, false), (VK_VOLUME_UP.0, true), (VK_VOLUME_UP.0, false)];
        assert!(run(&mut Machine::default(), &on, &keys).iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn when_windows_takes_no_keys_from_us() {
        for on in [On { deaf: true, ..ALL }, On { deaf: true, win_only: true, win: false, clips: false, notes: false, ..ALL }] {
            // On its own: Windows hears nothing of it, so it cannot open its Start either.
            let v = run(&mut Machine::default(), &on, &[(LWIN, true), (LWIN, true), (LWIN, false)]);
            assert!(v.iter().all(|v| v.swallow));
            assert_eq!((v[0].key, v[1].key, v[2].key), (None, None, Some(Key::Win)));
            // What Windows would do with it is left to the shell, and what nobody can do goes to the game.
            let v = run(&mut Machine::default(), &on, &[(LWIN, true), (VK_E.0, true), (VK_E.0, false), (VK_W.0, true), (VK_W.0, false), (LWIN, false), (VK_E.0, true)]);
            assert_eq!((v[1].key, v[1].swallow, v[2].swallow), (Some(Key::Native(VK_E.0, false)), true, true));
            assert!(v[3..5].iter().all(|v| *v == Verdict::default()));
            assert_eq!((v[5].swallow, v[5].key), (true, None), "Start must not open afterwards");
            assert_eq!(v[6], Verdict::default());
        }
        let v = run(&mut Machine::default(), &On { deaf: true, ..ALL }, &[(LWIN, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert_eq!((v[1].key, v[3].key), (Some(Key::App(2, false)), None));
        // Win left to Windows stays with Windows, whatever becomes of our keys.
        let v = run(&mut Machine::default(), &On { deaf: true, win: false, ..ALL }, &[(LWIN, true), (LWIN, false)]);
        assert!(v.iter().all(|v| !v.swallow && v.key.is_none()));
        // Several while it is held, although Windows says that it is not.
        let mut m = Machine::default();
        let on = On { deaf: true, ..ALL };
        let none = Held { win: false, alt: false, shift: false, ctrl: false };
        let mut at = |vk: u16, down: bool, now: u32| {
            m.agree(vk, none, now);
            m.step(vk, down, &on, now, false)
        };
        at(LWIN, true, 0);
        for t in [1000, 3000, 6000] {
            assert_eq!(at(VK_UP.0, true, t).key, Some(Key::Native(VK_UP.0, false)));
            at(VK_UP.0, false, t + 50);
        }
        assert_eq!(at(VK_E.0, true, 20_000), Verdict::default(), "nobody holds it for that long");
    }
    #[test]
    fn game_switcher_works_with_or_without_start() {
        for win_only in [false, true] {
            let on = On { win_only, win: false, alt_tab: true, volume: false, clips: false, notes: false, switching: false, deaf: false };
            let mut m = Machine::default();
            let start = run(&mut m, &on, &[(ALT, true), (TAB, true)]);
            assert_eq!(start[1], Verdict { swallow: true, mask: false, key: Some(Key::Switch(false)) });
            let switching = On { switching: true, ..on };
            let next = run(&mut m, &switching, &[(TAB, false), (VK_LSHIFT.0, true), (TAB, true), (TAB, false), (VK_LSHIFT.0, false), (ALT, false)]);
            assert!(next[0].swallow);
            assert_eq!(next[2].key, Some(Key::Switch(true)));
            assert_eq!(next[5].key, Some(Key::SwitchDone));
        }
    }
    #[test]
    fn numbered_apps() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (0x33, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: true, key: Some(Key::App(2, false)) });
        assert_eq!(v[2], Verdict { swallow: true, ..Default::default() }, "holding the key does not repeat");
        assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None }, "start must not open afterwards");
    }
    #[test]
    fn win_n_opens_notifications() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (0x4E, true), (0x4E, false), (LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: true, key: Some(Key::Notifications) });
        assert!(v[2].swallow);
        assert_eq!(v[3], Verdict { swallow: false, mask: true, key: None });
        // With nothing to show here, it stays with Windows.
        let v = run(&mut Machine::default(), &On { notes: false, ..ALL }, &[(LWIN, true), (0x4E, true), (0x4E, false), (LWIN, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn what_was_copied() {
        const V: u16 = 0x56;
        let press = [(LWIN, true), (V, true), (V, true), (V, false), (LWIN, false)];
        // With and without the Windows key itself; neither opens the Start menu of Windows afterwards.
        for on in [ALL, On { win: false, ..ALL }] {
            let v = run(&mut Machine::default(), &on, &press);
            assert_eq!(v[1], Verdict { swallow: true, mask: true, key: Some(Key::Clips) });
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
    fn sound_shortcut() {
        const CTRL: u16 = VK_LCONTROL.0;
        const V: u16 = 0x56;
        // Ctrl then Win then V.
        let v = run(&mut Machine::default(), &ALL, &[(CTRL, true), (LWIN, true), (V, true), (V, true), (V, false), (LWIN, false), (CTRL, false)]);
        assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::Sound) });
        assert_eq!((v[3].key, v[3].swallow, v[4].swallow), (None, true, true));
        assert_eq!(v[5], Verdict { swallow: false, mask: true, key: None }, "start must not open afterwards");
        // Win then Ctrl then V.
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (CTRL, true), (V, true), (V, false), (CTRL, false), (LWIN, false)]);
        assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::Sound) });
        assert!(v[3].swallow);
        // Ctrl+Win+Shift+V and win: false stay with Windows.
        for (on, keys) in [
            (ALL, &[(CTRL, true), (LWIN, true), (VK_LSHIFT.0, true), (V, true), (V, false), (VK_LSHIFT.0, false), (LWIN, false), (CTRL, false)][..]),
            (On { win: false, ..ALL }, &[(CTRL, true), (LWIN, true), (V, true), (V, false), (LWIN, false), (CTRL, false)][..]),
        ] {
            assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
        }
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
        m.agree(0x41, Held { win: false, alt: false, shift: false, ctrl: false }, 100);
        assert_eq!(m.step(0x41, true, &ALL, 100, false), Verdict::default(), "just the letter a");
    }
    #[test]
    fn deferred_win_and_injected_replay_for_win_space() {
        let no_win = Held { win: false, alt: false, shift: false, ctrl: false };
        let mut m = Machine::default();
        assert_eq!(m.step(LWIN, true, &ALL, 0, false), Verdict::default());
        m.agree(VK_SPACE.0, no_win, 110);
        assert_eq!(m.step(VK_SPACE.0, true, &ALL, 110, false), Verdict::default());
        // A downstream hook (e.g. PowerToys) re-injects Win down.
        assert_eq!(m.step(LWIN, true, &ALL, 110, true), Verdict::default());
        assert_eq!(m.step(LWIN, false, &ALL, 220, false), Verdict::default());
        m.agree(VK_SPACE.0, no_win, 236);
        assert_eq!(m.step(VK_SPACE.0, false, &ALL, 236, false), Verdict::default());
    }
    #[test]
    fn deferred_win_and_injected_replay_for_win_v_passthrough_and_kept() {
        const V: u16 = 0x56;
        let no_win = Held { win: false, alt: false, shift: false, ctrl: false };

        // Passthrough (clips: false): system Win+V opens and releasing Win neither masks nor opens Start.
        let mut m = Machine::default();
        let off = On { clips: false, ..ALL };
        assert_eq!(m.step(LWIN, true, &off, 0, false), Verdict::default());
        m.agree(V, no_win, 200);
        assert_eq!(m.step(V, true, &off, 200, false), Verdict::default());
        assert_eq!(m.step(LWIN, true, &off, 200, true), Verdict::default());
        assert_eq!(m.step(V, false, &off, 300, false), Verdict::default());
        assert_eq!(m.step(LWIN, false, &off, 360, false), Verdict::default());

        // Kept (clips: true): Win+V is swallowed and emits Key::Clips; releasing Win only masks.
        let mut m = Machine::default();
        assert_eq!(m.step(LWIN, true, &ALL, 0, false), Verdict::default());
        m.agree(V, no_win, 200);
        assert_eq!(m.step(V, true, &ALL, 200, false), Verdict { swallow: true, mask: true, key: Some(Key::Clips) });
        assert_eq!(m.step(LWIN, true, &ALL, 200, true), Verdict::default());
        assert_eq!(m.step(V, false, &ALL, 300, false), Verdict { swallow: true, mask: false, key: None });
        assert_eq!(m.step(LWIN, false, &ALL, 360, false), Verdict { swallow: false, mask: true, key: None });
    }
    #[test]
    fn a_win_key_sent_by_a_program() {
        let mut m = Machine::default();
        let mut sent = |vk, down| m.step(vk, down, &ALL, 0, true);
        assert_eq!(sent(LWIN, true), Verdict::default());
        assert_eq!(sent(LWIN, false), Verdict { swallow: false, mask: true, key: Some(Key::Win) });
        sent(LWIN, true);
        assert_eq!(sent(0x56, true), Verdict { swallow: true, mask: true, key: Some(Key::Clips) });
        sent(0x56, false);
        assert_eq!(sent(LWIN, false), Verdict { swallow: false, mask: true, key: None });
        // The next one is by hand again, and only the finger ends it.
        assert_eq!(m.step(LWIN, true, &ALL, 0, false), Verdict::default());
        assert_eq!(m.step(LWIN, false, &ALL, 0, true), Verdict::default());
        assert_eq!(m.step(LWIN, false, &ALL, 0, false).key, Some(Key::Win));
    }
    #[test]
    fn stray_win_release_does_not_open_start() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, false)]);
        assert_eq!(v[0], Verdict::default());
    }
    #[test]
    fn agree_clearing_win_suppresses_start_on_release() {
        let mut m = Machine::default();
        assert_eq!(m.step(LWIN, true, &ALL, 0, false), Verdict::default());
        // After 2s without Windows reporting Win held, agree() clears win and marks used.
        m.agree(VK_SPACE.0, Held { win: false, alt: false, shift: false, ctrl: false }, 2500);
        assert_eq!(m.step(VK_SPACE.0, true, &ALL, 2500, false), Verdict::default());
        assert_eq!(m.step(VK_SPACE.0, false, &ALL, 2510, false), Verdict::default());
        assert_eq!(m.step(LWIN, false, &ALL, 2520, false), Verdict::default());
    }
    #[test]
    fn both_win_keys_held() {
        let mut m = Machine::default();
        let v = run(&mut m, &ALL, &[(LWIN, true), (VK_RWIN.0, true), (0x33, true), (VK_RWIN.0, false), (LWIN, false)]);
        assert_eq!(v[0], Verdict::default());
        assert_eq!(v[1], Verdict::default());
        assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::App(2, false)) });
        assert_eq!(v[3], Verdict::default());
        assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None });
    }
    #[test]
    fn win_release_after_modifiers_or_without_press() {
        const CTRL: u16 = VK_LCONTROL.0;
        const SHIFT: u16 = VK_LSHIFT.0;
        // Modifiers held before Win, or Shift pressed with Win, must not open Start on Win release.
        for keys in [
            &[(CTRL, true), (LWIN, true), (LWIN, false), (CTRL, false)][..],
            &[(ALT, true), (LWIN, true), (LWIN, false), (ALT, false)][..],
            &[(SHIFT, true), (LWIN, true), (LWIN, false), (SHIFT, false)][..],
            &[(LWIN, true), (SHIFT, true), (SHIFT, false), (LWIN, false)][..],
        ] {
            assert!(run(&mut Machine::default(), &ALL, keys).iter().all(|v| v.key.is_none()));
        }
        // Win+Shift+1 still launches a new window and masks Windows Start on release, in either modifier order.
        for keys in [
            &[(LWIN, true), (SHIFT, true), (0x31, true), (0x31, false), (SHIFT, false), (LWIN, false)][..],
            &[(SHIFT, true), (LWIN, true), (0x31, true), (0x31, false), (LWIN, false), (SHIFT, false)][..],
        ] {
            let v = run(&mut Machine::default(), &ALL, keys);
            assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::App(0, true)) });
            let release = v.iter().zip(keys).find(|(_, k)| *k == &(LWIN, false)).unwrap().0;
            assert_eq!(*release, Verdict { swallow: false, mask: true, key: None });
        }
        // Alt was let go where we could not see it, over a program running as administrator.
        let mut m = Machine::default();
        m.step(ALT, true, &ALL, 0, false);
        m.agree(LWIN, Held { win: false, alt: false, shift: false, ctrl: false }, 0);
        assert_eq!(run(&mut m, &ALL, &[(LWIN, true), (LWIN, false)])[1].key, Some(Key::Win));
    }
    #[test]
    fn ctrl_esc_opens_start() {
        const CTRL: u16 = VK_LCONTROL.0;
        const ESC: u16 = VK_ESCAPE.0;
        let v = run(&mut Machine::default(), &ALL, &[(CTRL, true), (ESC, true), (ESC, true), (ESC, false), (CTRL, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::Win) });
        assert_eq!(v[2], Verdict { swallow: true, ..Default::default() }, "holding the key does not repeat");
        assert!(v[3].swallow && !v[4].swallow);
        // Ctrl+Shift+Esc stays Task Manager, and handing Win back to Windows leaves Ctrl+Esc alone.
        let v = run(&mut Machine::default(), &ALL, &[(CTRL, true), (VK_LSHIFT.0, true), (ESC, true), (ESC, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
        let v = run(&mut Machine::default(), &On { win: false, ..ALL }, &[(CTRL, true), (ESC, true), (ESC, false), (CTRL, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn everything_off_changes_nothing() {
        let off = On { win: false, alt_tab: false, volume: false, clips: false, notes: false, ..ALL };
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
        assert_eq!(m.step(0x41, true, &ALL, 0, false), Verdict::default());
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
