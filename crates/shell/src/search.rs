//! What typing in Start finds, tuned to behave like Windows 11 Search:
//! Windows Settings first, direct paths/URIs/Run commands, Control Panel applets via `control.exe`/`mmc.exe`,
//! grouped results, and right-pane quick access links.
use crate::state::*;
use crate::ui::g;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::search::{SearchGroup, SearchTab};
use smooth_core::{calc, quickadd, search};

/// Pages of Windows settings, Control Panel applets, and system tools with English + Vietnamese accentless keywords.
/// `(display_name_en, keywords, target, glyph)`
const PAGES: &[(&str, &str, &str, char)] = &[
    ("Settings", "windows settings system preferences cai dat he thong", "ms-settings:", g::SETTINGS),
    ("Display", "screen monitor resolution scaling hdr refresh man hinh do phan giai", "ms-settings:display", g::SCREEN),
    ("Sound", "audio volume speaker microphone output input am thanh loa mic", "ms-settings:sound", g::SPEAKER),
    ("Bluetooth and devices", "bluetooth device mouse keyboard headset thiet bi tai nghe", "ms-settings:bluetooth", g::BLUETOOTH),
    ("Wi-Fi", "wifi wireless network internet mang khong day", "ms-settings:network-wifi", g::WIFI[4]),
    ("Ethernet", "lan cable wired network mang day", "ms-settings:network-ethernet", g::ETHERNET),
    ("Network and internet", "network internet connection mang ket noi", "ms-settings:network", g::NETWORK),
    ("VPN", "vpn virtual private network mang ao", "ms-settings:network-vpn", g::SHIELD),
    ("Proxy", "proxy server http socks mang", "ms-settings:network-proxy", g::GLOBE),
    ("Personalization", "personalize appearance desktop theme ca nhan hoa giao dien", "ms-settings:personalization", g::BRUSH),
    ("Themes", "theme cursor icon chu de", "ms-settings:themes", g::BRUSH),
    ("Lock screen", "lockscreen wallpaper man hinh khoa", "ms-settings:lockscreen", g::LOCK),
    ("Wallpaper", "background desktop theme hinh nen", "ms-settings:personalization-background", g::PICTURE),
    ("Colours", "color theme dark light accent mau sac giao dien", "ms-settings:personalization-colors", g::BRUSH),
    ("Fonts", "font typeface phong chu", "ms-settings:fonts", g::TEXT),
    ("Installed apps", "apps programs uninstall remove ung dung go cai dat", "ms-settings:appsfeatures", g::APPS),
    ("Default apps", "default browser file association ung dung mac dinh", "ms-settings:defaultapps", g::APPS),
    ("Startup apps", "boot startup autorun khoi dong cung windows", "ms-settings:startupapps", g::APPS),
    ("Windows Update", "update patch upgrade cap nhat", "ms-settings:windowsupdate", g::RESTART),
    ("Power and sleep", "battery power sleep energy pin nguon dien che do ngu", "ms-settings:powersleep", g::POWER),
    ("Storage", "disk space cleanup storage o dia dung luong don dep", "ms-settings:storagesense", g::DISK),
    ("Mouse", "pointer cursor scroll chuot con tro", "ms-settings:mousetouchpad", g::SETTINGS),
    ("Touchpad", "trackpad gesture ban di chuot", "ms-settings:devices-touchpad", g::SETTINGS),
    ("Keyboard", "typing layout shortcut ban phim go phim", "ms-settings:easeofaccess-keyboard", g::KEYBOARD),
    ("Language and region", "language locale keyboard region ngon ngu vung", "ms-settings:regionlanguage", g::GLOBE),
    ("Date and time", "clock timezone ntp ngay gio mui gio", "ms-settings:dateandtime", g::CLOCK),
    ("Printers and scanners", "print printer scanner may in", "ms-settings:printers", g::FILE),
    ("Accounts", "user profile microsoft account tai khoan", "ms-settings:yourinfo", g::PERSON),
    ("Privacy and security", "privacy permission security bao mat quyen rieng tu", "ms-settings:privacy", g::SHIELD),
    ("Microphone privacy", "mic microphone permission quyen mic", "ms-settings:privacy-microphone", g::MIC),
    ("Camera privacy", "webcam camera permission quyen camera", "ms-settings:privacy-webcam", g::CAMERA),
    ("Windows Security", "defender antivirus virus malware bao mat diet virus", "windowsdefender:", g::SHIELD),
    ("Notifications settings", "alerts banner do not disturb thong bao", "ms-settings:notifications", g::BELL),
    ("Clipboard settings", "copy paste history bo nho tam", "ms-settings:clipboard", g::STASH),
    ("Multitasking", "snap virtual desktop windows da nhiem", "ms-settings:multitasking", g::WINDOW),
    ("Game Mode", "gaming fps game che do choi game", "ms-settings:gaming-gamemode", g::APPS),
    ("Accessibility", "ease of access narrator magnifier tro nang", "ms-settings:easeofaccess", g::ACCESS),
    ("Recovery", "reset troubleshoot backup khoi phuc", "ms-settings:recovery", g::RESTART),
    ("Optional features", "features wsl hyper-v tinh nang tuy chon", "ms-settings:optionalfeatures", g::APPS),
    ("Developer settings", "developer mode sudo ssh lap trinh vien", "ms-settings:developers", g::CODE),
    ("Night light", "blue light warm screen anh sang xanh", "ms-settings:nightlight", g::NIGHT),
    ("Taskbar", "taskbar tray dock thanh tac vu", "ms-settings:taskbar", g::APPS),
    ("About this PC", "system specs cpu ram version thong tin may tinh", "ms-settings:about", g::INFO),
    ("Control Panel", "control panel bang dieu khien", "control.exe", g::SETTINGS),
    ("Network and Sharing Center", "network sharing center trung tam mang va chia se", "network-center:", g::NETWORK),
    ("Network connections", "ncpa.cpl ncpa adapter dns ip ket noi mang", "ncpa.cpl", g::NETWORK),
    ("Devices and Printers", "devices printers may in va thiet bi", "devices:", g::FILE),
    ("Sound Control Panel", "mmsys.cpl audio sound control panel am thanh cu", "mmsys.cpl", g::SPEAKER),
    ("System Properties", "sysdm.cpl system properties thuoc tinh he thong", "sysdm.cpl", g::INFO),
    ("Power plans", "powercfg.cpl powercfg plan battery goi nguon dien", "powercfg.cpl", g::POWER),
    ("Programs and Features", "appwiz.cpl appwiz uninstall programs go cai dat", "appwiz.cpl", g::APPS),
    ("Device Manager", "devmgmt.msc driver hardware device quan ly thiet bi", "devmgmt.msc", g::CPU),
    ("Disk Management", "diskmgmt.msc partition volume disk format quan ly o dia phan vung", "diskmgmt.msc", g::DISK),
    ("Services", "services.msc windows service daemon dich vu he thong", "services.msc", g::SETTINGS),
    ("Task Scheduler", "taskschd.msc scheduled task lap lich tac vu", "taskschd.msc", g::CLOCK),
    ("Computer Management", "compmgmt.msc quan ly may tinh", "compmgmt.msc", g::SETTINGS),
    ("Registry Editor", "regedit.exe regedit registry", "regedit.exe", g::CODE),
    ("System Information", "msinfo32.exe msinfo32 hardware specs thong tin he thong", "msinfo32.exe", g::INFO),
    ("System Configuration", "msconfig.exe msconfig boot startup cau hinh he thong", "msconfig.exe", g::SETTINGS),
    ("Environment Variables", "path env environment variable bien moi truong", "env:", g::CODE),
    ("Event Viewer", "eventvwr.msc logs crash errors nhat ky su kien", "eventvwr.msc", g::INFO),
    ("Resource Monitor", "resmon.exe resmon cpu ram disk network monitor theo doi tai nguyen", "resmon.exe", g::SPEED),
    ("Windows Firewall", "wf.msc firewall inbound outbound port tuong lua", "wf.msc", g::SHIELD),
    ("Disk Cleanup", "cleanmgr.exe cleanmgr cleanup don dep o dia", "cleanmgr.exe", g::DISK),
    ("DirectX Diagnostic", "dxdiag.exe dxdiag gpu directx chan doan", "dxdiag.exe", g::SCREEN),
    ("About Windows", "winver.exe winver version phien ban windows", "winver.exe", g::INFO),
    ("Command Prompt", "cmd.exe cmd terminal shell dong lenh", "cmd.exe", g::CODE),
    ("PowerShell", "powershell.exe ps powershell terminal shell", "powershell.exe", g::CODE),
    ("Remote Desktop", "mstsc.exe rdp mstsc remote desktop ket noi tu xa", "mstsc.exe", g::SCREEN),
];

/// Classic Windows Run tokens mapped to their safe launch target and display name.
const RUN_COMMANDS: &[(&str, &str, &str, char)] = &[
    ("control", "Control Panel", "control.exe", g::SETTINGS),
    ("ncpa.cpl", "Network connections", "ncpa.cpl", g::NETWORK),
    ("appwiz.cpl", "Programs and Features", "appwiz.cpl", g::APPS),
    ("powercfg.cpl", "Power plans", "powercfg.cpl", g::POWER),
    ("mmsys.cpl", "Sound Control Panel", "mmsys.cpl", g::SPEAKER),
    ("sysdm.cpl", "System Properties", "sysdm.cpl", g::INFO),
    ("devmgmt.msc", "Device Manager", "devmgmt.msc", g::CPU),
    ("diskmgmt.msc", "Disk Management", "diskmgmt.msc", g::DISK),
    ("services.msc", "Services", "services.msc", g::SETTINGS),
    ("eventvwr.msc", "Event Viewer", "eventvwr.msc", g::INFO),
    ("wf.msc", "Windows Firewall", "wf.msc", g::SHIELD),
    ("taskschd.msc", "Task Scheduler", "taskschd.msc", g::CLOCK),
    ("compmgmt.msc", "Computer Management", "compmgmt.msc", g::SETTINGS),
    ("cmd", "Command Prompt", "cmd.exe", g::CODE),
    ("cmd.exe", "Command Prompt", "cmd.exe", g::CODE),
    ("powershell", "PowerShell", "powershell.exe", g::CODE),
    ("powershell.exe", "PowerShell", "powershell.exe", g::CODE),
    ("regedit", "Registry Editor", "regedit.exe", g::CODE),
    ("regedit.exe", "Registry Editor", "regedit.exe", g::CODE),
    ("taskmgr", "Task Manager", "taskmgr.exe", g::SPEED),
    ("taskmgr.exe", "Task Manager", "taskmgr.exe", g::SPEED),
    ("resmon", "Resource Monitor", "resmon.exe", g::SPEED),
    ("msconfig", "System Configuration", "msconfig.exe", g::SETTINGS),
    ("cleanmgr", "Disk Cleanup", "cleanmgr.exe", g::DISK),
    ("dxdiag", "DirectX Diagnostic", "dxdiag.exe", g::SCREEN),
    ("winver", "About Windows", "winver.exe", g::INFO),
    ("mstsc", "Remote Desktop", "mstsc.exe", g::SCREEN),
    ("msinfo32", "System Information", "msinfo32.exe", g::INFO),
];

/// Convert a Windows Settings/Control Panel/MMC/tool target into a reliable `Act`
/// (always launching `.cpl` via `control.exe` and `.msc` via `mmc.exe`).
fn page_action(target: &str, admin: bool) -> Act {
    match target {
        "env:" => Act::LaunchCommand("rundll32.exe".into(), "sysdm.cpl,EditEnvironmentVariables".into(), admin),
        "devices:" => Act::LaunchCommand("control.exe".into(), "/name Microsoft.DevicesAndPrinters".into(), admin),
        "network-center:" => Act::LaunchCommand("control.exe".into(), "/name Microsoft.NetworkAndSharingCenter".into(), admin),
        t if t.to_ascii_lowercase().ends_with(".cpl") => Act::LaunchCommand("control.exe".into(), t.to_string(), admin),
        t if t.to_ascii_lowercase().ends_with(".msc") => Act::LaunchCommand("mmc.exe".into(), t.to_string(), admin),
        t if t.to_ascii_lowercase().ends_with(".exe") => Act::LaunchCommand(t.to_string(), String::new(), admin),
        t => Act::Url(t.to_string()),
    }
}

fn supports_admin(target: &str) -> bool {
    let low = target.to_ascii_lowercase();
    low.ends_with(".msc") || matches!(low.as_str(), "cmd.exe" | "powershell.exe" | "regedit.exe" | "resmon.exe" | "msconfig.exe" | "cleanmgr.exe" | "taskmgr.exe")
}

fn hit(title: &str, sub: &str, icon: IconRef, kind: &'static str, group: SearchGroup, act: Act, score: i32) -> Hit {
    Hit { title: title.into(), sub: sub.into(), icon, act, kind, group, path: String::new(), size: None, modified: None, more: vec![], quick: vec![], score }
}

/// Curated quick-access sub-pages for Windows Settings, Control Panel, and WinDrift Settings.
fn settings_quick_links(name: &str) -> Vec<(char, String, Act)> {
    let link = |gl: char, label: &'static str, target: &'static str| (gl, tr(label).to_string(), page_action(target, false));
    let page = |gl: char, label: &'static str, p: Page| (gl, tr(label).to_string(), Act::Open(What::Settings(p)));
    match name {
        "Settings" => vec![
            link(g::SCREEN, "Display", "ms-settings:display"),
            link(g::SPEAKER, "Sound", "ms-settings:sound"),
            link(g::BLUETOOTH, "Bluetooth and devices", "ms-settings:bluetooth"),
            link(g::NETWORK, "Network and internet", "ms-settings:network"),
            link(g::APPS, "Installed apps", "ms-settings:appsfeatures"),
            link(g::RESTART, "Windows Update", "ms-settings:windowsupdate"),
        ],
        "Control Panel" => vec![
            link(g::NETWORK, "Network and Sharing Center", "network-center:"),
            link(g::NETWORK, "Network connections", "ncpa.cpl"),
            link(g::FILE, "Devices and Printers", "devices:"),
            link(g::APPS, "Programs and Features", "appwiz.cpl"),
            link(g::POWER, "Power plans", "powercfg.cpl"),
            link(g::CPU, "Device Manager", "devmgmt.msc"),
        ],
        "Network and internet" => vec![
            link(g::WIFI[4], "Wi-Fi", "ms-settings:network-wifi"),
            link(g::ETHERNET, "Ethernet", "ms-settings:network-ethernet"),
            link(g::SHIELD, "VPN", "ms-settings:network-vpn"),
            link(g::GLOBE, "Proxy", "ms-settings:network-proxy"),
            link(g::NETWORK, "Network connections", "ncpa.cpl"),
        ],
        "Sound" => vec![
            link(g::SPEAKER, "Sound Control Panel", "mmsys.cpl"),
            link(g::MIC, "Microphone privacy", "ms-settings:privacy-microphone"),
            link(g::BLUETOOTH, "Bluetooth and devices", "ms-settings:bluetooth"),
            link(g::BELL, "Notifications settings", "ms-settings:notifications"),
        ],
        "Display" => vec![
            link(g::NIGHT, "Night light", "ms-settings:nightlight"),
            link(g::PICTURE, "Wallpaper", "ms-settings:personalization-background"),
            link(g::BRUSH, "Colours", "ms-settings:personalization-colors"),
            link(g::WINDOW, "Multitasking", "ms-settings:multitasking"),
        ],
        "Bluetooth and devices" => vec![
            link(g::SETTINGS, "Mouse", "ms-settings:mousetouchpad"),
            link(g::SETTINGS, "Touchpad", "ms-settings:devices-touchpad"),
            link(g::KEYBOARD, "Keyboard", "ms-settings:easeofaccess-keyboard"),
            link(g::FILE, "Printers and scanners", "ms-settings:printers"),
        ],
        "Power and sleep" => vec![link(g::POWER, "Power plans", "powercfg.cpl"), link(g::SCREEN, "Display", "ms-settings:display"), link(g::DISK, "Storage", "ms-settings:storagesense")],
        "Privacy and security" => vec![
            link(g::SHIELD, "Windows Security", "windowsdefender:"),
            link(g::SHIELD, "Windows Firewall", "wf.msc"),
            link(g::MIC, "Microphone privacy", "ms-settings:privacy-microphone"),
            link(g::CAMERA, "Camera privacy", "ms-settings:privacy-webcam"),
        ],
        "Installed apps" => vec![
            link(g::APPS, "Default apps", "ms-settings:defaultapps"),
            link(g::APPS, "Startup apps", "ms-settings:startupapps"),
            link(g::APPS, "Optional features", "ms-settings:optionalfeatures"),
            link(g::APPS, "Programs and Features", "appwiz.cpl"),
        ],
        "Storage" => vec![
            link(g::DISK, "Disk Cleanup", "cleanmgr.exe"),
            link(g::DISK, "Disk Management", "diskmgmt.msc"),
            link(g::APPS, "Installed apps", "ms-settings:appsfeatures"),
            link(g::RESTART, "Recovery", "ms-settings:recovery"),
        ],
        "WinDrift Settings" => vec![
            page(g::BRUSH, "Appearance", Page::Look),
            page(g::APPS, "Bar", Page::Bar),
            page(g::BELL, "Notifications", Page::Alerts),
            page(g::KEYBOARD, "Shortcuts", Page::Keys),
            page(g::SEARCH, "Start and search", Page::Search),
        ],
        _ => vec![],
    }
}

pub fn app_hit(st: &State, id: &str, score: i32) -> Hit {
    let key = st.cfg.bar.icons.get(id).cloned().unwrap_or(id.into());
    let game = id.starts_with("steam:");
    let mut h = hit(&st.app_name(id), "", IconRef::App(key), if game { tr("Game") } else { tr("App") }, SearchGroup::Apps, Act::Launch(id.into()), score);
    if let Some(a) = st.app(id) {
        h.path = if !a.target.is_empty() {
            a.target.clone()
        } else if !a.shortcut.is_empty() {
            a.shortcut.clone()
        } else {
            a.place.clone()
        };
    }
    h.more = with_app(st, id).concat();
    h
}

/// Where the program of an app is.
pub fn place(st: &State, id: &str) -> Option<(char, &'static str, Act)> {
    let a = st.app(id);
    let act = match a {
        // A pinned program goes by its path.
        None if id.contains(":\\") => Act::Reveal(id.into()),
        Some(a) if a.target.contains(":\\") => Act::Reveal(a.target.clone()),
        Some(a) if !a.place.is_empty() => Act::Url(a.place.clone()),
        _ => return None,
    };
    Some((g::FOLDER, tr("Open file location"), act))
}

/// Where the Start Menu shortcut of an app is; falls back to `place` when there is no `.lnk`.
pub fn start_place(st: &State, id: &str) -> Option<(char, &'static str, Act)> {
    let is_lnk = |p: &str| p.contains(":\\") && p.to_lowercase().ends_with(".lnk");
    match st.app(id) {
        Some(a) if is_lnk(&a.shortcut) => return Some((g::FOLDER, tr("Open file location"), Act::Reveal(a.shortcut.clone()))),
        Some(a) if is_lnk(&a.id) => return Some((g::FOLDER, tr("Open file location"), Act::Reveal(a.id.clone()))),
        None if is_lnk(id) => return Some((g::FOLDER, tr("Open file location"), Act::Reveal(id.into()))),
        _ => {}
    }
    place(st, id)
}

/// What else can be done with an app: to run it, to have it at hand, to be rid of it.
pub fn with_app(st: &State, id: &str) -> [Vec<(char, &'static str, Act)>; 3] {
    let mut run = vec![];
    if !id.starts_with("steam:") {
        run.push((g::SHIELD, tr("Run as administrator"), Act::Admin(id.into())));
    }
    run.extend(start_place(st, id));
    if let Some((family, _)) = id.split_once('!') {
        run.push((g::SETTINGS, tr("App settings"), Act::Url(format!("ms-settings:appsfeatures-app?{family}"))));
    }
    let mut v = vec![];
    let start = crate::views::start::pinned(st).iter().any(|p| p == id);
    v.push(if start { (g::UNPIN, tr("Unpin from Start"), Act::StartPin(id.into(), false)) } else { (g::PIN, tr("Pin to Start"), Act::StartPin(id.into(), true)) });
    let bar = st.pins().iter().any(|p| p == id);
    v.push(if bar { (g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.into())) } else { (g::PIN, tr("Pin to the bar"), Act::Pin(id.into())) });
    let gone = match st.app(id).map_or(&Remove::No, |a| &a.remove) {
        Remove::No => vec![],
        // Steam asks by itself, and the list of Windows has a button of its own.
        Remove::Steam(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Uninstall(id.into()))],
        Remove::List => vec![(g::DELETE, tr("Uninstall…"), Act::Url("ms-settings:appsfeatures".into()))],
        Remove::Package(_) | Remove::Entry(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Open(What::Menu(Menu::Uninstall(id.into()))))],
    };
    [run, v, gone]
}

/// After something was pinned or unpinned, with the results still on the screen.
pub fn pins_changed(st: &mut State) {
    let more: Vec<_> = st.results.iter().map(|h| if let Act::Launch(id) = &h.act { Some(with_app(st, id).concat()) } else { None }).collect();
    for (h, more) in st.results.iter_mut().zip(more) {
        h.more = more.unwrap_or(std::mem::take(&mut h.more));
    }
}

pub fn file_hit(query: &str, f: &smooth_platform::files::Hit, now: i64) -> Hit {
    let dir = std::path::Path::new(&f.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let score = search::score_file(query, &f.name, f.folder, f.modified, now).unwrap_or(60);
    let group = if f.folder { SearchGroup::Folders } else { SearchGroup::Documents };
    let mut h = hit(&f.name, &dir, IconRef::File(f.path.clone()), if f.folder { tr("Folder") } else { tr("File") }, group, Act::Url(f.path.clone()), score);
    h.path = f.path.clone();
    h.size = f.size;
    h.modified = f.modified;
    h.more = vec![(g::FOLDER, tr("Show in folder"), Act::Reveal(f.path.clone())), (g::COPY, tr("Copy the path"), Act::Copy(f.path.clone()))];
    h
}

/// Everything that can be answered at once. Files arrive later, from `file_hit`.
pub fn results(st: &State, query: &str) -> Vec<Hit> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let now = smooth_platform::util::now();
    let mut v = vec![];
    if let Some(x) = calc::eval(q, smooth_platform::util::decimal_comma()) {
        let s = calc::show(x);
        v.push(hit(&s, q, IconRef::Glyph(g::CALC), tr("Result"), SearchGroup::Commands, Act::Copy(s.replace(' ', "")), 1000));
    }
    if search::is_windows_uri(q) {
        v.push(hit(q, tr("Windows settings"), IconRef::Glyph(g::SETTINGS), tr("Settings"), SearchGroup::Settings, Act::Url(q.to_string()), 1040));
    }
    if let Some(expanded) = search::expand_env_path(q) {
        let p = std::path::Path::new(&expanded);
        if p.exists() {
            let folder = p.is_dir();
            let meta = std::fs::metadata(p).ok();
            let size = meta.as_ref().filter(|_| !folder).map(|m| m.len());
            let modified = meta.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| expanded.clone());
            let mut h = hit(
                &name,
                &expanded,
                IconRef::File(expanded.clone()),
                if folder { tr("Folder") } else { tr("File") },
                if folder { SearchGroup::Folders } else { SearchGroup::Documents },
                Act::Url(expanded.clone()),
                1050,
            );
            h.path = expanded.clone();
            h.size = size;
            h.modified = modified;
            h.more = vec![(g::FOLDER, tr("Show in folder"), Act::Reveal(expanded.clone())), (g::COPY, tr("Copy the path"), Act::Copy(expanded))];
            v.push(h);
        }
    }
    let q_low = q.to_ascii_lowercase();
    if let Some((_, label, target, glyph)) = RUN_COMMANDS.iter().find(|(tok, ..)| *tok == q_low) {
        let mut h = hit(tr(label), q, IconRef::Glyph(*glyph), tr("Run command"), SearchGroup::Settings, page_action(target, false), 1030);
        if supports_admin(target) {
            h.more.push((g::SHIELD, tr("Run as administrator"), page_action(target, true)));
        }
        h.quick = settings_quick_links(label);
        v.push(h);
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    if let Some(s) = quickadd::timer(q) {
        v.push(hit(&format!("{} {}", tr("Timer"), smooth_core::i18n::exact(s)), "", IconRef::Glyph(g::TIMER), tr("Command"), SearchGroup::Commands, Act::Timer(s), 990));
    }
    if let Some((name, url)) = search::shortcut(q) {
        v.push(hit(&format!("{}: {}", name, words[1..].join(" ")), "", IconRef::Glyph(g::GLOBE), tr("Web"), SearchGroup::Web, Act::Url(url), 950));
    }
    for a in &st.apps {
        if let Some(s) = search::score(q, &a.name) {
            // Something already open, pinned, or frequently launched ranks higher.
            let known = st.tasks.iter().any(|t| t.id == a.id) as i32 * 25;
            let freq = (st.usage.frecency(&a.id, now) * 28.0).min(120.0) as i32;
            v.push(app_hit(st, &a.id, s + known + freq));
        }
    }
    let commands: [(&'static str, char, Act); 13] = [
        ("WinDrift Settings", g::SETTINGS, Act::Open(What::Settings(Page::General))),
        ("Lock", g::LOCK, Act::Session(Session::Lock)),
        ("Sleep", g::MOON, Act::Session(Session::Sleep)),
        ("Restart", g::RESTART, Act::Session(Session::Restart)),
        ("Shut down", g::POWER, Act::Session(Session::ShutDown)),
        ("Sign out", g::SIGN_OUT, Act::Session(Session::SignOut)),
        ("Focus", g::FOCUS, Act::Focus),
        ("Quick settings", g::SETTINGS, Act::Open(What::Quick(Quick::Main))),
        ("Screenshot", g::PICTURE, Act::Url("ms-screenclip:".into())),
        ("Clipboard", g::STASH, Act::Open(What::Clips)),
        ("Colour picker", g::PICKER, Act::ColorPicker),
        ("Task Manager", g::SPEED, Act::LaunchCommand("taskmgr.exe".into(), String::new(), false)),
        ("Weather", g::SUN, Act::Open(What::Weather)),
    ];
    for (name, glyph, act) in commands {
        if name == "Weather" && st.weather.is_none() {
            continue;
        }
        if let Some(s) = search::score(q, tr(name)).max(search::score(q, name)) {
            let mut h = hit(tr(name), smooth_core::APP, IconRef::Glyph(glyph), tr("Command"), SearchGroup::Commands, act, s - 30);
            if name == "WinDrift Settings" {
                h.quick = settings_quick_links("WinDrift Settings");
            } else if name == "Task Manager" {
                h.more.push((g::SHIELD, tr("Run as administrator"), Act::LaunchCommand("taskmgr.exe".into(), String::new(), true)));
            }
            v.push(h);
        }
    }
    for (name, keywords, target, glyph) in PAGES {
        let title_score = search::score(q, tr(name)).max(search::score(q, name)).map(|s| s + 120);
        let kw_score = search::score(q, keywords).map(|s| s - 30);
        if let Some(s) = title_score.max(kw_score) {
            let mut h = hit(tr(name), tr("Windows settings"), IconRef::Glyph(*glyph), tr("Settings"), SearchGroup::Settings, page_action(target, false), s);
            if !target.starts_with("ms-settings:") && *target != "env:" && *target != "windowsdefender:" {
                h.sub = tr("System tool").into();
            }
            if supports_admin(target) {
                h.more.push((g::SHIELD, tr("Run as administrator"), page_action(target, true)));
            }
            h.quick = settings_quick_links(name);
            v.push(h);
        }
    }
    for w in &st.wins {
        if q.chars().count() >= 3 {
            if let Some(s) = search::score(q, &w.title).filter(|s| *s > 100) {
                let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
                v.push(hit(&w.title, &st.app_name(&id), IconRef::App(id), tr("Open window"), SearchGroup::Windows, Act::Window(w.hwnd), s - 70));
            }
        }
    }
    if let Some(u) = search::as_url(q) {
        v.push(hit(q, tr("Open in the browser"), IconRef::Glyph(g::GLOBE), tr("Web"), SearchGroup::Web, Act::Url(u), 940));
    }
    let e = st.cfg.search.engine;
    v.push(hit(q, &tr("Search with {}").replace("{}", e.name()), IconRef::Glyph(g::GLOBE), tr("Web"), SearchGroup::Web, Act::Url(e.url(q)), 40));
    sort(&mut v);
    v
}

pub fn sort(v: &mut [Hit]) {
    v.sort_by(|a, b| b.score.cmp(&a.score).then(a.title.len().cmp(&b.title.len())));
}

/// Recompute search results after the app list changed, keeping file hits that arrived earlier.
pub fn refresh(st: &State, query: &str, previous: &[Hit]) -> Vec<Hit> {
    let mut v = results(st, query);
    if !v.is_empty() {
        v.extend(previous.iter().filter(|h| matches!(h.icon, IconRef::File(_))).cloned());
        sort(&mut v);
    }
    v
}

/// A named section of results for the grouped Start search view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchSection {
    pub group: SearchGroup,
    pub items: Vec<usize>,
}

/// Group sorted `results` into sections matching the selected `SearchTab`.
pub fn sections(results: &[Hit], tab: SearchTab) -> Vec<SearchSection> {
    if results.is_empty() {
        return vec![];
    }
    let mut out = Vec::new();
    match tab {
        SearchTab::All => {
            let mut skip = None;
            if results[0].score >= 150 && !(results[0].group == SearchGroup::Web && results[0].score <= 40) {
                out.push(SearchSection { group: SearchGroup::BestMatch, items: vec![0] });
                skip = Some(0);
            }
            let mut total = out.iter().map(|s| s.items.len()).sum::<usize>();
            for grp in [SearchGroup::Settings, SearchGroup::Apps, SearchGroup::Documents, SearchGroup::Folders, SearchGroup::Commands, SearchGroup::Windows, SearchGroup::Web] {
                if total >= 30 {
                    break;
                }
                let cap = 6.min(30 - total);
                let items: Vec<usize> = results.iter().enumerate().filter(|(i, h)| Some(*i) != skip && h.group == grp).map(|(i, _)| i).take(cap).collect();
                if !items.is_empty() {
                    total += items.len();
                    out.push(SearchSection { group: grp, items });
                }
            }
        }
        SearchTab::Apps => {
            for (grp, cap) in [(SearchGroup::Apps, 20), (SearchGroup::Windows, 10)] {
                let items: Vec<usize> = results.iter().enumerate().filter(|(_, h)| h.group == grp).map(|(i, _)| i).take(cap).collect();
                if !items.is_empty() {
                    out.push(SearchSection { group: grp, items });
                }
            }
        }
        SearchTab::Documents => {
            for (grp, cap) in [(SearchGroup::Documents, 18), (SearchGroup::Folders, 12)] {
                let items: Vec<usize> = results.iter().enumerate().filter(|(_, h)| h.group == grp).map(|(i, _)| i).take(cap).collect();
                if !items.is_empty() {
                    out.push(SearchSection { group: grp, items });
                }
            }
        }
        SearchTab::Settings => {
            for (grp, cap) in [(SearchGroup::Settings, 20), (SearchGroup::Commands, 10)] {
                let items: Vec<usize> = results.iter().enumerate().filter(|(_, h)| h.group == grp).map(|(i, _)| i).take(cap).collect();
                if !items.is_empty() {
                    out.push(SearchSection { group: grp, items });
                }
            }
        }
        SearchTab::Web => {
            let items: Vec<usize> = results.iter().enumerate().filter(|(_, h)| h.group == SearchGroup::Web).map(|(i, _)| i).take(15).collect();
            if !items.is_empty() {
                out.push(SearchSection { group: SearchGroup::Web, items });
            }
        }
    }
    out
}

/// Flattened real indices into `results` in visual display order for the active tab.
pub fn visible_indices(results: &[Hit], tab: SearchTab) -> Vec<usize> {
    sections(results, tab).into_iter().flat_map(|s| s.items).collect()
}

pub fn group_label(g: SearchGroup) -> &'static str {
    match g {
        SearchGroup::BestMatch => tr("Best match"),
        SearchGroup::Apps => tr("Apps"),
        SearchGroup::Documents => tr("Documents"),
        SearchGroup::Folders => tr("Folders"),
        SearchGroup::Settings => tr("Settings"),
        SearchGroup::Commands => tr("Commands"),
        SearchGroup::Windows => tr("Open windows"),
        SearchGroup::Web => tr("Web"),
    }
}

pub fn tab_label(t: SearchTab) -> &'static str {
    match t {
        SearchTab::All => tr("All"),
        SearchTab::Apps => tr("Apps"),
        SearchTab::Documents => tr("Documents"),
        SearchTab::Settings => tr("Settings"),
        SearchTab::Web => tr("Web"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.apps = ["Notepad", "Notion", "Steam", "Calculator"].iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        st
    }
    #[test]
    fn the_obvious_answer_comes_first() {
        let st = state();
        let first = |q: &str| results(&st, q)[0].title.clone();
        assert_eq!(first("notep"), "Notepad");
        assert_eq!(first("2+2*3"), "8");
        assert_eq!(first("timer 10"), "Timer 10m");
        assert_eq!(first("hẹn giờ 10"), "Timer 10m");
        assert_eq!(first("hẹn giờ 1 giờ 30 phút"), "Timer 1h 30m");
        assert_eq!(first("yt lofi beats"), "YouTube: lofi beats");
        assert_eq!(first("rust-lang.org"), "rust-lang.org");
        assert_eq!(first("shut"), "Shut down");
        assert_eq!(first("how tall is the eiffel tower"), "how tall is the eiffel tower");
        assert!(results(&st, "  ").is_empty());
    }
    #[test]
    fn settings_returns_windows_settings_and_cpl_msc_use_proper_hosts() {
        let st = state();
        let s = results(&st, "settings");
        assert_eq!(s[0].title, "Settings");
        assert!(matches!(&s[0].act, Act::Url(u) if u == "ms-settings:"));
        assert!(s[0].quick.iter().any(|(_, l, _)| l == "Display"));

        let wd = results(&st, "windrift");
        assert!(wd.iter().any(|h| h.title == "WinDrift Settings" && matches!(h.act, Act::Open(What::Settings(Page::General)))));

        let cp = results(&st, "control panel");
        assert_eq!(cp[0].title, "Control Panel");
        for (_, label, act) in &cp[0].quick {
            if let Act::Url(u) = act {
                assert!(!u.to_ascii_lowercase().ends_with(".cpl") && !u.to_ascii_lowercase().ends_with(".msc"), "raw cpl/msc in Act::Url for {label}: {u}");
            }
        }
        assert!(cp[0].quick.iter().any(|(_, l, a)| l == "Network connections" && matches!(a, Act::LaunchCommand(p, arg, false) if p == "control.exe" && arg == "ncpa.cpl")));
        assert!(cp[0].quick.iter().any(|(_, l, a)| l == "Device Manager" && matches!(a, Act::LaunchCommand(p, arg, false) if p == "mmc.exe" && arg == "devmgmt.msc")));

        let ncpa = results(&st, "ncpa.cpl");
        assert!(matches!(&ncpa[0].act, Act::LaunchCommand(p, arg, false) if p == "control.exe" && arg == "ncpa.cpl"));
        let dev = results(&st, "devmgmt.msc");
        assert!(matches!(&dev[0].act, Act::LaunchCommand(p, arg, false) if p == "mmc.exe" && arg == "devmgmt.msc"));
        assert!(dev[0].more.iter().any(|(_, _, a)| matches!(a, Act::LaunchCommand(p, arg, true) if p == "mmc.exe" && arg == "devmgmt.msc")));
    }
    #[test]
    fn settings_outrank_apps_and_provide_quick_links() {
        let mut st = state();
        st.apps.push(smooth_platform::apps::App { id: "sound_app".into(), name: "Sound".into(), ..Default::default() });
        let res = results(&st, "sound");
        assert_eq!(res[0].group, SearchGroup::Settings);
        assert_eq!(res[0].title, "Sound");
        assert!(!res[0].quick.is_empty());

        let secs = sections(&res, SearchTab::All);
        let settings_pos = secs.iter().position(|s| s.group == SearchGroup::Settings);
        let apps_pos = secs.iter().position(|s| s.group == SearchGroup::Apps);
        if let (Some(sp), Some(ap)) = (settings_pos, apps_pos) {
            assert!(sp < ap);
        }

        // Pure app query with no matching setting still surfaces the app first.
        let note = results(&st, "notepad");
        assert_eq!(note[0].title, "Notepad");
        assert_eq!(note[0].group, SearchGroup::Apps);
    }
    #[test]
    fn grouping_tabs_and_settings_keywords() {
        let mut st = state();
        let res = results(&st, "tuong lua");
        assert!(res.iter().any(|h| h.title == "Windows Firewall" && h.group == SearchGroup::Settings));

        let mut mix = results(&st, "no");
        mix.push(file_hit(
            "no",
            &smooth_platform::files::Hit { name: "notes.txt".into(), path: r"C:\Users\me\notes.txt".into(), folder: false, size: Some(120), modified: Some(1_767_000_000) },
            1_767_000_100,
        ));
        sort(&mut mix);

        let all_secs = sections(&mix, SearchTab::All);
        assert_eq!(all_secs[0].group, SearchGroup::BestMatch);
        assert!(all_secs.iter().any(|s| s.group == SearchGroup::Documents));

        let doc_vis = visible_indices(&mix, SearchTab::Documents);
        assert!(!doc_vis.is_empty());
        assert!(doc_vis.iter().all(|&i| matches!(mix[i].group, SearchGroup::Documents | SearchGroup::Folders)));

        let web_vis = visible_indices(&mix, SearchTab::Web);
        assert!(!web_vis.is_empty());
        assert!(web_vis.iter().all(|&i| mix[i].group == SearchGroup::Web));

        // Frecency boosts frequently used app ahead of similarly named app.
        let now = smooth_platform::util::now();
        st.usage.record("notion", now, 10.0);
        let ranked = results(&st, "no");
        assert_eq!(ranked[0].title, "Notion");
    }
    #[test]
    fn pinning_from_the_results_can_be_taken_back() {
        let mut st = state();
        st.results = results(&st, "notep");
        let can = |st: &State, on: bool| st.results[0].more.iter().any(|m| matches!(&m.2, Act::StartPin(id, x) if id == "notepad" && *x == on));
        assert!(can(&st, true) && !can(&st, false));
        st.cfg.bar.start_pins = Some(vec!["notepad".into()]);
        pins_changed(&mut st);
        assert!(can(&st, false) && !can(&st, true));
        assert!(st.results.iter().filter(|h| !matches!(h.act, Act::Launch(_))).all(|h| h.more.is_empty()));
    }
    #[test]
    fn an_app_can_be_found_and_removed() {
        let mut st = state();
        let what = |st: &State, id: &str| with_app(st, id).concat().iter().map(|m| m.1).collect::<Vec<_>>();
        let (at, off) = ("Open file location", "Uninstall…");
        assert!(![at, off].iter().any(|t| what(&st, "notepad").contains(t)));
        (st.apps[0].target, st.apps[0].remove) = (r"C:\Notes\n.exe".into(), Remove::Entry(Default::default()));
        assert!([at, off].iter().all(|t| what(&st, "notepad").contains(t)));
        // Nothing goes without a question.
        assert!(with_app(&st, "notepad")[2].iter().all(|m| matches!(&m.2, Act::Open(What::Menu(Menu::Uninstall(id))) if id == "notepad")));
        (st.apps[1].id, st.apps[1].place) = ("Notion_x!App".into(), r"C:\Apps\Notion".into());
        assert!([at, "App settings"].iter().all(|t| what(&st, "Notion_x!App").contains(t)));
        assert!(what(&st, r"D:\tool.exe").contains(&at));
    }
    #[test]
    fn start_open_file_location_prefers_shortcut_over_target() {
        let reveal = |x: Option<(char, &'static str, Act)>| match x.map(|t| t.2) {
            Some(Act::Reveal(p)) => Some(p),
            _ => None,
        };
        let mut st = state();
        st.apps[0].target = r"C:\Notes\n.exe".into();
        st.apps[0].shortcut = r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Notes.lnk".into();
        assert_eq!(reveal(start_place(&st, "notepad")), Some(st.apps[0].shortcut.clone()));
        assert_eq!(reveal(place(&st, "notepad")), Some(st.apps[0].target.clone()));
        // Subfolder-merged app whose id itself is a `.lnk`.
        st.apps[2].id = r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Steam\Steam.lnk".into();
        st.apps[2].target = r"C:\Steam\steam.exe".into();
        let steam_id = st.apps[2].id.clone();
        assert_eq!(reveal(start_place(&st, &steam_id)), Some(steam_id));
        // App without `.lnk` falls back to its program/package location.
        st.apps[1].target = r"C:\Apps\Notion\Notion.exe".into();
        assert_eq!(reveal(start_place(&st, "notion")), Some(r"C:\Apps\Notion\Notion.exe".into()));
    }
    /// Reads the sources, so that no text of the interface is forgotten.
    #[test]
    fn everything_has_a_translation() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for f in std::fs::read_dir(dir).unwrap().flatten() {
                if f.path().is_dir() {
                    walk(&f.path(), out);
                } else if f.path().extension().is_some_and(|e| e == "rs") {
                    let s = std::fs::read_to_string(f.path()).unwrap();
                    out.extend(s.split("tr(\"").skip(1).filter_map(|t| Some(t[..t.find("\")")?].to_string())));
                }
            }
        }
        let mut all: Vec<String> = PAGES.iter().map(|p| p.0.to_string()).collect();
        all.extend(RUN_COMMANDS.iter().map(|p| p.1.to_string()));
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        all.retain(|t| !t.contains("\").skip"));
        assert!(all.len() > 300);
        let missing: Vec<_> = all.iter().filter(|t| !smooth_core::i18n::known(t)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
    #[test]
    fn the_web_is_always_an_option() {
        assert!(results(&state(), "zzzz").iter().any(|h| matches!(&h.act, Act::Url(u) if u.contains("zzzz"))));
    }
    #[test]
    fn refresh_drops_uninstalled_apps_and_keeps_files() {
        let mut st = state();
        let mut prev = results(&st, "notep");
        prev.push(file_hit("notep", &smooth_platform::files::Hit { name: "notes.txt".into(), path: r"C:\notes.txt".into(), folder: false, size: None, modified: None }, 0));
        st.apps.retain(|a| a.id != "notepad");
        let after = refresh(&st, "notep", &prev);
        assert!(!after.iter().any(|h| matches!(&h.act, Act::Launch(id) if id == "notepad")));
        assert!(after.iter().any(|h| matches!(&h.icon, IconRef::File(p) if p == r"C:\notes.txt")));
    }
}
