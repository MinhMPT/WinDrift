//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use crate::ask::{self, Audience, Outcome, Who};
use smooth_core::agents::{Agent, Maker};
use smooth_core::color::Color;
use smooth_core::config::{Ai, Config, Tool};
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::lyrics::{self, Song};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, read_text, Picture, StashKind};
use smooth_core::usage::{self, Plan};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Which of several answers to the same question counts. A slow one may arrive after a newer one, or after what it is
/// about was removed from the settings. Each answer carries the number of its question.
pub struct Turn(AtomicU64);
impl Turn {
    /// Another question: answers to the ones before no longer count.
    pub fn next(&self) -> u64 {
        self.0.fetch_add(1, SeqCst) + 1
    }
    pub fn counts(&self, turn: u64) -> bool {
        self.0.load(SeqCst) == turn
    }
}
pub static WEATHER: Turn = Turn(AtomicU64::new(0));
pub static TOWNS: Turn = Turn(AtomicU64::new(0));
pub static CALENDARS: Turn = Turn(AtomicU64::new(0));
pub static GITHUB: Turn = Turn(AtomicU64::new(0));
pub static DOCUMENTS: Turn = Turn(AtomicU64::new(0));

/// Everything that arrives from other threads. A number in front is the turn it belongs to.
pub enum Msg {
    /// What is pinned in the Start menu of Windows, if it tells.
    StartPins(Option<Vec<smooth_core::tasks::Shortcut>>),
    Key(os::keys::Key),
    ElevatedKeys(bool),
    Track(Option<os::media::Track>),
    LocalTrack(Option<os::media::Track>),
    LocalEnded,
    ChosenAudio(Vec<String>),
    ChosenMusicFolder(String),
    LocalLibrary(Vec<PathBuf>),
    Players(Vec<os::media::Player>),
    /// Recordings of the song with that key; `None` if nobody answered.
    Songs(String, Option<Vec<Song>>),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    /// A key has changed the brightness, or could do no more.
    Brightness(u8),
    Net(os::net::Net),
    /// A Bluetooth device has connected or left.
    Device,
    Screens(Vec<os::power::Screen>),
    Schemes((Option<os::power::Mode>, Vec<os::power::Plan>)),
    InUse(os::privacy::InUse),
    /// Windows is in Xbox mode, or no longer.
    Xbox(bool),
    Keyboard(os::keyboard::Now),
    Desks(os::desks::Desks),
    Notes(os::notify::Event),
    Tray(os::tray::Event),
    Numbers(os::badges::Numbers),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    /// Pictures dropped on the bar that were no files, and the text that came with them.
    Brought(Vec<Copied>, Option<String>),
    Downloads(Vec<smooth_core::downloads::DownloadItem>),
    /// Can Windows read words in pictures?
    Reads(bool),
    /// The words in a picture, or what went wrong.
    Words(Result<String, String>),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    /// Nobody was there to hear of the click on a notification of that app.
    Unheard(String),
    /// An app with that name could not open what was dropped on it.
    NotOpened(String),
    /// To be pinned to the bar behind that app, or first of all.
    Dropped(Vec<smooth_core::tasks::Shortcut>, Option<String>),
    /// A file that could not be written.
    NotSaved(PathBuf),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// Something was written in our own folder, by us or by somebody else.
    DataChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<smooth_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    /// The last files of the app whose menu was opened.
    Documents(u64, Vec<String>),
    Files(String, Vec<os::files::Hit>),
    Weather(u64, Option<Weather>),
    Towns(u64, Vec<Town>),
    /// Latitude and longitude of this computer, if Windows tells.
    Here(u64, Option<(f64, f64)>),
    Events(u64, Vec<Event>),
    Github(u64, Vec<(Date, u8, u32)>),
    Limits(Vec<Plan>, Found),
    /// One of the programs has answered, or a file with limits was written.
    MoreLimits,
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    Updated(Result<(), String>),
    /// The agents of a program, if they could be read, and the files that tell about them where they are not always the same.
    Agents(Maker, Option<Vec<Agent>>, Vec<PathBuf>),
    /// The desktop picture of every screen, the accent colour of the main one, and blurred pictures for the glass.
    Wallpaper(Vec<(isize, Pixels)>, Option<Color>, Vec<(isize, Pixels)>),
    /// The wallpaper may have changed.
    DesktopChanged,
    Wallpapers(Vec<String>),
    ChosenIcon(String, String),
    /// The drives that can be pulled out.
    Drives(Vec<os::drives::Drive>),
    /// Whether that one may be pulled out now.
    Ejected(os::drives::Drive, bool),
    /// What is in the recycle bin now.
    Recycled(String),
    ChosenTool(Tool, String),
    /// The settings are in the file the user chose, or what went wrong.
    Kept(Result<(), String>),
    /// Settings from such a file; `None` if there are none in it.
    Loaded(Option<Box<Config>>),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<(String, Option<isize>)>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<(String, Option<isize>)>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok((key, window)) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key, window);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String, window: Option<isize>) {
        let _ = self.0.send((key, window));
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let (reader, mut sequence) = (os::clipboard::reader(), 0);
        while rx.recv().is_ok() {
            // Some programs clear it first and open it again to fill it, and would find us in the way.
            std::thread::sleep(Duration::from_millis(20));
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let shot = || is_shot(&from, os::keys::since_snip());
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_changed(reader, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, shot()),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), shot()),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// Keep pictures that came as the bytes of a file. Whatever cannot be read is left out.
pub fn bring(link: &Link, pictures: Vec<Vec<u8>>, text: Option<String>) {
    let link = link.clone();
    thread("bring", move || {
        let one = |b: &Vec<u8>| {
            let png = b.starts_with(b"\x89PNG").then_some(&b[..]);
            // Never a screenshot, whatever was pressed a moment ago.
            keep_picture(&os::image::decode(b, 0).ok()?, png, false)
        };
        link.send(Msg::Brought(pictures.iter().filter_map(one).collect(), text));
    });
}
/// Hash of image dimensions and RGB channels only (ignoring alpha so CF_DIB and PNG match).
fn rgb_hash(p: &Pixels) -> u64 {
    let mut h = (p.w as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (p.h as u64);
    for px in p.bgra.as_chunks::<4>().0 {
        let rgb = u32::from_le_bytes([px[0], px[1], px[2], 0]) as u64;
        h = (h.rotate_left(5) ^ rgb).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    h
}

/// Find a recent `.png` in `dir` matching `(target_w, target_h, target_hash)`.
/// Checks at most the 5 newest candidates within `max_age` of `now` (allowing up to 2s clock skew ahead).
fn find_matching_screenshot(
    dir: &Path,
    target_w: u32,
    target_h: u32,
    target_hash: u64,
    now: std::time::SystemTime,
    max_age: Duration,
    decode: impl Fn(&Path) -> Option<(u32, u32, u64)>,
) -> Option<(PathBuf, u64)> {
    let mut cands: Vec<(std::time::SystemTime, PathBuf, u64)> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")) {
                return None;
            }
            let meta = e.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            let mtime = meta.modified().ok()?;
            let recent = match now.duration_since(mtime) {
                Ok(age) => age <= max_age,
                Err(err) => err.duration() <= Duration::from_secs(2),
            };
            recent.then_some((mtime, p, meta.len()))
        })
        .collect();
    cands.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (_, path, bytes) in cands.into_iter().take(5) {
        if let Some((w, h, hash)) = decode(&path) {
            if w == target_w && h == target_h && hash == target_hash {
                return Some((path, bytes));
            }
        }
    }
    None
}

/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. Screenshots saved by Windows into `Pictures\Screenshots` are
/// referenced directly instead of duplicated into `stash/`.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, shot: bool) -> Option<Copied> {
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    let small = || shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32));
    if shot {
        if let Some(shots_dir) = os::util::screenshots_dir() {
            let target_hash = rgb_hash(p);
            for wait in [0u64, 80, 160, 250] {
                if wait > 0 {
                    std::thread::sleep(Duration::from_millis(wait));
                }
                let matched = find_matching_screenshot(&shots_dir, p.w, p.h, target_hash, std::time::SystemTime::now(), Duration::from_secs(15), |path| {
                    let px = os::image::load(&path.to_string_lossy(), 0).ok()?;
                    Some((px.w, px.h, rgb_hash(&px)))
                });
                if let Some((orig, bytes)) = matched {
                    return Some(Copied { picture: Some(Picture { w: p.w, h: p.h, bytes, shot: true }), small: small(), kind: StashKind::Image(orig.to_string_lossy().into_owned()) });
                }
            }
        }
    }
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = Some(old).filter(|o| o.exists()).or_else(there).unwrap_or_else(|| {
        let what = if shot { tr("Screenshot") } else { tr("Picture") };
        own.join(format!("{what} {}.png", date::stamp(os::util::local_now())))
    });
    let bytes = match os::vault::read(&path) {
        Ok(b) => b.len(),
        // Not there yet, or sealed with a key that is gone.
        Err(_) => {
            let b = png.map_or_else(|| os::image::png(p), |b| Ok(b.to_vec())).ok()?;
            let n = b.len();
            smooth_core::store::write_atomic(&path, &os::vault::seal(b)).ok()?;
            n
        }
    };
    Some(Copied { picture: Some(Picture { w: p.w, h: p.h, bytes: bytes as u64, shot }), small: small(), kind: StashKind::Image(path.to_string_lossy().into_owned()) })
}

pub fn reads(link: &Link) {
    let link = link.clone();
    thread("reads", move || link.send(Msg::Reads(os::ocr::ready())));
}
pub fn words(link: &Link, path: String) {
    let link = link.clone();
    thread("words", move || link.send(Msg::Words(os::ocr::read(&path).map(|l| read_text(&l)).map_err(|e| e.message()))));
}

/// Measures the computer when asked. `None`: nobody looks any more.
pub fn stats(link: &Link) -> Sender<Option<os::stats::Ask>> {
    let (tx, rx) = channel::<Option<os::stats::Ask>>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut ask) = rx.recv() {
            while let Ok(next) = rx.try_recv() {
                ask = next;
            }
            let Some(ask) = ask else {
                s.rest();
                continue;
            };
            let now = s.sample(&ask);
            let list = match &ask.top {
                Some((by, windows)) => Some(s.top(6, *by, windows)),
                None => {
                    s.clear_top();
                    None
                }
            };
            link.send(Msg::Stats(now, list));
        }
    });
    tx
}

static APPS: AtomicU64 = AtomicU64::new(0);
/// `folders`: also those of the Start menu.
pub fn apps(link: &Link, folders: bool) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        // Always populate Start menu `.lnk` subfolders & shortcut paths (exact match with `previous`)
        // so Category cards and "Open file location" work regardless of `search.folders`.
        let _ = folders;
        os::apps::sort_into_folders(&mut v);
        let games = os::apps::steam();
        fn key(a: &os::apps::App) -> (&str, &str) {
            (&a.id, &a.name)
        }
        let shortcuts = smooth_core::tasks::steam_shortcuts(v.iter().map(key), games.iter().map(key));
        for (g, shortcut) in games.into_iter().zip(shortcuts) {
            // Keep the Start shortcut and let the manifest supply the game folder.
            if let Some(i) = shortcut {
                let a = &mut v[i];
                if a.id == g.id && a.place.is_empty() {
                    a.place = g.place;
                }
            } else {
                v.push(g);
            }
        }
        v.sort_by_cached_key(|a| smooth_core::search::plain(&a.name));
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Apps(v));
        }
    });
}
pub fn drives(link: &Link) {
    let link = link.clone();
    thread("drives", move || link.send(Msg::Drives(os::drives::list())));
}
pub fn eject(link: &Link, d: os::drives::Drive) {
    let link = link.clone();
    thread("eject", move || {
        let done = os::drives::eject(&d);
        link.send(Msg::Ejected(d, done));
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
/// Ask Windows what is pinned in its Start menu.
pub fn start_pins(link: &Link) {
    let link = link.clone();
    thread("start-pins", move || link.send(Msg::StartPins(os::apps::start_pins())));
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn documents(link: &Link, id: String) {
    let (link, turn) = (link.clone(), DOCUMENTS.next());
    thread("documents", move || link.send(Msg::Documents(turn, os::jumps::recent(&id))));
}
/// Without this one, and with the next in its place.
pub fn forget_recent(link: &Link, path: String) {
    let link = link.clone();
    thread("recent", move || {
        os::apps::forget_recent(&path);
        link.send(Msg::Recent(os::apps::recent(6)))
    });
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
/// `everything`: ask the program of that name first, if it runs.
pub fn files(link: &Link, query: String, everything: bool) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        // Something else may be typed in the meantime.
        let current = || QUERY.load(SeqCst) == turn;
        if let Some(hits) = everything.then(|| os::files::everything(&query, MAX)).flatten() {
            if current() {
                link.send(Msg::Files(query, hits));
            }
            return;
        }
        let mut hits = os::files::quick_local(&query, MAX);
        let idx = os::files::search(&query, MAX).unwrap_or_default();
        for h in idx {
            if hits.len() >= MAX {
                break;
            }
            if !hits.iter().any(|x| x.path.eq_ignore_ascii_case(&h.path)) {
                hits.push(h);
            }
        }
        if current() && !hits.is_empty() {
            link.send(Msg::Files(query.clone(), hits.clone()));
        }
        if hits.len() < MAX && current() {
            let more = os::files::elsewhere(&query, MAX - hits.len());
            if !more.is_empty() && current() {
                hits.extend(more);
                link.send(Msg::Files(query, hits));
            }
        }
    });
}

pub fn weather(link: &Link, t: &Town, air: bool) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,uv_index_max,sunrise,sunset&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let air = air.then(|| format!("https://air-quality-api.open-meteo.com/v1/air-quality?latitude={:.3}&longitude={:.3}&current=european_aqi,us_aqi", t.lat, t.lon));
    let (link, turn) = (link.clone(), WEATHER.next());
    thread("weather", move || {
        let mut w = os::web::get(&url).ok().and_then(|j| feeds::weather(&j));
        if let (Some(w), Some(air)) = (&mut w, air) {
            w.air = os::web::get(&air).ok().and_then(|j| feeds::air(&j));
        }
        link.send(Msg::Weather(turn, w))
    });
}
pub fn songs(link: &Link, key: String, url: String) {
    let link = link.clone();
    thread("lyrics", move || {
        let found = match os::web::get(&url) {
            Ok(j) => Some(lyrics::songs(&j)),
            Err(e) if os::web::missing(&e) => Some(vec![]),
            Err(_) => None,
        };
        link.send(Msg::Songs(key, found))
    });
}
pub fn towns(link: &Link, name: &str) {
    // It knows `zh`, but not `zh-tw`.
    let lang = smooth_core::i18n::language_code().split('-').next().unwrap_or("en");
    let (link, turn, names) = (link.clone(), TOWNS.next(), feeds::town_names(name));
    thread("towns", move || {
        let ask = |name: &String| {
            let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=50&language={lang}&name={}", smooth_core::search::encode(name));
            Some(feeds::towns(&os::web::get(&url).ok()?, name)).filter(|t| !t.is_empty())
        };
        link.send(Msg::Towns(turn, names.iter().find_map(ask).unwrap_or_default()));
    });
}
pub fn here(link: &Link) {
    let (link, turn) = (link.clone(), TOWNS.next());
    thread("here", move || link.send(Msg::Here(turn, os::place::here().ok())));
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    // Many years of appointments can be longer than other documents.
    const LARGEST: usize = 32 << 20;
    let (link, turn) = (link.clone(), CALENDARS.next());
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let local = std::path::Path::new(u).is_file();
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = if local {
                ics::read_file(std::path::Path::new(u), LARGEST).unwrap_or_default()
            } else {
                match os::web::get_up_to(u, LARGEST) {
                    Ok(t) if ics::whole(&t) => {
                        let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
                        t
                    }
                    _ => std::fs::read_to_string(&copy).unwrap_or_default(),
                }
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(turn, all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let (link, turn) = (link.clone(), GITHUB.next());
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(turn, feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it about an account; the usual one has no name.
pub fn claude_file(account: &str) -> PathBuf {
    data_dir().join(if account.is_empty() { "claude.json".into() } else { format!("claude-{account}.json") })
}
fn age(p: &Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// A change to local sign-in state can mean a different account.
    pub codex_since: Option<i64>,
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// The same for Orca.
    pub orca: Option<usize>,
    /// The Claude app writes its limits down here.
    pub claude: bool,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
    /// GitHub Copilot has been used on this PC, and OpenCode.
    pub copilot: bool,
    pub opencode: bool,
    /// What came of asking Claude Code and Codex.
    pub asked: [Outcome; 2],
    /// Detected Antigravity installations on this machine.
    pub antigravity: AntigravityInstalled,
    /// Number of quota plans read from Antigravity.
    pub antigravity_plans: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AntigravityInstalled {
    pub app: bool,
    pub cli: bool,
    pub ide: bool,
    pub vscode: bool,
    pub cli_exe: Option<PathBuf>,
}

/// Detect which Antigravity surfaces are installed on this machine (no tokens read).
pub fn detect_antigravity(custom: &str) -> AntigravityInstalled {
    let env_path = |var: &str, sub: &str| std::env::var_os(var).map(|v| PathBuf::from(v).join(sub));
    let custom = custom.trim().trim_matches('"');
    let custom_exe = (!custom.is_empty()).then(|| PathBuf::from(custom)).filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")));
    let local_agy = env_path("LOCALAPPDATA", r"agy\bin\agy.exe").filter(|p| p.is_file());
    let path_agy = std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("agy.exe")).find(|f| f.is_file()));
    let cli_exe = custom_exe.or(local_agy).or(path_agy);
    let cli = cli_exe.is_some();

    let app = [env_path("LOCALAPPDATA", "antigravity"), env_path("APPDATA", "antigravity"), env_path("USERPROFILE", r".gemini\antigravity")].into_iter().flatten().any(|p| p.is_dir());

    let ide = [env_path("LOCALAPPDATA", r"Programs\Antigravity"), env_path("ProgramFiles", "Antigravity"), env_path("APPDATA", "Antigravity IDE")].into_iter().flatten().any(|p| p.is_dir());

    let vscode = [env_path("USERPROFILE", r".vscode\extensions"), env_path("USERPROFILE", r".vscode-insiders\extensions")]
        .into_iter()
        .flatten()
        .any(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().to_lowercase().starts_with("google.google-antigravity-")));

    AntigravityInstalled { app, cli, ide, vscode, cli_exe }
}

/// Read Antigravity quota via a user-supplied JSON file or the official `agy usage --json` command.
fn antigravity(cfg: &Ai, detected: &AntigravityInstalled) -> Vec<Plan> {
    if !cfg.antigravity_enabled() {
        return vec![];
    }
    let custom = cfg.antigravity_path.trim().trim_matches('"');
    if !custom.is_empty() {
        let p = PathBuf::from(custom);
        if p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
            let Ok(text) = std::fs::read_to_string(&p) else { return vec![] };
            let seen = age(&p).unwrap_or_else(os::util::now);
            let parsed = usage::antigravity(&text, seen, cfg.antigravity_display);
            return if parsed.is_empty() { usage::own(&text, custom, seen) } else { parsed };
        }
    }
    let Some(exe) = detected.cli_exe.as_ref() else { return vec![] };
    let (json, seen) = run_agy_usage(exe);
    if json.is_empty() {
        return vec![];
    }
    usage::antigravity(&json, seen, cfg.antigravity_display)
}

/// Cache `agy usage --json` output for 120 seconds so periodic ticks stay light.
fn run_agy_usage(exe: &Path) -> (String, i64) {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use windows::Win32::System::Threading::CREATE_NO_WINDOW;

    static CACHE: Mutex<Option<(Instant, PathBuf, String, i64)>> = Mutex::new(None);
    {
        let c = CACHE.lock().unwrap();
        if let Some((at, path, text, seen)) = &*c {
            if path == exe && at.elapsed().as_secs() < 120 {
                return (text.clone(), *seen);
            }
        }
    }
    let mut cmd = Command::new(exe);
    cmd.args(["usage", "--json"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0);
    let Ok(mut child) = cmd.spawn() else { return (String::new(), 0) };
    let mut stdout = child.stdout.take();
    let deadline = Instant::now() + Duration::from_secs(8);
    let mut ok = false;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                ok = status.success();
                break;
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    let mut buf = String::new();
    if ok {
        if let Some(mut s) = stdout.take() {
            let _ = s.read_to_string(&mut buf);
        }
    }
    let seen = os::util::now();
    *CACHE.lock().unwrap() = Some((Instant::now(), exe.to_path_buf(), buf.clone(), seen));
    (buf, seen)
}

pub fn agents(link: &Link, by: Maker) {
    let link = link.clone();
    thread("agents", move || {
        let (all, files) = match by {
            Maker::T3 => (os::agents::root().and_then(|r| os::agents::read(&r)).map(|r| smooth_core::agents::agents(&r, by)), vec![]),
            Maker::OpenCode => (os::opencode::database().and_then(|f| os::opencode::read(&f)).map(|r| smooth_core::agents::agents(&r, by)), vec![]),
            Maker::Copilot => os::copilot::root().map(|r| os::copilot::read(&r)).map_or((None, vec![]), |(all, files)| (Some(all), files)),
        };
        link.send(Msg::Agents(by, all, files));
    });
}
/// Tells the limits, and asks the programs themselves if what they left is old and somebody would see the answer.
pub fn limits(link: &Link, cfg: &Ai, by: Audience) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let Some((all, found)) = read_limits(&cfg) else { return };
        let seen = |id: &str| all.iter().find(|p| p.id == id).map(|p| p.seen);
        let asks = [(Who::Claude, cfg.claude && cfg.ask_claude, seen("claude")), (Who::Codex, cfg.codex && cfg.ask_codex, seen("codex"))];
        // Nobody waits for the answers.
        link.send(Msg::Limits(all, found));
        let mut new = false;
        for (who, wanted, seen) in asks {
            if wanted {
                new |= ask::ask(who, seen, by);
            } else {
                ask::forget(who);
            }
        }
        if new {
            link.send(Msg::MoreLimits);
        }
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name. `None` if somebody signed in meanwhile.
fn read_limits(cfg: &Ai) -> Option<(Vec<Plan>, Found)> {
    let app = claude_app_file();
    let claude = app.is_some();
    let mut all = vec![];
    if cfg.claude {
        // An account nobody has used for a month is probably gone.
        let recent = os::util::now() - 30 * 86400;
        let told = smooth_core::store::claude_files(&data_dir()).into_iter().filter_map(|(account, f)| usage::claude_of(&account, &os::util::read(&f)?, age(&f)?));
        all.extend(told.filter(|p| p.id == "claude" || p.seen > recent));
        all.extend(app.and_then(claude_app));
        all.extend(ask::known(Who::Claude).0.filter(|_| cfg.ask_claude));
    }
    let home = cfg.codex.then(codex_home).flatten();
    let since = || age(&home.as_ref()?.join("auth.json"));
    let codex_since = since();
    if let Some(home) = &home {
        all.extend(codex(home.join("sessions"), codex_since));
        let (asked, _) = ask::known(Who::Codex);
        if asked.as_ref().is_some_and(|p| codex_since.is_some_and(|t| p.seen < t)) {
            ask::forget(Who::Codex);
        } else {
            all.extend(asked.filter(|_| cfg.ask_codex));
        }
    }
    let files = os::agents::limits(cfg.t3);
    let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|t| usage::t3(t)).collect();
    // It reads all accounts together, so one that stayed behind was removed there.
    let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
    t3.retain(|p| p.seen > newest - 86400);
    let orca = orca_file().map(|f| if cfg.orca { orca(f) } else { vec![] });
    let mut found = Found {
        codex_since,
        t3: files.map(|_| t3.len()),
        orca: orca.as_ref().map(Vec::len),
        claude,
        own: vec![],
        copilot: os::copilot::root().is_some(),
        opencode: os::opencode::database().is_some(),
        asked: [Who::Claude, Who::Codex].map(|w| ask::known(w).1),
        antigravity: detect_antigravity(&cfg.antigravity_path),
        antigravity_plans: 0,
    };
    let agy = antigravity(cfg, &found.antigravity);
    found.antigravity_plans = agy.len();
    all.extend(agy);
    all.extend(t3);
    all.extend(orca.into_iter().flatten());
    for s in &cfg.sources {
        let own = match s.starts_with("https://") {
            true => usage::own(&fetched(s), s, os::util::now()),
            false => os::util::read(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
        };
        found.own.push(own.len());
        all.extend(own);
    }
    // A slow custom source may have kept this worker alive across an account switch.
    (since() == codex_since).then(|| (usage::in_order(usage::merge(all)), found))
}
/// Tells when a file with limits of one's own changes, for as long as the answer is kept. Others may be written all the time next to it.
pub fn watch_source(link: &Link, path: &str) -> Option<os::files::Watch> {
    let (link, path) = (link.clone(), PathBuf::from(path));
    let dir = path.parent()?.to_path_buf();
    let written = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    let mut last = written(&path);
    os::files::watch(&dir, move || {
        let now = written(&path);
        if now != std::mem::replace(&mut last, now) {
            link.send(Msg::MoreLimits);
        }
    })
}
/// A page that was asked for before.
struct Page {
    url: String,
    text: String,
    /// When it came. `None` while somebody is still waiting for it.
    at: Option<Instant>,
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<Page>> = Mutex::new(vec![]);
    kept(&KEPT, url, || os::web::get(url).unwrap_or_default())
}
/// Nobody waits for a page that somebody else is fetching: a server may take very long, and the other limits have nothing to do with it.
fn kept(pages: &Mutex<Vec<Page>>, url: &str, get: impl FnOnce() -> String) -> String {
    {
        let mut pages = pages.lock().unwrap();
        match pages.iter_mut().find(|p| p.url == url) {
            Some(p) if p.at.is_none_or(|t| t.elapsed().as_secs() < 290) => return p.text.clone(),
            Some(p) => p.at = None,
            None => pages.push(Page { url: url.into(), text: String::new(), at: None }),
        }
    }
    let text = get();
    if let Some(p) = pages.lock().unwrap().iter_mut().find(|p| p.url == url) {
        (p.text, p.at) = (text.clone(), Some(Instant::now()));
    }
    text
}
type Dated = (std::time::SystemTime, PathBuf);
fn orca_file() -> Option<Dated> {
    let f = PathBuf::from(std::env::var_os("APPDATA")?).join(r"orca\orca-usage-readings.json");
    Some((f.metadata().ok()?.modified().ok()?, f))
}
/// It keeps many readings, so they are only gone through again when there are new ones.
fn orca(f: Dated) -> Vec<Plan> {
    static KEPT: Mutex<Option<(Dated, Vec<Plan>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    match &*kept {
        Some((of, plans)) if *of == f => plans.clone(),
        _ => {
            let plans = os::util::read(&f.1).map(|t| usage::orca(&t)).unwrap_or_default();
            kept.insert((f, plans)).1.clone()
        }
    }
}
/// In the folder of the Claude app: there is one for each edition of it, including MSIX packages.
fn claude_app_file() -> Option<Dated> {
    let dir = |v: &str| std::env::var_os(v).map(PathBuf::from);
    claude_app_file_in(dir("LOCALAPPDATA").as_deref(), dir("APPDATA").as_deref())
}
fn claude_app_file_in(local: Option<&Path>, roaming: Option<&Path>) -> Option<Dated> {
    const NAME: &str = "plan-usage-history.json";
    let editions = local.into_iter().flat_map(|d| std::fs::read_dir(d.join("Claude-Data")).into_iter().flatten().flatten().map(|e| e.path()));
    let msix = local.into_iter().flat_map(|d| {
        std::fs::read_dir(d.join("Packages"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().starts_with("claude_"))
            .map(|e| e.path().join(r"LocalCache\Roaming\Claude"))
    });
    let files = editions.chain(msix).chain(roaming.map(|d| d.join("Claude"))).map(|d| d.join(NAME));
    files.filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f))).max_by_key(|f| f.0)
}
fn claude_app(f: Dated) -> Option<Plan> {
    // It is written a few times an hour and looked at more often.
    static KEPT: Mutex<Option<(Dated, String)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if kept.as_ref().is_none_or(|k| k.0 != f) {
        let text = os::util::read(&f.1)?;
        *kept = Some((f, text));
    }
    usage::claude_app(&kept.as_ref()?.1, os::util::now())
}
fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME").filter(|p| !p.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".codex")))
}
fn codex(root: PathBuf, since: Option<i64>) -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.truncate(12);
    // Nothing has to be read again while none of them has grown.
    type Seen = (Option<i64>, Vec<(PathBuf, u64)>);
    static KEPT: Mutex<Option<(Seen, Option<Plan>)>> = Mutex::new(None);
    let seen = (since, files.iter().map(|(_, f)| (f.clone(), f.metadata().map_or(0, |m| m.len()))).collect());
    let mut kept = KEPT.lock().unwrap();
    if let Some((_, plan)) = kept.as_ref().filter(|k| k.0 == seen) {
        return plan.clone();
    }
    let plan = usage::newest_codex(&files, since, |f| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.take(512 << 10).read_to_end(&mut b).ok()?;
        Some(b)
    });
    *kept = Some((seen, plan.clone()));
    plan
}

static LOOK: AtomicU64 = AtomicU64::new(0);
/// The longer side of the small picture of a desktop.
const SMALL: f32 = 480.0;
/// `screens`: all with a bar, the main one first, as id, x, y, width, height. `blur`: whether the glass needs pictures too.
pub fn wallpaper(link: &Link, screens: Vec<(isize, i32, i32, i32, i32)>, blur: bool) {
    let link = link.clone();
    let turn = LOOK.fetch_add(1, SeqCst) + 1;
    thread("wallpaper", move || {
        let (mut small, mut accent, mut blurred) = (vec![], None, vec![]);
        for (id, x, y, w, h) in screens {
            let now = os::wallpaper::current(x + w / 2, y + h / 2);
            let k = SMALL / w.max(h).max(1) as f32;
            let p = os::wallpaper::pixels(&now, ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
            if small.is_empty() {
                accent = smooth_core::color::accent(&p.rgba());
            }
            small.push((id, p));
            if blur {
                let mut p = os::wallpaper::pixels(&now, (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(9);
                blurred.push((id, p));
            }
        }
        // Drop the result if a newer check has started.
        if LOOK.load(SeqCst) == turn {
            link.send(Msg::Wallpaper(small, accent, blurred));
        }
    });
}

/// Let the user choose local audio file(s) for the built-in mini music player.
pub fn choose_audio(link: &Link) {
    let link = link.clone();
    thread("audio-pick", move || {
        let picked = crate::pick::audio();
        if !picked.is_empty() {
            link.send(Msg::ChosenAudio(picked));
        }
    });
}
/// Let the user choose a folder containing local music files.
pub fn choose_music_folder(link: &Link) {
    let link = link.clone();
    thread("music-folder", move || {
        if let Some(dir) = crate::pick::folder() {
            link.send(Msg::ChosenMusicFolder(dir));
        }
    });
}
/// Shallow 1-level scan of a chosen music folder (runs only when the popup is opened or folder changes).
pub fn scan_music_folder(link: &Link, folder: String) {
    let link = link.clone();
    thread("music-scan", move || {
        let files = smooth_core::player::collect_audio_paths(&[PathBuf::from(folder)]);
        link.send(Msg::LocalLibrary(files));
    });
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::picture() {
            link.send(os::image::load(&p, 16).map_or_else(|e| Msg::Kept(Err(e.message())), |_| Msg::ChosenIcon(id, p)));
        }
    });
}

/// Let the user choose a program that stands in for one of Windows.
pub fn choose_tool(link: &Link, t: Tool) {
    let link = link.clone();
    thread("tool", move || {
        if let Some(p) = crate::pick::program() {
            link.send(Msg::ChosenTool(t, p));
        }
    });
}

/// Write the settings into a file the user chooses.
pub fn keep_settings(link: &Link, cfg: Config) {
    let link = link.clone();
    thread("settings", move || {
        if let Some(p) = crate::pick::settings(true) {
            link.send(Msg::Kept(cfg.save(Path::new(&p)).map_err(|e| e.to_string())));
        }
    });
}
/// Read them from such a file.
pub fn load_settings(link: &Link) {
    let link = link.clone();
    thread("settings", move || {
        if let Some(p) = crate::pick::settings(false) {
            link.send(Msg::Loaded(std::fs::read_to_string(p).ok().and_then(|t| Config::given(&t)).map(Box::new)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_app_file_finds_msix_and_picks_newest() {
        let base = std::env::temp_dir().join(format!("smooth-claude-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let local = base.join("Local");
        let roaming = base.join("Roaming");
        let old = roaming.join("Claude");
        let msix = local.join("Packages").join("Claude_pzs8sxrjxfjjc").join("LocalCache").join("Roaming").join("Claude");
        let other = local.join("Packages").join("Other_abc").join("LocalCache").join("Roaming").join("Claude");
        for d in [&old, &msix, &other] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(old.join("plan-usage-history.json"), "{}").unwrap();
        // Ensure a distinct newer timestamp for the MSIX file.
        std::thread::sleep(std::time::Duration::from_millis(20));
        let expected = msix.join("plan-usage-history.json");
        std::fs::write(&expected, "{}").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(other.join("plan-usage-history.json"), "{}").unwrap();

        let found = claude_app_file_in(Some(&local), Some(&roaming)).map(|(_, p)| p);
        assert_eq!(found, Some(expected));

        let _ = std::fs::remove_dir_all(&base);
    }
    #[test]
    fn looks_at_orca_again_when_it_wrote_something() {
        let f = std::env::temp_dir().join(format!("smooth-orca-{}.json", std::process::id()));
        let used = |used: i64, secs: u64| {
            std::fs::write(&f, format!(r#"{{"series":{{"local|codex|default|weekly":{{"points":[[100,{used},500]]}}}}}}"#)).unwrap();
            orca((std::time::UNIX_EPOCH + Duration::from_secs(secs), f.clone()))[0].windows[0].used
        };
        assert_eq!((used(15, 1), used(20, 1), used(20, 2)), (15.0, 15.0, 20.0));
        let _ = std::fs::remove_file(f);
    }
    #[test]
    fn a_slow_server_holds_up_nobody_else() {
        let pages = Mutex::new(vec![]);
        kept(&pages, "slow", || {
            // While this one is still on its way.
            assert_eq!(kept(&pages, "quick", || "b".into()), "b");
            assert_eq!(kept(&pages, "slow", || unreachable!("asked for twice")), "");
            "a".into()
        });
        for (url, text) in [("slow", "a"), ("quick", "b")] {
            assert_eq!(kept(&pages, url, || unreachable!("asked for again too soon")), text);
        }
        // Once it is old it is fetched again, and until then the last answer counts.
        pages.lock().unwrap()[0].at = Instant::now().checked_sub(std::time::Duration::from_secs(300));
        let text = kept(&pages, "slow", || {
            assert_eq!(kept(&pages, "slow", || unreachable!("asked for twice")), "a");
            "c".into()
        });
        assert_eq!(text, "c");
    }
    #[test]
    fn matches_recent_original_screenshot_without_copying_to_stash() {
        let dir = std::env::temp_dir().join(format!("windrift-shots-match-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let now = std::time::SystemTime::now();
        let old = dir.join("old.png");
        let other = dir.join("other.png");
        let good = dir.join("good.png");
        let txt = dir.join("note.txt");
        for f in [&old, &other, &good, &txt] {
            std::fs::write(f, b"12345").unwrap();
        }
        std::fs::File::options().write(true).open(&old).unwrap().set_modified(now - Duration::from_secs(60)).unwrap();
        std::fs::File::options().write(true).open(&other).unwrap().set_modified(now - Duration::from_secs(2)).unwrap();
        std::fs::File::options().write(true).open(&good).unwrap().set_modified(now - Duration::from_secs(1)).unwrap();

        let p_a = Pixels { w: 2, h: 1, bgra: vec![10, 20, 30, 255, 40, 50, 60, 255] };
        let p_b = Pixels { w: 2, h: 1, bgra: vec![10, 20, 30, 128, 40, 50, 60, 0] };
        assert_eq!(rgb_hash(&p_a), rgb_hash(&p_b), "alpha channel differences are ignored");

        let target_hash = rgb_hash(&p_a);
        let found = find_matching_screenshot(&dir, 2, 1, target_hash, now, Duration::from_secs(15), |path| match path.file_name().and_then(|n| n.to_str()) {
            Some("good.png") | Some("old.png") => Some((2, 1, target_hash)),
            _ => Some((2, 1, target_hash ^ 1)),
        });
        assert_eq!(found, Some((good, 5)));
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn antigravity_surface_detection_and_json_override() {
        let info = detect_antigravity("");
        assert_eq!(info.cli, info.cli_exe.is_some());
        let dir = std::env::temp_dir().join(format!("smooth-agy-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("quota.json");
        std::fs::write(&file, r#"{"groups":[{"name":"Gemini Models","buckets":[{"window":"5h","remaining_fraction":0.75,"reset_time":"2026-12-26T10:00:00Z"}]}]}"#).unwrap();
        let cfg = Ai { antigravity_path: file.to_string_lossy().into_owned(), ..Default::default() };
        let plans = antigravity(&cfg, &AntigravityInstalled::default());
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].id, "antigravity-gemini");
        assert!((plans[0].windows[0].used - 25.0).abs() < 0.01);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
