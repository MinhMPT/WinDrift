//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
    submenu: bool,
}
const ROW: f32 = 34.0;
const COMPACT_ROW: f32 = 28.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';

fn row_height(count: usize) -> f32 {
    if count > 10 {
        COMPACT_ROW
    } else {
        ROW
    }
}

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false, submenu: false });
    let sub = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false, submenu: true });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true, submenu: false });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            let recent: Vec<_> = st.jump_items.iter().filter(|e| !e.is_task).take(6).collect();
            let tasks: Vec<_> = st.jump_items.iter().filter(|e| e.is_task).take(4).collect();
            let jump_act = |e: &smooth_platform::jumplist::Entry| {
                if e.args.is_empty() {
                    Act::Url(e.target.clone())
                } else {
                    Act::LaunchCommand(e.target.clone(), e.args.clone(), false)
                }
            };
            if !recent.is_empty() {
                v.extend(recent.into_iter().map(|e| i(g::FILE, &e.title, jump_act(e))));
                v.push(None);
            }
            if !tasks.is_empty() {
                v.extend(tasks.into_iter().map(|e| i(g::PLAY, &e.title, jump_act(e))));
                v.push(None);
            }
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::StartView => {
            use smooth_core::config::StartAppsView;
            let cur = st.cfg.search.apps_view;
            let row = |v: StartAppsView, icon: char, label: &'static str| i(if cur == v { g::CHECK } else { icon }, label, Act::Set(std::rc::Rc::new(move |c| c.search.apps_view = v)));
            vec![row(StartAppsView::Category, g::APPS, tr("Category")), row(StartAppsView::Grid, g::WINDOW, tr("Grid")), row(StartAppsView::List, g::TODO, tr("List"))]
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false, submenu: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update WinDrift"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                i(if st.cfg.bar.lock_layout { g::CHECK } else { g::LOCK }, tr("Lock dock layout"), Act::Set(std::rc::Rc::new(|c| c.bar.lock_layout ^= true))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::WinX => {
            let term = smooth_platform::util::terminal_exe().to_string();
            vec![
                i(g::APPS, tr("Installed apps"), Act::Url("ms-settings:appsfeatures".into())),
                i(g::BOLT, tr("Power Options"), Act::Url("ms-settings:powersleep".into())),
                i(g::INFO, tr("Event Viewer"), Act::LaunchCommand("eventvwr.msc".into(), String::new(), false)),
                i(g::SCREEN, tr("System"), Act::Url("ms-settings:about".into())),
                i(g::CPU, tr("Device Manager"), Act::LaunchCommand("devmgmt.msc".into(), String::new(), false)),
                i(g::NETWORK, tr("Network Connections"), Act::Url("ms-settings:network".into())),
                i(g::DISK, tr("Disk Management"), Act::LaunchCommand("diskmgmt.msc".into(), String::new(), false)),
                i(g::SETTINGS, tr("Computer Management"), Act::LaunchCommand("compmgmt.msc".into(), String::new(), false)),
                i(g::CODE, tr("Terminal"), Act::LaunchCommand(term.clone(), String::new(), false)),
                i(g::SHIELD, tr("Terminal (Admin)"), Act::LaunchCommand(term, String::new(), true)),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::SETTINGS, tr("Settings"), Act::Url("ms-settings:".into())),
                i(g::FOLDER, tr("File Explorer"), Act::Url("explorer.exe".into())),
                i(g::SEARCH, tr("Search"), Act::Open(What::Start)),
                i(g::PLAY, tr("Run"), Act::RunDialog),
                None,
                sub(g::POWER, tr("Shut down or sign out"), Act::Open(What::Menu(Menu::Power))),
                i(g::HOME, tr("Desktop"), Act::ShowDesktop),
            ]
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::StatusBattery => vec![
            i(g::BOLT, tr("Power and battery settings"), Act::Url("ms-settings:powersleep".into())),
            i(g::LEAF, tr("Battery saver"), Act::Url("ms-settings:batterysaver".into())),
            None,
            i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
        ],
        Menu::StatusNetwork => {
            let specific = if st.net.wifi.is_some() {
                i(g::WIFI[4], tr("Wi-Fi settings"), Act::Url("ms-settings:network-wifi".into()))
            } else {
                i(g::ETHERNET, tr("Ethernet settings"), Act::Url("ms-settings:network-ethernet".into()))
            };
            vec![
                i(g::NETWORK, tr("Network and internet settings"), Act::Url("ms-settings:network-status".into())),
                specific,
                None,
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
            ]
        }
        Menu::StatusClock => vec![
            i(g::CLOCK, tr("Adjust date and time"), Act::Url("ms-settings:dateandtime".into())),
            i(g::GLOBE, tr("Language and region"), Act::Url("ms-settings:regionformatting".into())),
            None,
            i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
        ],
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) => {
                    if let Some(l) = x.link() {
                        v.push(i(g::GLOBE, tr("Open link"), Act::Url(l.into())));
                    }
                    v.push(sub(g::CODE, tr("Transform"), Act::Open(What::Menu(Menu::StashTransform(*id)))));
                }
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
        Menu::StashTransform(id) => {
            use smooth_core::clip_fix::Transform;
            let mut v = Vec::new();
            for (gi, group) in Transform::GROUPS.iter().enumerate() {
                if gi > 0 {
                    v.push(None);
                }
                let glyph = match gi {
                    0 => g::CODE,
                    1 => g::LINK,
                    _ => g::TEXT,
                };
                for &t in *group {
                    v.push(i(glyph, t.label(), Act::StashTransform(*id, t)));
                }
            }
            v
        }
        Menu::NoteSelect(note_id, input_id) => {
            let Some(note) = st.find_note(*note_id) else { return vec![] };
            let Some(inp) = note.inputs.iter().find(|inp| inp.id == *input_id) else { return vec![] };
            let smooth_core::toast::InputKind::Selection { options, .. } = &inp.kind else { return vec![] };
            let current = st.note_selection(note, input_id);
            options
                .iter()
                .map(|o| {
                    let glyph = if current == Some(o.id.as_str()) { g::CHECK } else { NONE };
                    i(glyph, &o.content, Act::NotePick(*note_id, input_id.clone(), o.id.clone()))
                })
                .collect()
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let row = row_height(v.len());
    let has_sub = v.iter().flatten().any(|i| i.submenu);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0 + if has_sub { 18.0 } else { 0.0 }, v.iter().map(|i| if i.is_some() { row } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let v = items(ui.st, ui.ctx.monitor, m);
    let row = row_height(v.len());
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in v {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(row);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        if i.submenu {
            ui.p.icon(g::RIGHT, q.cut_right(14.0), 11.0, c.dim);
            q.cut_right(6.0);
        }
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn winx_menu_has_all_17_windows_11_items_in_three_groups() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        let list = items(&st, 0, &Menu::WinX);
        assert_eq!(list.iter().filter(|x| x.is_some()).count(), 17);
        assert_eq!(list.iter().filter(|x| x.is_none()).count(), 2);
        let groups: Vec<_> = list.split(|x| x.is_none()).map(|g| g.len()).collect();
        assert_eq!(groups, [10, 5, 2]);
        assert!(list.iter().flatten().any(|x| x.submenu && matches!(x.act, Act::Open(What::Menu(Menu::Power)))));
        assert!(list.iter().flatten().any(|x| matches!(x.act, Act::RunDialog)));
        assert!(list.iter().flatten().any(|x| matches!(x.act, Act::ShowDesktop)));
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1366.0, h: 768.0 };
        let (_, h) = size(&st, &sh, ctx, &Menu::WinX);
        assert!(h < 600.0, "Win+X menu must fit comfortably on 768px displays: {h}");
    }

    #[test]
    fn start_view_menu_has_three_selectable_modes() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        let list = items(&st, 0, &Menu::StartView);
        assert_eq!(list.len(), 3);
        for item in list.into_iter().flatten() {
            assert_ne!(item.glyph, QUESTION, "StartView items must be clickable, not headers");
            assert!(matches!(item.act, Act::Set(_)));
        }
    }

    #[test]
    fn bar_menu_toggles_lock_dock_layout() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let unlocked = items(&st, 0, &Menu::Bar);
        let row = unlocked.iter().flatten().find(|x| x.label == "Lock dock layout").expect("Lock dock layout missing in Menu::Bar");
        assert_eq!(row.glyph, g::LOCK);
        assert!(matches!(row.act, Act::Set(_)));
        st.cfg.bar.lock_layout = true;
        let locked = items(&st, 0, &Menu::Bar);
        let row = locked.iter().flatten().find(|x| x.label == "Lock dock layout").unwrap();
        assert_eq!(row.glyph, g::CHECK);
    }

    #[test]
    fn status_icon_menus_and_jump_list_items() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        assert!(items(&st, 0, &Menu::StatusBattery).iter().flatten().any(|x| matches!(&x.act, Act::Url(u) if u == "ms-settings:powersleep")));
        assert!(items(&st, 0, &Menu::StatusNetwork).iter().flatten().any(|x| matches!(&x.act, Act::Url(u) if u == "ms-settings:network-status")));
        assert!(items(&st, 0, &Menu::StatusClock).iter().flatten().any(|x| matches!(&x.act, Act::Url(u) if u == "ms-settings:dateandtime")));
        st.jump_items = vec![
            smooth_platform::jumplist::Entry { title: "Example".into(), target: r"C:\Apps\chrome.exe".into(), args: String::new(), is_task: false },
            smooth_platform::jumplist::Entry { title: "New Incognito".into(), target: r"C:\Apps\chrome.exe".into(), args: "--incognito".into(), is_task: true },
        ];
        let app_menu = items(&st, 0, &Menu::App("chrome".into()));
        assert!(app_menu.iter().flatten().any(|x| x.label == "Example" && matches!(&x.act, Act::Url(_))));
        assert!(app_menu.iter().flatten().any(|x| x.label == "New Incognito" && matches!(&x.act, Act::LaunchCommand(_, a, false) if a == "--incognito")));
    }

    #[test]
    fn stash_transform_menu_has_twelve_items_in_three_groups() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.stash.push(StashKind::Text("hello".into()), 1, None);
        let id = st.stash.items[0].id;
        let stash_menu = items(&st, 0, &Menu::Stash(id));
        assert!(stash_menu.iter().flatten().any(|x| x.submenu && matches!(x.act, Act::Open(What::Menu(Menu::StashTransform(k))) if k == id)));

        let tf_menu = items(&st, 0, &Menu::StashTransform(id));
        assert_eq!(tf_menu.iter().filter(|x| x.is_some()).count(), 12);
        assert_eq!(tf_menu.iter().filter(|x| x.is_none()).count(), 2);
        let groups: Vec<_> = tf_menu.split(|x| x.is_none()).map(|g| g.len()).collect();
        assert_eq!(groups, [2, 4, 6]);

        st.stash.push(StashKind::Image("x.png".into()), 2, None);
        let img_id = st.stash.items[0].id;
        assert!(!items(&st, 0, &Menu::Stash(img_id)).iter().flatten().any(|x| matches!(x.act, Act::Open(What::Menu(Menu::StashTransform(_))))));
    }

    #[test]
    fn note_select_menu_marks_current_option() {
        use smooth_core::toast::{Input, InputKind, Scenario, SelectionOption};
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.notes.push(smooth_platform::notify::Note {
            id: 42,
            app: "Calendar".into(),
            aumid: "cal".into(),
            title: "Meet".into(),
            body: "".into(),
            at: 0,
            face: None,
            link: None,
            silent: false,
            scenario: Scenario::Reminder,
            inputs: vec![Input {
                id: "snooze".into(),
                title: None,
                kind: InputKind::Selection {
                    default_id: Some("15".into()),
                    options: vec![SelectionOption { id: "5".into(), content: "5m".into() }, SelectionOption { id: "15".into(), content: "15m".into() }],
                },
            }],
            actions: vec![],
        });
        let m = items(&st, 0, &Menu::NoteSelect(42, "snooze".into()));
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].as_ref().unwrap().glyph, NONE);
        assert_eq!(m[1].as_ref().unwrap().glyph, g::CHECK);
    }
}
