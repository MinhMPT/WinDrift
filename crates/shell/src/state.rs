//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// Active browser downloads and recently completed files.
    Downloads,
    /// Interactive quick reply / action card opened from a notification on the pill.
    Note(u32),
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Dropdown to switch Windows 11 Start All apps view (`Category` / `Grid` / `List`).
    StartView,
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    /// Windows + X power-user menu on Start button right-click.
    WinX,
    Power,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// Quick text transforms for a copied text item.
    StashTransform(u64),
    /// Dropdown options for `<input type="selection">` on a notification.
    NoteSelect(u32, String),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
    /// Right-click context menus for status island icons.
    StatusBattery,
    StatusNetwork,
    StatusClock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 11] = [Page::General, Page::Look, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CalendarView {
    #[default]
    Days,
    Months,
    Years,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Notes,
    Stash,
    Downloads,
    Todo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    /// Custom path to `agy.exe` or an Antigravity quota JSON file.
    AntigravityPath,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// Optional extra folder watched for browser downloads.
    DownloadsDir,
    /// Inline text inputs inside a notification card or `What::Note` panel (0..5).
    NoteInput(u8),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    StartPinsExpand,
    StartCategory(Option<smooth_core::start::Category>),
    StartFolder(Option<smooth_core::start::Category>, Option<String>),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    MediaDismiss,
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    StashTransform(u64, smooth_core::clip_fix::Transform),
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NoteExpand(u32),
    NoteAction(u32, usize),
    NotePick(u32, String, String),
    NotesClear,
    DownloadDismiss(String),
    DownloadsClear,
    CopyCode,
    Day(Date),
    Month,
    CalendarView(CalendarView),
    CalendarStep(i32),
    CalendarPickMonth(u8),
    CalendarPickYear(i32),
    SearchTab(smooth_core::search::SearchTab),
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    RunDialog,
    LaunchCommand(String, String, bool),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    ElevateKeys,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    pub group: smooth_core::search::SearchGroup,
    pub path: String,
    pub size: Option<u64>,
    pub modified: Option<i64>,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    /// Curated quick-access sub-pages or app links shown below the main actions.
    pub quick: Vec<(char, String, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds, or keeps until acted on (`until: None`).
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Option<Instant>,
    /// Where a click leads.
    pub to: To,
}
impl Toast {
    pub fn is_persistent(&self) -> bool {
        self.until.is_none()
    }
    pub fn active(&self, now: Instant) -> bool {
        self.until.is_none_or(|t| t > now)
    }
    pub fn expired(&self, now: Instant) -> bool {
        self.until.is_some_and(|t| t <= now)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// A track temporarily hidden from both the pill and Home media card via the `X` button.
#[derive(Clone, Debug, PartialEq)]
pub struct DismissedMedia {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub at: Instant,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Download,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    /// Window → discovery sequence number for stable `PreviewOrder::Opened` sorting.
    pub opened: HashMap<isize, u64>,
    pub opened_seq: u64,
    /// Jump List entries loaded when opening `Menu::App`.
    pub jump_items: Vec<os::jumplist::Entry>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub media_dismissed: Option<DismissedMedia>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// Notification currently expanded for inline reply/actions in Home or open in `What::Note`.
    pub note_open: Option<u32>,
    /// Chosen option IDs for notification `<input type="selection">` controls.
    pub note_selections: HashMap<(u32, String), String>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub downloads: Vec<smooth_core::downloads::DownloadItem>,
    pub download_pill_until: Option<Instant>,
    pub download_pill_dismissed: HashSet<String>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub usage: smooth_core::store::AppUsage,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub cal_view: CalendarView,
    pub cal_cursor: Date,
    pub start_category: Option<smooth_core::start::Category>,
    pub start_folder: Option<String>,
    /// Page-local rect of the card that opened the floating Start category/folder modal.
    pub start_origin: Option<smooth_core::Rect>,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    pub search_tab: smooth_core::search::SearchTab,
    /// Cached Windows Jump List entries for the currently selected app in Start Search.
    pub search_jump: Option<(String, Vec<os::jumplist::Entry>)>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            opened: Default::default(),
            opened_seq: 0,
            jump_items: vec![],
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            media_dismissed: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            note_open: None,
            note_selections: Default::default(),
            code: None,
            shot: None,
            downloads: vec![],
            download_pill_until: None,
            download_pill_dismissed: Default::default(),
            volume_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            usage: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::default(),
            day: Date::of(now),
            month: false,
            cal_view: CalendarView::Days,
            cal_cursor: Date::of(now),
            start_category: None,
            start_folder: None,
            start_origin: None,
            drafts: Default::default(),
            field: None,
            results: vec![],
            search_tab: smooth_core::search::SearchTab::All,
            search_jump: None,
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// Record first-seen sequence numbers for open windows and drop closed ones.
    pub fn sync_opened(&mut self) {
        let alive: HashSet<isize> = self.wins.iter().map(|w| w.hwnd).collect();
        self.opened.retain(|h, _| alive.contains(h));
        for w in &self.wins {
            self.opened.entry(w.hwnd).or_insert_with(|| {
                self.opened_seq += 1;
                self.opened_seq
            });
        }
    }
    /// The windows an app button of that screen stands for, ordered for the hover preview.
    pub fn preview_windows(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let mut list = self.windows_on(id, monitor);
        if self.cfg.bar.preview_order == smooth_core::config::PreviewOrder::Opened {
            list.sort_by_key(|w| self.opened.get(&w.hwnd).copied().unwrap_or(u64::MAX));
        }
        list
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// Find a notification by id across the live list and the active pill toast.
    pub fn find_note(&self, id: u32) -> Option<&os::notify::Note> {
        self.notes.iter().find(|n| n.id == id).or_else(|| self.toast.as_ref().map(|t| &t.note).filter(|n| n.id == id))
    }
    /// Selected option id for a `<input type="selection">` input, falling back to its default or first option.
    pub fn note_selection<'a>(&'a self, note: &'a os::notify::Note, input_id: &str) -> Option<&'a str> {
        if let Some(chosen) = self.note_selections.get(&(note.id, input_id.to_string())) {
            return Some(chosen.as_str());
        }
        let inp = note.inputs.iter().find(|i| i.id == input_id)?;
        let smooth_core::toast::InputKind::Selection { default_id, options } = &inp.kind else { return None };
        default_id.as_deref().filter(|d| options.iter().any(|o| o.id == *d)).or_else(|| options.first().map(|o| o.id.as_str()))
    }
    /// Active downloads and completed downloads currently eligible to appear on the pill.
    pub fn pill_downloads(&self) -> (Vec<&smooth_core::downloads::DownloadItem>, Vec<&smooth_core::downloads::DownloadItem>) {
        if !self.cfg.alerts.downloads {
            return (vec![], vec![]);
        }
        let now = Instant::now();
        let active: Vec<_> = self.downloads.iter().filter(|d| d.is_active()).collect();
        let done =
            if self.download_pill_until.is_some_and(|t| t > now) { self.downloads.iter().filter(|d| d.is_completed() && !self.download_pill_dismissed.contains(&d.id)).collect() } else { vec![] };
        (active, done)
    }
    /// Current track unless the user temporarily dismissed it with the `X` button.
    pub fn visible_track(&self) -> Option<&os::media::Track> {
        let t = self.track.as_ref()?;
        if let Some(d) = &self.media_dismissed {
            if d.app == t.app && d.title == t.title && d.artist == t.artist {
                return None;
            }
        }
        Some(t)
    }
    pub fn pill(&self) -> Pill {
        use smooth_core::config::PillMode;
        let now = Instant::now();
        let toast_persistent = self.toast.as_ref().is_some_and(Toast::is_persistent);
        let toast_until = self.toast.as_ref().and_then(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        let (dl_active, dl_done) = self.pill_downloads();
        let has_dl = !dl_active.is_empty() || !dl_done.is_empty();
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if toast_persistent {
            Pill::Toast
        } else if shot.is_some() && shot > toast_until {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast_until.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if has_dl {
            Pill::Download
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.cfg.bar.pill_mode != PillMode::Dynamic {
            Pill::Idle
        } else if self.cfg.bar.pill_media && self.visible_track().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.cfg.bar.pill_media && self.visible_track().is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn pill_modes_and_media_toggle() {
        use smooth_core::config::PillMode;
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.track = Some(os::media::Track {
            title: "Song".into(),
            artist: "Artist".into(),
            app: "Spotify".into(),
            playing: true,
            duration: 100.0,
            position: 10.0,
            at: Instant::now(),
            cover: None,
            can_next: true,
            can_prev: true,
            can_seek: true,
            sources: 1,
        });
        // Default: pill_media is false so playing track stays off the dock.
        assert_eq!(st.pill(), Pill::Idle);
        st.cfg.bar.pill_media = true;
        assert_eq!(st.pill(), Pill::Media);
        // Greeting / Icon modes keep resting pill Idle even with media enabled.
        for mode in [PillMode::Greeting, PillMode::Icon] {
            st.cfg.bar.pill_mode = mode;
            assert_eq!(st.pill(), Pill::Idle);
            // Transient volume still appears temporarily.
            st.volume_until = Some(Instant::now() + Duration::from_secs(2));
            assert_eq!(st.pill(), Pill::Volume);
            st.volume_until = None;
        }
    }

    #[test]
    fn preview_order_keeps_opened_sequence_across_focus_changes() {
        let look = os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Config::default(), look);
        let mk = |h: isize| os::wins::Win { hwnd: h, title: format!("W{h}"), aumid: "app".into(), exe: String::new(), pid: 1, minimized: false, monitor: 1 };
        st.wins = vec![mk(10), mk(20)];
        st.owner.insert(10, "app".into());
        st.owner.insert(20, "app".into());
        st.sync_opened();
        // Focus switches so 20 is now front-to-back first.
        st.wins = vec![mk(20), mk(10)];
        st.sync_opened();
        let ids = |st: &State| st.preview_windows("app", 1).into_iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!(ids(&st), vec![20, 10]);
        st.cfg.bar.preview_order = smooth_core::config::PreviewOrder::Opened;
        assert_eq!(ids(&st), vec![10, 20]);
        // New window 30 arrives after 10 and 20.
        st.wins = vec![mk(30), mk(20), mk(10)];
        st.owner.insert(30, "app".into());
        st.sync_opened();
        assert_eq!(ids(&st), vec![10, 20, 30]);
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }

    #[test]
    fn download_beats_playing_media_and_dismissed_media_hides_from_pill() {
        use smooth_core::downloads::{DownloadItem, DownloadState};
        let look = os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Config::default(), look);
        st.cfg.bar.pill_media = true;
        st.track = Some(os::media::Track {
            title: "Song".into(),
            artist: "Artist".into(),
            app: "Chrome".into(),
            playing: true,
            duration: 120.0,
            position: 10.0,
            at: Instant::now(),
            cover: None,
            can_next: true,
            can_prev: true,
            can_seek: true,
            sources: 1,
        });
        assert_eq!(st.pill(), Pill::Media);

        // Active download always outranks playing media.
        st.downloads.push(DownloadItem {
            id: "a".into(),
            name: "setup.exe".into(),
            path: r"C:\DL\setup.exe".into(),
            temp_path: Some(r"C:\DL\setup.exe.crdownload".into()),
            received: 50,
            total: Some(100),
            speed: 10.0,
            state: DownloadState::Active,
            updated_at: 1,
            completed_at: None,
        });
        assert_eq!(st.pill(), Pill::Download);

        // Freshly completed download also outranks playing media.
        st.downloads[0].state = DownloadState::Completed;
        st.download_pill_until = Some(Instant::now() + Duration::from_secs(5));
        assert_eq!(st.pill(), Pill::Download);

        // Once download banner expires, playing media shows again unless dismissed.
        st.download_pill_until = None;
        assert_eq!(st.pill(), Pill::Media);
        st.media_dismissed = Some(DismissedMedia { app: "Chrome".into(), title: "Song".into(), artist: "Artist".into(), at: Instant::now() });
        assert!(st.visible_track().is_none());
        assert_eq!(st.pill(), Pill::Idle);
    }

    #[test]
    fn persistent_toast_stays_over_shot_until_dismissed() {
        let look = os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Config::default(), look);
        let soon = Instant::now() + Duration::from_secs(10);
        st.shot = Some(Shot { id: 1, until: soon, away: false });
        st.toast = Some(Toast {
            note: os::notify::Note {
                id: 9,
                app: "Clock".into(),
                aumid: "clock".into(),
                title: "Alarm".into(),
                body: "Wake up".into(),
                at: 0,
                face: None,
                link: None,
                silent: false,
                scenario: smooth_core::toast::Scenario::Alarm,
                inputs: vec![],
                actions: vec![],
            },
            until: None,
            to: To::Sender,
        });
        assert_eq!(st.pill(), Pill::Toast);
        st.volume_until = Some(soon);
        assert_eq!(st.pill(), Pill::Volume);
    }
}
