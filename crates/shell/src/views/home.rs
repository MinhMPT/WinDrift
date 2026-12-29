//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::date::{clock, countdown, minutes};
use smooth_core::i18n::{capital, long_date, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
const PAD: f32 = 18.0;
const LIST: f32 = 186.0;
const LIST_EXPANDED: f32 = 250.0;
const NOTE_PANEL_W: f32 = 400.0;
const NOTE_BASE_H: f32 = 62.0;

fn list_height(st: &State) -> f32 {
    if tab(st) == Some(Tab::Notes) && st.note_open.is_some_and(|id| st.notes.iter().any(|n| n.id == id)) {
        LIST_EXPANDED
    } else {
        LIST
    }
}

fn action_label(a: &smooth_core::toast::Action) -> String {
    if !a.content.trim().is_empty() {
        a.content.trim().to_string()
    } else if a.activation == smooth_core::toast::ActivationType::SystemDismiss {
        tr("Dismiss").to_string()
    } else {
        tr("Send").to_string()
    }
}

fn inputs_height(n: &smooth_platform::notify::Note) -> f32 {
    n.inputs.iter().map(|inp| 38.0 + if inp.title.is_some() { 18.0 } else { 0.0 }).sum()
}

fn actions_row_height(ui_w: f32, actions: &[smooth_core::toast::Action]) -> f32 {
    if actions.is_empty() {
        return 0.0;
    }
    if actions.len() > 3 && ui_w < 430.0 {
        68.0
    } else {
        34.0
    }
}

fn note_height(st: &State, n: &smooth_platform::notify::Note) -> f32 {
    if n.inputs.is_empty() && n.actions.is_empty() {
        return NOTE_BASE_H;
    }
    if st.note_open == Some(n.id) {
        let inp_h = inputs_height(n);
        let act_h = if n.actions.is_empty() { 0.0 } else { actions_row_height(W - PAD * 2.0 - 16.0, &n.actions) };
        NOTE_BASE_H + inp_h + act_h + 10.0
    } else {
        NOTE_BASE_H + 34.0
    }
}

fn body_height(st: &State, on: Tab) -> f32 {
    match on {
        Tab::Notes => st.notes.iter().map(|n| note_height(st, n)).sum(),
        _ => rows(st, on) as f32 * row_height(on),
    }
}

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.notifications, Tab::Notes), (h.stash, Tab::Stash), (h.downloads, Tab::Downloads), (h.todo, Tab::Todo)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1);
    let start = first.week_start(st.cfg.general.week_starts_monday);
    ((first.days() - start.days()) as usize + first.month_len() as usize).div_ceil(7)
}
fn agenda_height(st: &State) -> f32 {
    let n = st.agenda(st.day).len();
    if n == 0 {
        40.0
    } else {
        n.min(4) as f32 * 40.0
    }
}

fn calendar_grid_height(st: &State) -> f32 {
    match st.cal_view {
        CalendarView::Days => 22.0 + weeks(st) as f32 * 40.0,
        CalendarView::Months | CalendarView::Years => 3.0 * 48.0 + 14.0,
    }
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let h = &st.cfg.home;
    let mut y = PAD + 50.0 + 12.0;
    if h.media && st.visible_track().is_some() {
        y += 116.0 + 10.0;
    }
    if h.timer {
        y += 52.0 + 10.0;
    }
    if tab(st).is_some() {
        y += 36.0 + 10.0 + list_height(st) + 10.0;
    }
    if h.calendar {
        y += 34.0 + calendar_grid_height(st) + 8.0 + agenda_height(st) + 8.0 + 40.0 + PAD - 4.0;
    }
    (W, y.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&capital(&long_date(st.today())), rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if h.media && st.visible_track().is_some() {
        media(ui, a.cut_top(116.0));
        a.cut_top(10.0);
    }
    if h.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(10.0);
    }
    if let Some(on) = tab(st) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Stash => (tr("Stash"), 0),
                    Tab::Downloads => (tr("Downloads"), st.downloads.iter().filter(|d| d.is_active()).count()),
                    Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
            })
            .collect();
        ui.segments(a.cut_top(36.0), &items);
        a.cut_top(10.0);
        let mut list = a.cut_top(list_height(st));
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
                Tab::Downloads => ui.empty(list, g::DOWNLOAD, tr("No downloads"), tr("Browser downloads appear here automatically")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
            }
        } else {
            match on {
                Tab::Stash => {
                    let top = list.cut_top(28.0);
                    list.cut_top(6.0);
                    let [more, clear] = top.center(top.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
                    ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
                    ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
                }
                Tab::Notes => {
                    let top = list.cut_top(28.0);
                    list.cut_top(6.0);
                    ui.button(top.center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
                }
                Tab::Downloads => {
                    let top = list.cut_top(28.0);
                    list.cut_top(6.0);
                    let row = top.center(top.w.min(340.0), 28.0).columns(2, 8.0);
                    if let Some(dir) = smooth_platform::downloads::default_dir() {
                        ui.button(row[0], None, tr("Open Downloads folder"), Kind::Quiet, Act::Url(dir.to_string_lossy().into_owned()));
                    }
                    if st.downloads.iter().any(|d| d.is_completed()) {
                        ui.button(row[1], None, tr("Clear completed"), Kind::Quiet, Act::DownloadsClear);
                    }
                }
                Tab::Todo => {}
            }
            ui.out.body = Some((list, body_height(st, on)));
        }
    }
    if h.calendar {
        calendar(ui, a);
    }
}

fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::match_app(source, source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = st.visible_track() else { return };
    let tint = music_color(st);
    let open = player_target(st, &t.app);
    ui.p.fill_gradient(r, 18.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.p.fill(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    let close_b = top.cut_right(30.0);
    ui.icon_button(rect(close_b.x, close_b.y, 28.0, 28.0), g::CLOSE, tr("Hide player"), Act::MediaDismiss);
    if t.sources > 1 {
        top.cut_right(2.0);
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
    }
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        let line = rect(a.x, a.y + 3.0, a.w, 14.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        ui.text(&countdown(now as i64), keys.cut_left(w), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), keys.cut_right(w), 11.5, 400, c.dim);
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&countdown(left.ceil() as i64), a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        ui.text(if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }, a, 12.5, 400, c.dim);
        return;
    }
    let focus = a.cut_right(118.0);
    let m = st.cfg.home.focus_minutes;
    ui.button(focus, Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    for n in [15, 5] {
        ui.button(a.cut_right(if n > 9 { 62.0 } else { 55.0 }), None, &format!("{n} {}", tr("min")), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} {}", tr("Timer"), tr("min"));
        a.cut_right(6.0);
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Downloads => st.downloads.len(),
        Tab::Todo => st.todos.len(),
        Tab::Notes => st.notes.len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Downloads => 62.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
        }
        Tab::Downloads => {
            for item in &st.downloads {
                let r = a.cut_top(h).inset(0.0, 3.0);
                super::downloads::draw_row(ui, item, r);
            }
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Notes => {
            for n in &st.notes {
                let nh = note_height(st, n);
                let mut card = a.cut_top(nh);
                let mut top = card.cut_top(NOTE_BASE_H);
                let hit = rect(top.x, top.y + 1.0, top.w, NOTE_BASE_H - 2.0);
                ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
                top.cut_left(8.0);
                let avatar = top.cut_left(34.0).center(32.0, 32.0);
                ui.sender(n, avatar);
                if n.scenario.is_persistent() {
                    ui.p.circle(avatar.right() - 1.0, avatar.y + 1.0, 4.0, c.accent);
                }
                top.cut_left(10.0);
                ui.icon_button(top.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                ui.right(&ago(st, n.at), rect(top.right() - 60.0, top.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.text(&n.title, rect(top.x, top.y + 6.0, top.w - 64.0, 20.0), 13.0, 600, c.text);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                ui.p.text(&body, rect(top.x, top.y + 25.0, top.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });

                if n.inputs.is_empty() && n.actions.is_empty() {
                    continue;
                }
                let mut extra = card.inset(10.0, 0.0);
                extra.cut_left(42.0);
                if st.note_open == Some(n.id) {
                    draw_note_inputs(ui, n, &mut extra);
                    if !n.actions.is_empty() {
                        draw_note_actions(ui, n, &mut extra);
                    }
                } else {
                    let row = extra.cut_top(28.0);
                    draw_note_collapsed_buttons(ui, n, row);
                }
            }
        }
    }
}

fn draw_note_inputs(ui: &mut Ui, n: &smooth_platform::notify::Note, a: &mut Rect) {
    use smooth_core::toast::InputKind;
    let c = ui.c;
    for (idx, inp) in n.inputs.iter().enumerate() {
        if let Some(title) = &inp.title {
            ui.text(title, a.cut_top(18.0), 11.5, 600, c.dim);
        }
        let r = a.cut_top(32.0);
        a.cut_top(6.0);
        match &inp.kind {
            InputKind::Text { placeholder, .. } => {
                let ph = placeholder.as_deref().unwrap_or_else(|| tr("Reply…"));
                ui.field(r, Field::NoteInput(idx as u8), ph, None, 13.0);
            }
            InputKind::Selection { options, .. } => {
                let chosen_id = ui.st.note_selection(n, &inp.id);
                let label = options.iter().find(|o| Some(o.id.as_str()) == chosen_id).or_else(|| options.first()).map_or("", |o| o.content.as_str());
                ui.p.fill(r, 10.0, c.well);
                let mut inner = r.inset(12.0, 0.0);
                ui.p.icon(g::DOWN, inner.cut_right(16.0), 10.0, c.dim);
                inner.cut_right(6.0);
                ui.text(label, inner, 12.5, 400, c.text);
                ui.spot(r, label, 10.0, Act::Open(What::Menu(Menu::NoteSelect(n.id, inp.id.clone()))));
            }
        }
    }
}

fn draw_note_actions(ui: &mut Ui, n: &smooth_platform::notify::Note, a: &mut Rect) {
    use smooth_core::toast::ActivationType;
    let has_text = n.inputs.iter().any(|i| matches!(i.kind, smooth_core::toast::InputKind::Text { .. }));
    let primary_idx = n.actions.iter().position(|act| has_text && act.input_id.is_some()).or_else(|| n.actions.iter().position(|act| act.activation != ActivationType::SystemDismiss));
    let mut x = a.x;
    let mut y = a.y;
    let row_h = 28.0;
    let gap = 6.0;
    for (idx, act) in n.actions.iter().enumerate() {
        let label = action_label(act);
        let bw = (ui.p.measure(&label, 12.0, 600) + 22.0).clamp(56.0, a.w.min(180.0)).ceil();
        if x > a.x && x + bw > a.right() {
            x = a.x;
            y += row_h + 6.0;
        }
        let kind = if primary_idx == Some(idx) { Kind::Primary } else { Kind::Normal };
        ui.button(rect(x, y, bw, row_h), None, &label, kind, Act::NoteAction(n.id, idx));
        x += bw + gap;
    }
}

fn draw_note_collapsed_buttons(ui: &mut Ui, n: &smooth_platform::notify::Note, mut row: Rect) {
    use smooth_core::toast::InputKind;
    let has_text = n.inputs.iter().any(|i| matches!(i.kind, InputKind::Text { .. }));
    let has_sel = n.inputs.iter().any(|i| matches!(i.kind, InputKind::Selection { .. }));
    if has_text || has_sel {
        let label = if has_text { tr("Reply") } else { tr("Options") };
        let bw = (ui.p.measure(label, 12.0, 600) + 22.0).clamp(60.0, 120.0).ceil();
        ui.button(row.cut_left(bw), None, label, Kind::Primary, Act::NoteExpand(n.id));
        row.cut_left(6.0);
    }
    let mut used = 0;
    for (idx, act) in n.actions.iter().enumerate() {
        if has_text && act.input_id.is_some() {
            continue;
        }
        if used >= 2 {
            break;
        }
        let label = action_label(act);
        let bw = (ui.p.measure(&label, 12.0, 600) + 20.0).clamp(52.0, 120.0).ceil();
        if bw > row.w {
            break;
        }
        let kind = if !has_text && !has_sel && used == 0 && n.scenario.is_persistent() { Kind::Primary } else { Kind::Normal };
        ui.button(row.cut_left(bw), None, &label, kind, Act::NoteAction(n.id, idx));
        row.cut_left(6.0);
        used += 1;
    }
}

pub fn note_panel_size(st: &State, sh: &smooth_compose::painter::Shared, ctx: Ctx, id: u32) -> (f32, f32) {
    let w = NOTE_PANEL_W.min(ctx.w - 24.0);
    let Some(n) = st.find_note(id) else { return (w, 120.0) };
    let inner_w = w - PAD * 2.0;
    let body_h = if n.body.is_empty() { 0.0 } else { sh.measure(&n.body, 12.5, 400, Some(inner_w)).1.clamp(18.0, 84.0) + 8.0 };
    let h = PAD + 36.0 + 10.0 + 22.0 + body_h + inputs_height(n) + actions_row_height(inner_w, &n.actions) + PAD;
    (w, h.min(ctx.h - 24.0))
}

pub fn note_panel_draw(ui: &mut Ui, id: u32) {
    let (st, c) = (ui.st, ui.c);
    let Some(n) = st.find_note(id) else {
        return ui.empty(ui.p.area(), g::BELL, tr("No notifications"), "");
    };
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(36.0);
    let avatar = head.cut_left(34.0).center(32.0, 32.0);
    ui.sender(n, avatar);
    if n.scenario.is_persistent() {
        ui.p.circle(avatar.right() - 1.0, avatar.y + 1.0, 4.0, c.accent);
    }
    head.cut_left(10.0);
    ui.icon_button(head.cut_right(28.0).center(26.0, 26.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(4.0);
    ui.icon_button(head.cut_right(28.0).center(26.0, 26.0), g::DELETE, tr("Dismiss"), Act::NoteDismiss(n.id));
    ui.text(&n.app, rect(head.x, head.y + 2.0, head.w, 18.0), 13.0, 600, c.text);
    ui.text(&ago(st, n.at), rect(head.x, head.y + 19.0, head.w, 16.0), 11.5, 400, c.faint);
    a.cut_top(10.0);

    if !n.title.is_empty() {
        ui.text(&n.title, a.cut_top(22.0), 14.0, 600, c.text);
    }
    if !n.body.is_empty() {
        let bh = ui.p.shared().measure(&n.body, 12.5, 400, Some(a.w)).1.clamp(18.0, 84.0);
        ui.para(&n.body, a.cut_top(bh), 12.5, c.dim);
        a.cut_top(8.0);
    }
    draw_note_inputs(ui, n, &mut a);
    if !n.actions.is_empty() {
        draw_note_actions(ui, n, &mut a);
    }
}

fn calendar(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let monday = st.cfg.general.week_starts_monday;
    let today = st.today();
    let mut head = a.cut_top(34.0);
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), Act::CalendarStep(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), Act::CalendarStep(-1));
    if st.day != today || st.cal_view != CalendarView::Days {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let year_base = st.cal_cursor.y.div_euclid(12) * 12;
    let (title, title_act, title_label) = match st.cal_view {
        CalendarView::Days => (smooth_core::i18n::month_year(st.day), Act::CalendarView(CalendarView::Months), tr("Choose month")),
        CalendarView::Months => (st.cal_cursor.y.to_string(), Act::CalendarView(CalendarView::Years), tr("Choose year")),
        CalendarView::Years => (format!("{year_base}–{}", year_base + 11), Act::CalendarView(CalendarView::Days), tr("Back to calendar")),
    };
    let w = ui.p.measure(&title, 14.0, 600) + 18.0;
    let t = head.cut_left(w);
    ui.spot(t.inset(-2.0, 3.0), title_label, 9.0, title_act);
    ui.text(&title, t, 14.0, 600, c.text);
    if st.cal_view == CalendarView::Days {
        head.cut_left(2.0);
        let chev = if st.month { g::UP } else { g::DOWN };
        let label = if st.month { tr("One week") } else { tr("Whole month") };
        ui.icon_button(head.cut_left(26.0).center(26.0, 26.0), chev, label, Act::Month).role = Role::Toggle(st.month);
    }

    match st.cal_view {
        CalendarView::Days => {
            let first = if st.month { smooth_core::date::Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(monday);
            let names = a.cut_top(22.0).columns(7, 4.0);
            for (i, r) in names.into_iter().enumerate() {
                ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
            }
            for week in 0..weeks(st) {
                for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
                    let d = first.add((week * 7 + i) as i64);
                    let on = d == st.day;
                    let q = r.center(36.0, 36.0);
                    if on {
                        ui.p.fill(q, 12.0, c.accent);
                    } else if d == today {
                        ui.p.stroke(q, 12.0, 1.5, c.accent);
                    }
                    let col = if on {
                        c.on_accent
                    } else if st.month && d.m != st.day.m {
                        c.faint
                    } else {
                        c.text
                    };
                    ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 13.5, 600, col);
                    for k in 0..st.agenda(d).len().min(3) {
                        let n = st.agenda(d).len().min(3) as f32;
                        ui.p.circle(q.cx() + (k as f32 - (n - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
                    }
                    ui.spot(q, &long_date(d), 12.0, Act::Day(d)).role = Role::Radio(on);
                }
            }
        }
        CalendarView::Months => {
            a.cut_top(6.0);
            for row in 0..3 {
                let cols = a.cut_top(48.0).inset(0.0, 3.0).columns(4, 6.0);
                for (col_i, q) in cols.into_iter().enumerate() {
                    let m = (row * 4 + col_i + 1) as u8;
                    let selected = st.cal_cursor.y == st.day.y && m == st.day.m;
                    let current = st.cal_cursor.y == today.y && m == today.m;
                    if selected {
                        ui.p.fill(q, 12.0, c.accent);
                    } else if current {
                        ui.p.stroke(q, 12.0, 1.5, c.accent);
                    } else {
                        ui.p.fill(q, 12.0, c.card);
                    }
                    let name = smooth_core::i18n::month(m);
                    ui.center(name, q, 12.5, if selected || current { 600 } else { 400 }, if selected { c.on_accent } else { c.text });
                    ui.spot(q, name, 12.0, Act::CalendarPickMonth(m)).role = Role::Radio(selected);
                }
            }
            a.cut_top(8.0);
        }
        CalendarView::Years => {
            a.cut_top(6.0);
            for row in 0..3 {
                let cols = a.cut_top(48.0).inset(0.0, 3.0).columns(4, 6.0);
                for (col_i, q) in cols.into_iter().enumerate() {
                    let y = year_base + (row * 4 + col_i) as i32;
                    let selected = y == st.day.y;
                    let current = y == today.y;
                    if selected {
                        ui.p.fill(q, 12.0, c.accent);
                    } else if current {
                        ui.p.stroke(q, 12.0, 1.5, c.accent);
                    } else {
                        ui.p.fill(q, 12.0, c.card);
                    }
                    let label = y.to_string();
                    ui.center(&label, q, 13.0, if selected || current { 600 } else { 400 }, if selected { c.on_accent } else { c.text });
                    ui.spot(q, &label, 12.0, Act::CalendarPickYear(y)).role = Role::Radio(selected);
                }
            }
            a.cut_top(8.0);
        }
    }
    a.cut_top(8.0);
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for (i, (start, end, title, place, own)) in list.iter().take(4).enumerate() {
        let mut r = a.cut_top(40.0).inset(0.0, 2.0);
        ui.p.fill(r, 11.0, c.card);
        let all_day = end - start >= 86400 || minutes(*start) == 0 && (own.is_some() || end > start && minutes(*end) == 0);
        let past = if all_day { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(*start), st.h24()) };
        ui.text(&when, r.cut_left(62.0), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if i == 3 && list.len() > 4 {
            ui.right(&format!("+{}", list.len() - 4), r.cut_right(34.0).inset(6.0, 0.0), 12.0, 600, c.dim);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notifications_tab_is_first_and_default() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert_eq!(tabs(&st), vec![Tab::Notes, Tab::Stash, Tab::Downloads, Tab::Todo]);
        assert_eq!(tab(&st), Some(Tab::Notes));
    }

    fn test_gfx() -> (windows::System::DispatcherQueueController, std::rc::Rc<smooth_compose::Gfx>) {
        unsafe {
            let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED);
        }
        let q = unsafe {
            windows::Win32::System::WinRT::CreateDispatcherQueueController(windows::Win32::System::WinRT::DispatcherQueueOptions {
                dwSize: std::mem::size_of::<windows::Win32::System::WinRT::DispatcherQueueOptions>() as u32,
                threadType: windows::Win32::System::WinRT::DQTYPE_THREAD_CURRENT,
                apartmentType: windows::Win32::System::WinRT::DQTAT_COM_STA,
            })
            .unwrap()
        };
        (q, smooth_compose::Gfx::new().unwrap())
    }

    #[test]
    fn clear_everything_sits_fixed_above_list_for_notes_and_stash() {
        let (_q, gfx) = test_gfx();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let chrome_layer = gfx.layer().unwrap();
        let body_layer = gfx.layer().unwrap();

        let mut st = State::new(Default::default(), look);
        let paint = |st: &State| {
            let (pw, ph) = size(st, ctx);
            let mut chrome = Out::default();
            chrome_layer
                .paint(pw, ph, 1.0, |p| {
                    let mut ui = Ui::new(p, st, ctx);
                    draw(&mut ui);
                    chrome = ui.out;
                })
                .unwrap();
            let mut body_out = Out::default();
            if let Some((br, bh)) = chrome.body {
                body_layer
                    .paint(br.w, bh, 1.0, |p| {
                        let mut ui = Ui::new(p, st, ctx);
                        body(&mut ui);
                        body_out = ui.out;
                    })
                    .unwrap();
            }
            (chrome, body_out)
        };

        // Empty Notes and Stash hide action buttons.
        for t in [Tab::Notes, Tab::Stash] {
            st.tab = t;
            let (chrome, _) = paint(&st);
            assert!(!chrome.spots.iter().any(|s| matches!(s.act, Act::NotesClear | Act::StashClear | Act::Open(What::Clips))));
        }

        // Non-empty Notes puts Clear everything above the scrollable body, not inside it.
        st.tab = Tab::Notes;
        st.notes.push(smooth_platform::notify::Note {
            id: 1,
            app: "Mail".into(),
            aumid: "mail".into(),
            title: "Hi".into(),
            body: "Body".into(),
            at: 0,
            face: None,
            link: None,
            silent: false,
            scenario: smooth_core::toast::Scenario::Default,
            inputs: vec![],
            actions: vec![],
        });
        let (chrome, body_out) = paint(&st);
        let (body_r, _) = chrome.body.unwrap();
        let clear = chrome.spots.iter().find(|s| matches!(s.act, Act::NotesClear)).expect("notes clear button must be fixed in draw()");
        assert!(clear.r.bottom() <= body_r.y, "notes clear button must sit above the scrollable list");
        assert!(!body_out.spots.iter().any(|s| matches!(s.act, Act::NotesClear)));

        // Non-empty Stash puts Show everything + Clear everything on the same row above the scrollable body, not inside it.
        st.tab = Tab::Stash;
        st.stash.items.push(smooth_core::stash::StashItem { id: 1, at: 0, pinned: false, kind: StashKind::Text("hello".into()), picture: None });
        let (chrome, body_out) = paint(&st);
        let (body_r, _) = chrome.body.unwrap();
        let more = chrome.spots.iter().find(|s| matches!(s.act, Act::Open(What::Clips))).expect("stash show everything must be fixed in draw()");
        let clear = chrome.spots.iter().find(|s| matches!(s.act, Act::StashClear)).expect("stash clear button must be fixed in draw()");
        assert!((more.r.y - clear.r.y).abs() < 0.5, "both stash buttons share one row");
        assert!(more.r.bottom() <= body_r.y && clear.r.bottom() <= body_r.y, "both stash buttons must sit above the scrollable list");
        assert!(!body_out.spots.iter().any(|s| matches!(s.act, Act::StashClear | Act::Open(What::Clips))));
    }

    #[test]
    fn calendar_exposes_separate_month_toggle_and_month_year_grids() {
        let (_q, gfx) = test_gfx();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let layer = gfx.layer().unwrap();
        let mut st = State::new(Default::default(), look);
        let paint = |st: &State| {
            let (pw, ph) = size(st, ctx);
            let mut out = Out::default();
            layer
                .paint(pw, ph, 1.0, |p| {
                    let mut ui = Ui::new(p, st, ctx);
                    draw(&mut ui);
                    out = ui.out;
                })
                .unwrap();
            out
        };

        let days_out = paint(&st);
        assert!(days_out.spots.iter().any(|s| matches!(s.act, Act::CalendarView(CalendarView::Months))));
        assert!(days_out.spots.iter().any(|s| matches!(s.act, Act::Month)));

        st.cal_view = CalendarView::Months;
        let months_out = paint(&st);
        assert!(months_out.spots.iter().any(|s| matches!(s.act, Act::CalendarView(CalendarView::Years))));
        assert_eq!(months_out.spots.iter().filter(|s| matches!(s.act, Act::CalendarPickMonth(_))).count(), 12);

        st.cal_view = CalendarView::Years;
        let years_out = paint(&st);
        assert!(years_out.spots.iter().any(|s| matches!(s.act, Act::CalendarView(CalendarView::Days))));
        assert_eq!(years_out.spots.iter().filter(|s| matches!(s.act, Act::CalendarPickYear(_))).count(), 12);
    }

    #[test]
    fn expanding_note_reply_grows_list_height_to_250() {
        use smooth_core::toast::{Action, ActivationType, Input, InputKind, Scenario};
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.tab = Tab::Notes;
        st.notes.push(smooth_platform::notify::Note {
            id: 5,
            app: "Chat".into(),
            aumid: "chat".into(),
            title: "Alice".into(),
            body: "Hey".into(),
            at: 0,
            face: None,
            link: None,
            silent: false,
            scenario: Scenario::Default,
            inputs: vec![Input { id: "msg".into(), title: None, kind: InputKind::Text { placeholder: None, default_value: None } }],
            actions: vec![Action { content: "Send".into(), arguments: "send".into(), activation: ActivationType::Background, input_id: Some("msg".into()) }],
        });
        assert_eq!(list_height(&st), LIST);
        assert_eq!(note_height(&st, &st.notes[0]), NOTE_BASE_H + 34.0);
        st.note_open = Some(5);
        assert_eq!(list_height(&st), LIST_EXPANDED);
        assert!(note_height(&st, &st.notes[0]) > NOTE_BASE_H + 60.0);
    }
}
