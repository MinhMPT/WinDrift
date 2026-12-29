//! Elevated helper bridge for global keyboard/mouse hooks across Windows UIPI boundaries.
//!
//! Main WinDrift stays `asInvoker` (Medium integrity) so OLE drag-and-drop, WinRT APIs,
//! autostart, and child app launches keep normal user permissions. When an elevated
//! (Administrator) window is in the foreground, Windows silently skips Medium-integrity
//! `WH_KEYBOARD_LL` / `WH_MOUSE_LL` hooks and drops Medium-integrity `SendInput`.
//!
//! This module runs a tiny split-privilege helper (`windrift.exe --key-hook`) at High
//! integrity over two unidirectional named pipes (`-cmd` and `-evt`). Once authorized
//! via UAC once, a locked-down Task Scheduler task (`WinDriftKeyHook`, `GRGX` only for
//! the current user SID) relaunches it silently with zero future UAC prompts.
use crate::keys::{self, Key};
use crate::util::{self, hwnd};
use crate::Post;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_GENERIC_READ, FILE_GENERIC_WRITE, OPEN_EXISTING, PIPE_ACCESS_INBOUND,
    PIPE_ACCESS_OUTBOUND,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT};
use windows::Win32::System::TaskScheduler::{
    IExecAction, IRegisteredTask, ITaskFolder, ITaskService, TaskScheduler, TASK_ACTION_EXEC, TASK_CREATE_OR_UPDATE, TASK_INSTANCES_PARALLEL, TASK_LOGON_INTERACTIVE_TOKEN, TASK_RUNLEVEL_HIGHEST,
};
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, OpenProcess, OpenProcessToken, SetEvent, SetProcessWorkingSetSize, WaitForMultipleObjects, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, EnumWindows, GetLastActivePopup, GetWindowThreadProcessId, IsIconic, PostMessageW, RegisterWindowMessageW, SendNotifyMessageW, ShowWindowAsync, SW_HIDE, SW_MINIMIZE,
    SW_RESTORE,
};

pub const TASK_NAME: &str = "WinDriftKeyHook";
pub const FRAME: usize = 32;

const PIPE_DACL: &str = "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)";

const FLAG_ACTIVE: u8 = 0x01;
const FLAG_WIN: u8 = 0x02;
const FLAG_ALT_TAB: u8 = 0x04;
const FLAG_VOLUME: u8 = 0x08;
const FLAG_CLIPS: u8 = 0x10;
const FLAG_WIN_ONLY: u8 = 0x20;
const FLAG_NOTES: u8 = 0x40;
const FLAG_THEIR_START: u8 = 0x80;

const FLAG2_SAME_APP: u8 = 0x01;
const FLAG2_SEARCH: u8 = 0x02;
const FLAG2_LOCKS: u8 = 0x04;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainToHelper {
    SetFlags { active: bool, win_only: bool, win: bool, their_start: bool, alt_tab: bool, same_app: bool, volume: bool, clips: bool, search: bool, notes: bool, locks: bool, language: u8 },
    RefreshHooks,
    FocusWindow(isize),
    ActivateWindow(isize),
    MinimizeWindow(isize),
    Paste,
    ShowDesktop,
    Shutdown,
    SetSwitching(bool),
    BroadcastTaskbarCreated,
    TrayNotify { hwnd: isize, msg: u32, wparam: usize, lparam: isize },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HelperToMain {
    Ready { elevated: bool, pid: u32 },
    Key(Key),
    Snip(u64),
}

impl MainToHelper {
    pub fn encode(&self) -> [u8; FRAME] {
        let mut b = [0u8; FRAME];
        match *self {
            MainToHelper::SetFlags { active, win_only, win, their_start, alt_tab, same_app, volume, clips, search, notes, locks, language } => {
                b[0] = 0x01;
                let mut f = 0u8;
                if active {
                    f |= FLAG_ACTIVE;
                }
                if win_only {
                    f |= FLAG_WIN_ONLY;
                }
                if win {
                    f |= FLAG_WIN;
                }
                if their_start {
                    f |= FLAG_THEIR_START;
                }
                if alt_tab {
                    f |= FLAG_ALT_TAB;
                }
                if volume {
                    f |= FLAG_VOLUME;
                }
                if clips {
                    f |= FLAG_CLIPS;
                }
                if notes {
                    f |= FLAG_NOTES;
                }
                let mut f2 = 0u8;
                if same_app {
                    f2 |= FLAG2_SAME_APP;
                }
                if search {
                    f2 |= FLAG2_SEARCH;
                }
                if locks {
                    f2 |= FLAG2_LOCKS;
                }
                b[1] = f;
                b[2] = f2;
                b[3] = language;
            }
            MainToHelper::RefreshHooks => b[0] = 0x03,
            MainToHelper::FocusWindow(h) => {
                b[0] = 0x04;
                b[8..16].copy_from_slice(&(h as i64).to_le_bytes());
            }
            MainToHelper::ActivateWindow(h) => {
                b[0] = 0x05;
                b[8..16].copy_from_slice(&(h as i64).to_le_bytes());
            }
            MainToHelper::MinimizeWindow(h) => {
                b[0] = 0x06;
                b[8..16].copy_from_slice(&(h as i64).to_le_bytes());
            }
            MainToHelper::Paste => b[0] = 0x07,
            MainToHelper::ShowDesktop => b[0] = 0x08,
            MainToHelper::Shutdown => b[0] = 0x09,
            MainToHelper::SetSwitching(on) => {
                b[0] = 0x0A;
                b[1] = on as u8;
            }
            MainToHelper::BroadcastTaskbarCreated => b[0] = 0x0B,
            MainToHelper::TrayNotify { hwnd, msg, wparam, lparam } => {
                b[0] = 0x0C;
                b[4..8].copy_from_slice(&msg.to_le_bytes());
                b[8..16].copy_from_slice(&(hwnd as i64).to_le_bytes());
                b[16..24].copy_from_slice(&(wparam as u64).to_le_bytes());
                b[24..32].copy_from_slice(&(lparam as i64).to_le_bytes());
            }
        }
        b
    }

    pub fn decode(b: &[u8; FRAME]) -> Option<Self> {
        let i64_at = |at: usize| -> Option<i64> { Some(i64::from_le_bytes(b[at..at + 8].try_into().ok()?)) };
        match b[0] {
            0x01 => {
                let f = b[1];
                let f2 = b[2];
                Some(MainToHelper::SetFlags {
                    active: f & FLAG_ACTIVE != 0,
                    win_only: f & FLAG_WIN_ONLY != 0,
                    win: f & FLAG_WIN != 0,
                    their_start: f & FLAG_THEIR_START != 0,
                    alt_tab: f & FLAG_ALT_TAB != 0,
                    same_app: f2 & FLAG2_SAME_APP != 0,
                    volume: f & FLAG_VOLUME != 0,
                    clips: f & FLAG_CLIPS != 0,
                    search: f2 & FLAG2_SEARCH != 0,
                    notes: f & FLAG_NOTES != 0,
                    locks: f2 & FLAG2_LOCKS != 0,
                    language: b[3],
                })
            }
            0x03 => Some(MainToHelper::RefreshHooks),
            0x04 => Some(MainToHelper::FocusWindow(i64_at(8)? as isize)),
            0x05 => Some(MainToHelper::ActivateWindow(i64_at(8)? as isize)),
            0x06 => Some(MainToHelper::MinimizeWindow(i64_at(8)? as isize)),
            0x07 => Some(MainToHelper::Paste),
            0x08 => Some(MainToHelper::ShowDesktop),
            0x09 => Some(MainToHelper::Shutdown),
            0x0A => Some(MainToHelper::SetSwitching(b[1] != 0)),
            0x0B => Some(MainToHelper::BroadcastTaskbarCreated),
            0x0C => {
                let u32_at = |at: usize| -> Option<u32> { Some(u32::from_le_bytes(b[at..at + 4].try_into().ok()?)) };
                let u64_at = |at: usize| -> Option<u64> { Some(u64::from_le_bytes(b[at..at + 8].try_into().ok()?)) };
                Some(MainToHelper::TrayNotify { hwnd: i64_at(8)? as isize, msg: u32_at(4)?, wparam: u64_at(16)? as usize, lparam: i64_at(24)? as isize })
            }
            _ => None,
        }
    }
}

impl HelperToMain {
    pub fn encode(&self) -> [u8; FRAME] {
        let mut b = [0u8; FRAME];
        match *self {
            HelperToMain::Ready { elevated, pid } => {
                b[0] = 0x01;
                b[1] = elevated as u8;
                b[4..8].copy_from_slice(&pid.to_le_bytes());
            }
            HelperToMain::Key(k) => {
                b[0] = 0x02;
                match k {
                    Key::Win => b[1] = 1,
                    Key::App(idx, shift) => {
                        b[1] = 2;
                        b[2] = shift as u8;
                        b[4..8].copy_from_slice(&(idx as u32).to_le_bytes());
                    }
                    Key::Quick => b[1] = 3,
                    Key::Tray => b[1] = 4,
                    Key::Search => b[1] = 5,
                    Key::System => b[1] = 6,
                    Key::Clips => b[1] = 7,
                    Key::Switch(back) => {
                        b[1] = 8;
                        b[2] = back as u8;
                    }
                    Key::SwitchDone => b[1] = 9,
                    Key::SwitchApp(back) => {
                        b[1] = 10;
                        b[2] = back as u8;
                    }
                    Key::SwitchKey(vk) => {
                        b[1] = 11;
                        b[4..6].copy_from_slice(&vk.to_le_bytes());
                    }
                    Key::VolumeUp => b[1] = 12,
                    Key::VolumeDown => b[1] = 13,
                    Key::Mute => b[1] = 14,
                    Key::Notifications => b[1] = 15,
                    Key::Sound => b[1] = 16,
                    Key::Native(vk, shift) => {
                        b[1] = 17;
                        b[2] = shift as u8;
                        b[4..6].copy_from_slice(&vk.to_le_bytes());
                    }
                    Key::Language => b[1] = 18,
                    Key::Lock(num, on) => {
                        b[1] = 19;
                        b[2] = num as u8;
                        b[3] = on as u8;
                    }
                }
            }
            HelperToMain::Snip(t) => {
                b[0] = 0x03;
                b[8..16].copy_from_slice(&t.to_le_bytes());
            }
        }
        b
    }

    pub fn decode(b: &[u8; FRAME]) -> Option<Self> {
        let u16_at = |at: usize| -> Option<u16> { Some(u16::from_le_bytes(b[at..at + 2].try_into().ok()?)) };
        let u32_at = |at: usize| -> Option<u32> { Some(u32::from_le_bytes(b[at..at + 4].try_into().ok()?)) };
        let u64_at = |at: usize| -> Option<u64> { Some(u64::from_le_bytes(b[at..at + 8].try_into().ok()?)) };
        match b[0] {
            0x01 => Some(HelperToMain::Ready { elevated: b[1] != 0, pid: u32_at(4)? }),
            0x02 => {
                let k = match b[1] {
                    1 => Key::Win,
                    2 => Key::App(u32_at(4)? as usize, b[2] != 0),
                    3 => Key::Quick,
                    4 => Key::Tray,
                    5 => Key::Search,
                    6 => Key::System,
                    7 => Key::Clips,
                    8 => Key::Switch(b[2] != 0),
                    9 => Key::SwitchDone,
                    10 => Key::SwitchApp(b[2] != 0),
                    11 => Key::SwitchKey(u16_at(4)?),
                    12 => Key::VolumeUp,
                    13 => Key::VolumeDown,
                    14 => Key::Mute,
                    15 => Key::Notifications,
                    16 => Key::Sound,
                    17 => Key::Native(u16_at(4)?, b[2] != 0),
                    18 => Key::Language,
                    19 => Key::Lock(b[2] != 0, b[3] != 0),
                    _ => return None,
                };
                Some(HelperToMain::Key(k))
            }
            0x03 => Some(HelperToMain::Snip(u64_at(8)?)),
            _ => None,
        }
    }
}

fn needs_foreground(k: Key) -> bool {
    matches!(
        k,
        Key::Win
            | Key::App(..)
            | Key::Quick
            | Key::Notifications
            | Key::Tray
            | Key::Search
            | Key::System
            | Key::Clips
            | Key::Sound
            | Key::Native(..)
            | Key::Switch(_)
            | Key::SwitchApp(_)
            | Key::SwitchDone
    )
}

/// Stable per-data-dir pipe base name.
pub fn pipe_base() -> String {
    let id = util::data_dir().to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!(r"\\.\pipe\WinDriftKeyHook-{id:016x}")
}

/// Unidirectional command (`main → helper`) and event (`helper → main`) pipe paths.
pub fn pipe_paths(base: &str) -> (String, String) {
    (format!("{base}-cmd"), format!("{base}-evt"))
}

/// Task Scheduler SDDL granting Full Access to SYSTEM and Administrators, and read/execute
/// only to the specified user SID so Medium-integrity main can trigger it with zero UAC prompt.
pub fn task_sddl(user_sid: &str) -> String {
    format!("D:(A;;FA;;;SY)(A;;FA;;;BA)(A;;GRGX;;;{user_sid})")
}

/// Check whether an existing scheduled task points at the exact current executable and pipe.
pub fn task_matches(existing_path: &str, existing_args: &str, wanted_path: &str, wanted_pipe: &str) -> bool {
    let norm = |p: &str| p.trim().trim_matches('"').to_lowercase();
    norm(existing_path) == norm(wanted_path) && existing_args.contains("--key-hook") && existing_args.contains(wanted_pipe)
}

fn current_user_sid() -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let mut needed = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
        if needed == 0 {
            let _ = CloseHandle(token);
            return None;
        }
        let mut buf = vec![0u8; needed as usize];
        let ok = GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr() as _), needed, &mut needed).is_ok();
        let _ = CloseHandle(token);
        if !ok {
            return None;
        }
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut str_sid = PWSTR::null();
        if ConvertSidToStringSidW(user.User.Sid, &mut str_sid).is_err() || str_sid.is_null() {
            return None;
        }
        let s = str_sid.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(str_sid.0 as _)));
        s
    }
}

struct SecurityDescriptor(PSECURITY_DESCRIPTOR);
impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            unsafe {
                let _ = LocalFree(Some(HLOCAL(self.0 .0)));
            }
        }
    }
}

fn pipe_security() -> Option<(SecurityDescriptor, SECURITY_ATTRIBUTES)> {
    let mut sd = PSECURITY_DESCRIPTOR::default();
    let ok = unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(PIPE_DACL), SDDL_REVISION_1, &mut sd, None) }.is_ok();
    if !ok {
        return None;
    }
    let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd.0, bInheritHandle: false.into() };
    Some((SecurityDescriptor(sd), sa))
}

/// Owned Win32 `HANDLE` that closes on drop.
struct OwnedHandle(HANDLE);
unsafe impl Send for OwnedHandle {}
impl OwnedHandle {
    fn valid(&self) -> bool {
        !self.0.is_invalid() && self.0 .0 as isize != 0
    }
    fn raw(&self) -> HANDLE {
        self.0
    }
}
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if self.valid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

fn connect_task_root() -> Result<ITaskFolder> {
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        service.Connect(&VARIANT::default(), &VARIANT::default(), &VARIANT::default(), &VARIANT::default())?;
        service.GetFolder(&BSTR::from(r"\"))
    }
}

/// Register or update the `WinDriftKeyHook` scheduled task (must be called while elevated).
pub fn register_task(exe: &Path, pipe: &str) -> bool {
    let Some(user_sid) = current_user_sid() else { return false };
    let exe_str = exe.to_string_lossy().into_owned();
    let args = format!("--key-hook --pipe \"{pipe}\"");
    let sddl = task_sddl(&user_sid);
    let go = || -> Result<()> {
        unsafe {
            let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            service.Connect(&VARIANT::default(), &VARIANT::default(), &VARIANT::default(), &VARIANT::default())?;
            let folder = service.GetFolder(&BSTR::from(r"\"))?;
            let def = service.NewTask(0)?;

            let info = def.RegistrationInfo()?;
            let _ = info.SetDescription(&BSTR::from("WinDrift elevated global keyboard shortcut helper"));
            let _ = info.SetAuthor(&BSTR::from("WinDrift"));

            let principal = def.Principal()?;
            principal.SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN)?;
            principal.SetRunLevel(TASK_RUNLEVEL_HIGHEST)?;
            let _ = principal.SetUserId(&BSTR::from(&user_sid));

            let settings = def.Settings()?;
            settings.SetAllowDemandStart(VARIANT_TRUE)?;
            settings.SetDisallowStartIfOnBatteries(VARIANT_FALSE)?;
            settings.SetStopIfGoingOnBatteries(VARIANT_FALSE)?;
            settings.SetExecutionTimeLimit(&BSTR::from("PT0S"))?;
            settings.SetMultipleInstances(TASK_INSTANCES_PARALLEL)?;
            settings.SetHidden(VARIANT_TRUE)?;

            let actions = def.Actions()?;
            let action = actions.Create(TASK_ACTION_EXEC)?;
            let exec: IExecAction = action.cast()?;
            exec.SetPath(&BSTR::from(&exe_str))?;
            exec.SetArguments(&BSTR::from(&args))?;

            let sddl_var = VARIANT::from(sddl.as_str());
            folder.RegisterTaskDefinition(&BSTR::from(TASK_NAME), &def, TASK_CREATE_OR_UPDATE.0, &VARIANT::default(), &VARIANT::default(), TASK_LOGON_INTERACTIVE_TOKEN, &sddl_var)?;
            Ok(())
        }
    };
    go().is_ok()
}

/// Try to start the elevated helper via Task Scheduler with zero UAC prompt.
/// Returns `true` only if the task exists, matches `exe` and `pipe`, and started cleanly.
pub fn try_run_task(exe: &Path, pipe: &str) -> bool {
    let exe_str = exe.to_string_lossy().into_owned();
    let go = || -> Result<bool> {
        unsafe {
            let folder = connect_task_root()?;
            let task: IRegisteredTask = folder.GetTask(&BSTR::from(TASK_NAME))?;
            let def = task.Definition()?;
            let actions = def.Actions()?;
            let mut count = 0i32;
            actions.Count(&mut count)?;
            if count < 1 {
                return Ok(false);
            }
            let exec: IExecAction = actions.get_Item(1)?.cast()?;
            let mut existing_path = BSTR::new();
            exec.Path(&mut existing_path)?;
            let mut existing_args = BSTR::new();
            exec.Arguments(&mut existing_args)?;
            if !task_matches(&existing_path.to_string(), &existing_args.to_string(), &exe_str, pipe) {
                return Ok(false);
            }
            let _ = task.Run(&VARIANT::default())?;
            Ok(true)
        }
    };
    go().unwrap_or(false)
}

/// Remove the `WinDriftKeyHook` scheduled task if present (best-effort on uninstall).
pub fn remove_task() {
    let _ = connect_task_root().and_then(|folder| unsafe { folder.DeleteTask(&BSTR::from(TASK_NAME), 0) });
}

/// Launch the elevated helper via UAC prompt once; it registers the scheduled task and serves this session.
pub fn launch_uac(exe: &Path, pipe: &str) -> bool {
    let args = format!("--key-hook --register-task --pipe \"{pipe}\"");
    unsafe { ShellExecuteW(None, w!("runas"), &HSTRING::from(exe.as_os_str()), &HSTRING::from(args), None, SW_HIDE).0 as isize > 32 }
}

fn create_server_pipes(base: &str) -> Option<(OwnedHandle, OwnedHandle)> {
    let (cmd_name, evt_name) = pipe_paths(base);
    let (_sd, sa) = pipe_security()?;
    let sa_ptr = &sa as *const SECURITY_ATTRIBUTES;
    let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT;
    unsafe {
        let cmd = CreateNamedPipeW(&HSTRING::from(cmd_name), PIPE_ACCESS_OUTBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED, mode, 1, 4096, 4096, 0, Some(sa_ptr));
        if cmd.is_invalid() {
            return None;
        }
        let cmd = OwnedHandle(cmd);
        let evt = CreateNamedPipeW(&HSTRING::from(evt_name), PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED, mode, 1, 4096, 4096, 0, Some(sa_ptr));
        if evt.is_invalid() {
            return None;
        }
        Some((cmd, OwnedHandle(evt)))
    }
}

fn connect_overlapped(pipe: HANDLE, cancel: HANDLE, timeout_ms: u32) -> bool {
    unsafe {
        let Ok(ev) = CreateEventW(None, true, false, None) else { return false };
        let ev = OwnedHandle(ev);
        let mut ov = OVERLAPPED { hEvent: ev.raw(), ..Default::default() };
        match ConnectNamedPipe(pipe, Some(&mut ov)) {
            Ok(()) => return true,
            Err(e) => {
                let code = WIN32_ERROR((e.code().0 as u32) & 0xFFFF);
                if code == ERROR_PIPE_CONNECTED {
                    return true;
                }
                if code != ERROR_IO_PENDING {
                    return false;
                }
            }
        }
        let handles = [ev.raw(), cancel];
        let wait = WaitForMultipleObjects(&handles, false, timeout_ms);
        if wait == WAIT_OBJECT_0 {
            let mut n = 0u32;
            GetOverlappedResult(pipe, &ov, &mut n, false).is_ok()
        } else {
            let _ = CancelIoEx(pipe, Some(&ov));
            let mut n = 0u32;
            let _ = GetOverlappedResult(pipe, &ov, &mut n, true);
            false
        }
    }
}

fn write_exact_overlapped(pipe: HANDLE, data: &[u8]) -> bool {
    let Ok(ev) = (unsafe { CreateEventW(None, true, false, None) }) else { return false };
    let ev = OwnedHandle(ev);
    let mut written_total = 0usize;
    while written_total < data.len() {
        let mut ov = OVERLAPPED { hEvent: ev.raw(), ..Default::default() };
        let mut n = 0u32;
        let slice = &data[written_total..];
        let res = unsafe { WriteFile(pipe, Some(slice), Some(&mut n), Some(&mut ov)) };
        match res {
            Ok(()) => {
                if n == 0 {
                    return false;
                }
                written_total += n as usize;
            }
            Err(e) => {
                let code = WIN32_ERROR((e.code().0 as u32) & 0xFFFF);
                if code != ERROR_IO_PENDING {
                    return false;
                }
                if unsafe { GetOverlappedResult(pipe, &ov, &mut n, true) }.is_err() || n == 0 {
                    return false;
                }
                written_total += n as usize;
            }
        }
    }
    true
}

fn read_exact_overlapped(pipe: HANDLE, buf: &mut [u8]) -> bool {
    let Ok(ev) = (unsafe { CreateEventW(None, true, false, None) }) else { return false };
    let ev = OwnedHandle(ev);
    let mut read_total = 0usize;
    while read_total < buf.len() {
        let mut ov = OVERLAPPED { hEvent: ev.raw(), ..Default::default() };
        let mut n = 0u32;
        let slice = &mut buf[read_total..];
        let res = unsafe { ReadFile(pipe, Some(slice), Some(&mut n), Some(&mut ov)) };
        match res {
            Ok(()) => {
                if n == 0 {
                    return false;
                }
                read_total += n as usize;
            }
            Err(e) => {
                let code = WIN32_ERROR((e.code().0 as u32) & 0xFFFF);
                if code != ERROR_IO_PENDING {
                    return false;
                }
                if unsafe { GetOverlappedResult(pipe, &ov, &mut n, true) }.is_err() || n == 0 {
                    return false;
                }
                read_total += n as usize;
            }
        }
    }
    true
}

fn write_exact_sync(pipe: HANDLE, data: &[u8]) -> bool {
    let mut written_total = 0usize;
    while written_total < data.len() {
        let mut n = 0u32;
        if unsafe { WriteFile(pipe, Some(&data[written_total..]), Some(&mut n), None) }.is_err() || n == 0 {
            return false;
        }
        written_total += n as usize;
    }
    true
}

fn read_exact_sync(pipe: HANDLE, buf: &mut [u8]) -> bool {
    let mut read_total = 0usize;
    while read_total < buf.len() {
        let mut n = 0u32;
        if unsafe { ReadFile(pipe, Some(&mut buf[read_total..]), Some(&mut n), None) }.is_err() || n == 0 {
            return false;
        }
        read_total += n as usize;
    }
    true
}

fn open_client_pipe(name: &str, access: u32, deadline: Instant) -> Option<OwnedHandle> {
    let hname = HSTRING::from(name);
    loop {
        let h = unsafe { CreateFileW(&hname, access, Default::default(), None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None) };
        if let Ok(h) = h {
            if !h.is_invalid() {
                return Some(OwnedHandle(h));
            }
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Handle to the server side of an elevated helper bridge.
pub struct Bridge {
    cmd_tx: Sender<MainToHelper>,
    cancel_ev: isize,
    closed: Arc<AtomicBool>,
}

impl Bridge {
    pub fn send(&self, msg: MainToHelper) -> bool {
        if self.closed.load(Relaxed) {
            return false;
        }
        self.cmd_tx.send(msg).is_ok()
    }

    pub fn shutdown(&self) {
        if !self.closed.swap(true, Relaxed) {
            let _ = self.cmd_tx.send(MainToHelper::Shutdown);
            unsafe {
                let _ = SetEvent(HANDLE(self.cancel_ev as _));
            }
        }
    }
}

/// Create the dual named pipes, launch the elevated helper (via Task Scheduler silently,
/// or once via UAC if permitted), verify the client is elevated, and start reader/writer threads.
pub fn spawn_bridge(
    base: String,
    allow_uac: bool,
    on_ready: impl FnOnce(u32) + Send + 'static,
    on_key: Post<Key>,
    on_snip: impl Fn(u64) + Send + Sync + 'static,
    on_disconnect: impl FnOnce(bool /*was_uac_or_connected*/) + Send + 'static,
) -> Option<Bridge> {
    let (cmd_pipe, evt_pipe) = create_server_pipes(&base)?;
    let cancel = unsafe { CreateEventW(None, true, false, None) }.ok()?;
    let cancel_raw = cancel.0 as isize;
    let cancel_owned = OwnedHandle(cancel);
    let (cmd_tx, cmd_rx) = mpsc::channel::<MainToHelper>();
    let closed = Arc::new(AtomicBool::new(false));
    let closed_bg = closed.clone();

    util::thread("key-bridge", move || {
        let exe = std::env::current_exe().unwrap_or_default();
        let mut via_task = try_run_task(&exe, &base);
        let mut timeout_ms = 3_500u32;
        if !via_task {
            if !allow_uac {
                closed_bg.store(true, Relaxed);
                on_disconnect(false);
                return;
            }
            if !launch_uac(&exe, &base) {
                closed_bg.store(true, Relaxed);
                on_disconnect(false);
                return;
            }
            timeout_ms = 15_000;
            via_task = false;
        }
        let _ = via_task;

        if !connect_overlapped(cmd_pipe.raw(), cancel_owned.raw(), timeout_ms) || !connect_overlapped(evt_pipe.raw(), cancel_owned.raw(), 3_000) {
            closed_bg.store(true, Relaxed);
            on_disconnect(false);
            return;
        }

        let mut client_pid = 0u32;
        let elevated = unsafe { GetNamedPipeClientProcessId(cmd_pipe.raw(), &mut client_pid) }.is_ok() && client_pid != 0 && crate::wins::elevated(client_pid);
        if !elevated {
            unsafe {
                let _ = DisconnectNamedPipe(cmd_pipe.raw());
                let _ = DisconnectNamedPipe(evt_pipe.raw());
            }
            closed_bg.store(true, Relaxed);
            on_disconnect(false);
            return;
        }

        // Wait for initial Ready frame before switching to active elevated mode.
        let mut first = [0u8; FRAME];
        if !read_exact_overlapped(evt_pipe.raw(), &mut first) {
            closed_bg.store(true, Relaxed);
            on_disconnect(false);
            return;
        }
        let Some(HelperToMain::Ready { elevated: true, pid }) = HelperToMain::decode(&first) else {
            closed_bg.store(true, Relaxed);
            on_disconnect(false);
            return;
        };

        let closed_writer = closed_bg.clone();
        util::thread("key-cmd", move || {
            for msg in cmd_rx {
                let bytes = msg.encode();
                if !write_exact_overlapped(cmd_pipe.raw(), &bytes) {
                    break;
                }
                if matches!(msg, MainToHelper::Shutdown) {
                    break;
                }
            }
            closed_writer.store(true, Relaxed);
            unsafe {
                let _ = DisconnectNamedPipe(cmd_pipe.raw());
            }
        });

        if closed_bg.load(Relaxed) {
            unsafe {
                let _ = DisconnectNamedPipe(evt_pipe.raw());
            }
            on_disconnect(true);
            return;
        }
        on_ready(pid);

        let mut buf = [0u8; FRAME];
        while !closed_bg.load(Relaxed) && read_exact_overlapped(evt_pipe.raw(), &mut buf) {
            if let Some(ev) = HelperToMain::decode(&buf) {
                match ev {
                    HelperToMain::Key(k) => on_key(k),
                    HelperToMain::Snip(t) => on_snip(t),
                    HelperToMain::Ready { .. } => {}
                }
            }
        }
        closed_bg.store(true, Relaxed);
        unsafe {
            let _ = DisconnectNamedPipe(evt_pipe.raw());
        }
        on_disconnect(true);
    });

    Some(Bridge { cmd_tx, cancel_ev: cancel_raw, closed })
}

fn broadcast_taskbar_created_elevated(server_pid: u32) {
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
    let mut elevated_cache = std::collections::HashMap::<u32, bool>::new();
    for w in windows {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(w, Some(&mut pid)) };
        if pid == 0 || pid == self_pid || pid == server_pid {
            continue;
        }
        let is_elevated = *elevated_cache.entry(pid).or_insert_with(|| crate::wins::elevated(pid));
        if is_elevated {
            let _ = unsafe { PostMessageW(Some(w), msg, WPARAM(0), LPARAM(0)) };
        }
    }
}

/// Entrypoint for `windrift.exe --key-hook [--register-task] [--pipe <base>]`.
pub fn run_helper(args: &[String]) {
    let mut register = false;
    let mut pipe: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--register-task" => register = true,
            "--pipe" => {
                if let Some(v) = args.get(i + 1) {
                    pipe = Some(v.clone());
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    let base = pipe.unwrap_or_else(pipe_base);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
    let exe = std::env::current_exe().unwrap_or_default();
    if register && crate::wins::elevated(std::process::id()) {
        let _ = register_task(&exe, &base);
    }

    let (cmd_name, evt_name) = pipe_paths(&base);
    let deadline = Instant::now() + Duration::from_secs(3);
    let Some(cmd_pipe) = open_client_pipe(&cmd_name, FILE_GENERIC_READ.0, deadline) else { return };
    let Some(evt_pipe) = open_client_pipe(&evt_name, FILE_GENERIC_WRITE.0, deadline) else { return };

    // Security check: verify the pipe server is the exact same executable.
    let mut server_pid = 0u32;
    if unsafe { GetNamedPipeServerProcessId(cmd_pipe.raw(), &mut server_pid) }.is_err() || server_pid == 0 {
        return;
    }
    let Some(server_path) = util::process_path(server_pid) else { return };
    if !server_path.eq_ignore_ascii_case(&exe.to_string_lossy()) {
        return;
    }

    // Dedicated writer thread: hook callbacks only enqueue onto `evt_tx` (zero blocking I/O in hook proc).
    let (evt_tx, evt_rx) = mpsc::channel::<(HelperToMain, bool)>();
    util::thread("helper-evt", move || {
        for (msg, grant_fg) in evt_rx {
            if grant_fg {
                unsafe {
                    let _ = AllowSetForegroundWindow(server_pid);
                }
            }
            let frame = msg.encode();
            if !write_exact_sync(evt_pipe.raw(), &frame) {
                break;
            }
        }
    });

    let evt_key = evt_tx.clone();
    let post_key: Post<Key> = Arc::new(move |k| {
        let _ = evt_key.send((HelperToMain::Key(k), needs_foreground(k)));
    });
    let evt_snip = evt_tx.clone();
    let post_snip: Post<u64> = Arc::new(move |t| {
        let _ = evt_snip.send((HelperToMain::Snip(t), false));
    });

    // Start hook thread paused until Main sends SetFlags { active: true }.
    let hook_tid = keys::start_helper_hooks(post_key, post_snip);

    // Watch parent process so the helper exits immediately if Main quits or crashes.
    util::thread("helper-watch", move || unsafe {
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, server_pid) {
            let _ = WaitForSingleObject(p, INFINITE);
            let _ = CloseHandle(p);
        }
        keys::quit_hook_thread(hook_tid);
        std::process::exit(0);
    });

    let _ = evt_tx.send((HelperToMain::Ready { elevated: crate::wins::elevated(std::process::id()), pid: std::process::id() }, false));

    let mut buf = [0u8; FRAME];
    while read_exact_sync(cmd_pipe.raw(), &mut buf) {
        let Some(cmd) = MainToHelper::decode(&buf) else { continue };
        match cmd {
            MainToHelper::SetFlags { active, win_only, win, their_start, alt_tab, same_app, volume, clips, search, notes, locks, language } => {
                keys::WIN_ONLY.store(win_only, Relaxed);
                keys::WIN.store(win, Relaxed);
                keys::THEIR_START.store(their_start, Relaxed);
                keys::ALT_TAB.store(alt_tab, Relaxed);
                keys::SAME_APP.store(same_app, Relaxed);
                keys::VOLUME.store(volume, Relaxed);
                keys::CLIPS.store(clips, Relaxed);
                keys::SEARCH.store(search, Relaxed);
                keys::NOTES.store(notes, Relaxed);
                keys::LOCKS.store(locks, Relaxed);
                keys::LANGUAGE.store(language, Relaxed);
                keys::set_hook_thread_active(hook_tid, active);
            }
            MainToHelper::SetSwitching(on) => {
                keys::SWITCHING.store(on, Relaxed);
            }
            MainToHelper::RefreshHooks => {
                keys::refresh_hook_thread(hook_tid);
            }
            MainToHelper::FocusWindow(h) => unsafe {
                let _ = AllowSetForegroundWindow(server_pid);
                util::foreground(hwnd(h));
                let _ = SetFocus(Some(hwnd(h)));
            },
            MainToHelper::ActivateWindow(h) => unsafe {
                let w = hwnd(h);
                if IsIconic(w).as_bool() {
                    let _ = ShowWindowAsync(w, SW_RESTORE);
                }
                util::foreground(GetLastActivePopup(w));
            },
            MainToHelper::MinimizeWindow(h) => unsafe {
                let _ = ShowWindowAsync(hwnd(h), SW_MINIMIZE);
            },
            MainToHelper::Paste => keys::send_paste_local(),
            MainToHelper::ShowDesktop => keys::send_show_desktop_local(),
            MainToHelper::Shutdown => break,
            MainToHelper::BroadcastTaskbarCreated => broadcast_taskbar_created_elevated(server_pid),
            MainToHelper::TrayNotify { hwnd: h, msg, wparam, lparam } => unsafe {
                let w = hwnd(h);
                let mut pid = 0u32;
                GetWindowThreadProcessId(w, Some(&mut pid));
                if pid != 0 {
                    let _ = AllowSetForegroundWindow(pid);
                }
                let _ = SendNotifyMessageW(w, msg, WPARAM(wparam), LPARAM(lparam));
            },
        }
    }

    keys::quit_hook_thread(hook_tid);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_protocol_round_trips_all_messages() {
        let cmds = [
            MainToHelper::SetFlags {
                active: true,
                win_only: true,
                win: true,
                their_start: false,
                alt_tab: false,
                same_app: true,
                volume: true,
                clips: false,
                search: true,
                notes: true,
                locks: true,
                language: 2,
            },
            MainToHelper::SetFlags {
                active: false,
                win_only: false,
                win: false,
                their_start: true,
                alt_tab: false,
                same_app: false,
                volume: false,
                clips: false,
                search: false,
                notes: false,
                locks: false,
                language: 0,
            },
            MainToHelper::RefreshHooks,
            MainToHelper::FocusWindow(0x1234_5678),
            MainToHelper::ActivateWindow(0x0001_0203),
            MainToHelper::MinimizeWindow(0x00FF_00AA),
            MainToHelper::Paste,
            MainToHelper::ShowDesktop,
            MainToHelper::Shutdown,
            MainToHelper::SetSwitching(true),
            MainToHelper::SetSwitching(false),
            MainToHelper::BroadcastTaskbarCreated,
            MainToHelper::TrayNotify { hwnd: -0x1234_5678, msg: 0x0414, wparam: 0x0040_0080, lparam: 0x0001_0203 },
        ];
        for c in cmds {
            assert_eq!(MainToHelper::decode(&c.encode()), Some(c));
        }

        let keys = [
            Key::Win,
            Key::App(0, false),
            Key::App(8, true),
            Key::Quick,
            Key::Notifications,
            Key::Tray,
            Key::Search,
            Key::System,
            Key::Clips,
            Key::Sound,
            Key::Switch(false),
            Key::Switch(true),
            Key::SwitchDone,
            Key::SwitchApp(false),
            Key::SwitchApp(true),
            Key::SwitchKey(0x2E),
            Key::VolumeUp,
            Key::VolumeDown,
            Key::Mute,
            Key::Language,
            Key::Lock(false, true),
            Key::Lock(true, false),
            Key::Native(0x45, false),
            Key::Native(0x53, true),
        ];
        for k in keys {
            let ev = HelperToMain::Key(k);
            assert_eq!(HelperToMain::decode(&ev.encode()), Some(ev));
        }
        for ev in [HelperToMain::Ready { elevated: true, pid: 4242 }, HelperToMain::Snip(987654321)] {
            assert_eq!(HelperToMain::decode(&ev.encode()), Some(ev));
        }
        assert_eq!(MainToHelper::decode(&[0xFF; FRAME]), None);
        assert_eq!(HelperToMain::decode(&[0xFF; FRAME]), None);
    }

    #[test]
    fn task_sddl_and_matching() {
        assert_eq!(task_sddl("S-1-5-21-1-2-3-1001"), "D:(A;;FA;;;SY)(A;;FA;;;BA)(A;;GRGX;;;S-1-5-21-1-2-3-1001)");
        let exe = r"C:\Users\me\AppData\Local\Programs\WinDrift\windrift.exe";
        let pipe = r"\\.\pipe\WinDriftKeyHook-0123456789abcdef";
        let args = format!("--key-hook --pipe \"{pipe}\"");
        assert!(task_matches(exe, &args, r"c:\users\me\appdata\local\programs\windrift\windrift.exe", pipe));
        assert!(task_matches(&format!("\"{exe}\""), &args, exe, pipe));
        assert!(!task_matches(r"D:\Old\windrift.exe", &args, exe, pipe));
        assert!(!task_matches(exe, &args, exe, r"\\.\pipe\WinDriftKeyHook-other"));
        assert!(!task_matches(exe, &format!("--pipe \"{pipe}\""), exe, pipe));
    }

    #[test]
    fn dual_pipe_ipc_round_trip_without_deadlock() {
        let base = format!(r"\\.\pipe\WinDriftKeyHook-test-{}", std::process::id());
        let (cmd_name, evt_name) = pipe_paths(&base);
        let (cmd_pipe, evt_pipe) = create_server_pipes(&base).expect("create test pipes");
        let cancel = OwnedHandle(unsafe { CreateEventW(None, true, false, None) }.unwrap());
        let cancel_raw = cancel.raw().0 as isize;

        let client = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(2);
            let cmd = open_client_pipe(&cmd_name, FILE_GENERIC_READ.0, deadline).expect("client open cmd");
            let evt = open_client_pipe(&evt_name, FILE_GENERIC_WRITE.0, deadline).expect("client open evt");

            let ready = HelperToMain::Ready { elevated: false, pid: std::process::id() }.encode();
            assert!(write_exact_sync(evt.raw(), &ready));

            let mut buf = [0u8; FRAME];
            assert!(read_exact_sync(cmd.raw(), &mut buf));
            let expected_flags = MainToHelper::SetFlags {
                active: true,
                win_only: false,
                win: true,
                their_start: false,
                alt_tab: true,
                same_app: true,
                volume: true,
                clips: true,
                search: true,
                notes: true,
                locks: false,
                language: 1,
            };
            assert_eq!(MainToHelper::decode(&buf), Some(expected_flags));

            let key_ev = HelperToMain::Key(Key::System).encode();
            assert!(write_exact_sync(evt.raw(), &key_ev));

            assert!(read_exact_sync(cmd.raw(), &mut buf));
            assert_eq!(MainToHelper::decode(&buf), Some(MainToHelper::Shutdown));
        });

        assert!(connect_overlapped(cmd_pipe.raw(), HANDLE(cancel_raw as _), 3_000));
        assert!(connect_overlapped(evt_pipe.raw(), HANDLE(cancel_raw as _), 3_000));

        let mut buf = [0u8; FRAME];
        assert!(read_exact_overlapped(evt_pipe.raw(), &mut buf));
        assert_eq!(HelperToMain::decode(&buf), Some(HelperToMain::Ready { elevated: false, pid: std::process::id() }));

        let set_flags = MainToHelper::SetFlags {
            active: true,
            win_only: false,
            win: true,
            their_start: false,
            alt_tab: true,
            same_app: true,
            volume: true,
            clips: true,
            search: true,
            notes: true,
            locks: false,
            language: 1,
        }
        .encode();
        assert!(write_exact_overlapped(cmd_pipe.raw(), &set_flags));

        assert!(read_exact_overlapped(evt_pipe.raw(), &mut buf));
        assert_eq!(HelperToMain::decode(&buf), Some(HelperToMain::Key(Key::System)));

        let shutdown = MainToHelper::Shutdown.encode();
        assert!(write_exact_overlapped(cmd_pipe.raw(), &shutdown));

        client.join().unwrap();
        // After client closes, read returns false (EOF).
        assert!(!read_exact_overlapped(evt_pipe.raw(), &mut buf));
    }
}
