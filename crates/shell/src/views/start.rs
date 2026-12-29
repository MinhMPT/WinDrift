//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::config::{StartAppsView, StartStyle};
use smooth_core::i18n::tr;
use smooth_core::start::{collapse_folders, group_by_category_ranked, group_by_letter, Category, StartEntry};
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const WIN11_PAD: f32 = 24.0;
const WIN11_W: f32 = 740.0;
const COLS: usize = 6;
const WIN11_COLS: usize = 8;
const WIN11_PIN_COLLAPSED: usize = WIN11_COLS * 2;
const TILE: f32 = 92.0;
const WIN11_TILE: f32 = 90.0;
const LIST_ROW: f32 = 40.0;
const LETTER_H: f32 = 28.0;
const CAT_GRID_COLS: usize = 4;
const CAT_GAP_X: f32 = 14.0;
const CAT_GAP_Y: f32 = 16.0;
const CAT_LABEL_H: f32 = 26.0;
const CAT_BIG_ICON_MAX: f32 = 34.0;
const CAT_MINI_ICON_MAX: f32 = 15.0;
const OVERLAY_COLS: usize = 5;
const OVERLAY_TILE: f32 = 96.0;
const SEARCH_W: f32 = 840.0;
const SEARCH_H: f32 = 620.0;
const BEST_ROW: f32 = 56.0;
const SEARCH_ROW: f32 = 48.0;
const SEARCH_HEAD: f32 = 26.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
/// The apps listed below the pins.
fn listed(st: &State) -> &[smooth_platform::apps::App] {
    if st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}
fn win11(st: &State) -> bool {
    st.cfg.search.start_style == StartStyle::Win11
}
fn win11_panel_size(ctx: Ctx) -> (f32, f32) {
    (WIN11_W.min(ctx.w - 24.0), (ctx.h - 64.0).min(780.0))
}
fn cat_card_side(area_w: f32) -> f32 {
    ((area_w - (CAT_GRID_COLS - 1) as f32 * CAT_GAP_X) / CAT_GRID_COLS as f32).max(110.0)
}
fn overlay_card_rect(panel: Rect) -> Rect {
    let w = (panel.w - 84.0).clamp(260.0, 580.0);
    let h = (panel.h - 110.0).clamp(220.0, 480.0);
    panel.center(w, h)
}
fn ranked_categories(st: &State) -> Vec<(Category, Vec<usize>)> {
    let now = smooth_platform::util::now();
    group_by_category_ranked(listed(st), |a| (&a.id, &a.name, &a.target, &a.folder), |a| st.usage.frecency(&a.id, now))
}
fn category_entries(st: &State, cat: Category) -> Vec<StartEntry> {
    let apps = listed(st);
    let idxs = ranked_categories(st).into_iter().find(|(c, _)| *c == cat).map(|(_, v)| v).unwrap_or_default();
    collapse_folders(&idxs, apps, |a| &a.folder)
}
fn folder_apps(st: &State, folder: &str) -> Vec<usize> {
    let apps = listed(st);
    let now = smooth_platform::util::now();
    let key = folder.to_lowercase();
    let mut idxs: Vec<usize> = apps.iter().enumerate().filter(|(_, a)| a.folder.to_lowercase() == key).map(|(i, _)| i).collect();
    idxs.sort_by(|&a, &b| st.usage.frecency(&apps[b].id, now).total_cmp(&st.usage.frecency(&apps[a].id, now)).then_with(|| a.cmp(&b)));
    idxs
}
fn overlay_entries(st: &State) -> usize {
    if let Some(folder) = &st.start_folder {
        folder_apps(st, folder).len()
    } else if let Some(cat) = st.start_category {
        category_entries(st, cat).len()
    } else {
        0
    }
}
fn overlay_height(st: &State) -> f32 {
    overlay_entries(st).div_ceil(OVERLAY_COLS).max(1) as f32 * OVERLAY_TILE + 8.0
}

/// Total scrollable body height. Shared by `size()`, `draw()`, and `body()`.
fn body_height(st: &State, area_w: f32) -> f32 {
    let pins = pinned(st);
    let rec = recent(st);
    let apps = listed(st);
    if !win11(st) {
        return 30.0
            + pins.len().div_ceil(COLS).max(1) as f32 * TILE
            + if rec > 0 { 34.0 + rec.div_ceil(2) as f32 * 48.0 } else { 0.0 }
            + if apps.is_empty() { 0.0 } else { 34.0 + apps.len().div_ceil(COLS) as f32 * TILE };
    }
    let shown_pins = if st.cfg.search.start_pins_expanded { pins.len() } else { pins.len().min(WIN11_PIN_COLLAPSED) };
    let pin_rows = shown_pins.div_ceil(WIN11_COLS).max(1) as f32;
    let mut h = 36.0 + pin_rows * WIN11_TILE;
    if rec > 0 {
        h += 34.0 + rec.div_ceil(2) as f32 * 48.0;
    }
    if !apps.is_empty() {
        h += 42.0;
        h += match st.cfg.search.apps_view {
            StartAppsView::Category => {
                let groups = ranked_categories(st);
                let side = cat_card_side(area_w);
                groups.len().div_ceil(CAT_GRID_COLS) as f32 * (side + CAT_LABEL_H + CAT_GAP_Y)
            }
            StartAppsView::Grid => {
                let all_idx: Vec<usize> = (0..apps.len()).collect();
                let entries = collapse_folders(&all_idx, apps, |a| &a.folder);
                let groups = group_by_letter(&entries, |e| match e {
                    StartEntry::App(i) => apps[*i].name.as_str(),
                    StartEntry::Folder { name, .. } => name.as_str(),
                });
                groups.iter().map(|(_, list)| LETTER_H + list.len().div_ceil(WIN11_COLS) as f32 * WIN11_TILE).sum()
            }
            StartAppsView::List => {
                let all_idx: Vec<usize> = (0..apps.len()).collect();
                let entries = collapse_folders(&all_idx, apps, |a| &a.folder);
                let groups = group_by_letter(&entries, |e| match e {
                    StartEntry::App(i) => apps[*i].name.as_str(),
                    StartEntry::Folder { name, .. } => name.as_str(),
                });
                groups.iter().map(|(_, list)| LETTER_H + list.len() as f32 * LIST_ROW).sum()
            }
        };
    }
    h
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        return (SEARCH_W.min(ctx.w - 24.0), SEARCH_H.min(ctx.h - 24.0));
    }
    if win11(st) {
        let (w, max_h) = win11_panel_size(ctx);
        let h = (WIN11_PAD + 44.0 + 12.0 + body_height(st, w - 2.0 * WIN11_PAD) + 10.0 + 44.0 + WIN11_PAD - 6.0).min(max_h);
        return (w, h);
    }
    let pins = pinned(st).len().div_ceil(COLS).clamp(1, 3) as f32;
    let rec = if st.cfg.search.recent { st.recent.len().min(6).div_ceil(2) as f32 } else { 0.0 };
    // Pins, recent files and the beginning of all apps, so that it is clear there is more below.
    let apps = if listed(st).is_empty() { 0.0 } else { 34.0 + 2.4 * TILE };
    let list = 30.0 + pins * TILE + if rec > 0.0 { 34.0 + rec * 48.0 } else { 0.0 } + apps;
    (640.0, (PAD + 48.0 + 12.0 + list + 10.0 + 40.0 + PAD).min(ctx.h - 24.0))
}

fn modal_key(st: &State) -> String {
    if let Some(folder) = &st.start_folder {
        format!("folder:{folder}")
    } else if let Some(cat) = st.start_category {
        format!("cat:{cat:?}")
    } else {
        String::new()
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let panel = ui.p.area();
    let pad = if win11(st) && !searching(st) { WIN11_PAD } else { PAD };
    let mut a = panel.inset(pad, if win11(st) && !searching(st) { pad - 4.0 } else { pad });
    let top = a.cut_top(if win11(st) && !searching(st) { 44.0 } else { 48.0 });
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 14.5);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(if win11(st) { 44.0 } else { 40.0 });
    a.cut_bottom(10.0);

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    if win11(st) {
        let pb = foot.cut_right(38.0);
        ui.icon_button(pb.center(36.0, 36.0), g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))).tip = Some(tr("Power").into());
        foot.cut_right(4.0);
        let sb = foot.cut_right(34.0);
        ui.icon_button(sb.center(30.0, 30.0), g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())).tip = Some(tr("Windows settings").into());
    } else {
        for (gl, l, act) in [
            // Behind a menu, so that no single click turns the computer off.
            (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
            (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
        ] {
            let b = foot.cut_right(40.0);
            ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
        }
    }

    ui.out.body = Some((a, body_height(st, a.w)));
    if win11(st) && (st.start_category.is_some() || st.start_folder.is_some()) {
        ui.out.modal = Some(ModalSpec { key: modal_key(st), card: overlay_card_rect(panel), origin: st.start_origin, scrim: 0.48, dismiss: Act::StartCategory(None) });
    }
}

/// Floating Category / Folder modal card chrome in card-local coordinates.
pub fn modal_draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let card = ui.p.area();
    ui.p.fill(card, 20.0, c.solid.alpha(0.96));
    ui.p.stroke(card, 20.0, 1.0, c.line);
    let title = if let Some(folder) = &st.start_folder {
        folder.clone()
    } else if let Some(cat) = st.start_category {
        tr(cat.name()).to_string()
    } else {
        String::new()
    };
    let mut inner = card.inset(20.0, 14.0);
    let mut head = inner.cut_top(42.0);
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::StartCategory(None));
    if st.start_folder.is_some() && st.start_category.is_some() {
        ui.icon_button(head.cut_left(30.0).center(28.0, 28.0), g::BACK, tr("Back"), Act::StartFolder(st.start_category, None));
        head.cut_left(6.0);
    }
    ui.text(&title, head, 16.0, 600, c.text);
    inner.cut_top(6.0);
    ui.out.body = Some((inner, overlay_height(st)));
}

/// Floating Category / Folder modal scrolled body.
pub fn modal_body(ui: &mut Ui) {
    let a = ui.p.area();
    body_overlay(ui, a);
}

fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn tile(ui: &mut Ui, r: Rect, id: &str) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    ui.spot(q, &name, 16.0, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

/// Windows 11 style tile with centered icon and 2-line wrapped app label.
fn tile_win11(ui: &mut Ui, r: Rect, id: &str, icon_sz: f32) {
    let name = ui.st.app_name(id);
    let q = r.inset(2.0, 2.0);
    ui.spot(q, &name, 12.0, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - icon_sz / 2.0, q.y + 9.0, icon_sz, icon_sz));
    let label_y = q.y + 9.0 + icon_sz + 5.0;
    let label_h = (q.bottom() - label_y - 2.0).max(16.0);
    ui.p.text(&name, rect(q.x + 2.0, label_y, q.w - 4.0, label_h), TextStyle { size: 11.5, weight: 400, align: Align::Center, color: ui.c.text, wrap: true });
}

/// Draws a rounded 2x2 miniature icon box representing a subfolder (like WinRAR or Node.js).
fn folder_icon_box(ui: &Ui, r: Rect, items: &[usize], apps: &[smooth_platform::apps::App], box_sz: f32, mini_sz: f32) {
    let b = r.center(box_sz, box_sz);
    ui.p.fill(b, 9.0, ui.c.card);
    ui.p.stroke(b, 9.0, 1.0, ui.c.line);
    let mut inner = b.inset(3.5, 3.5);
    let gap = 2.0;
    let mh = (inner.h - gap) / 2.0;
    let mt = inner.cut_top(mh).columns(2, gap);
    inner.cut_top(gap);
    let mb = inner.cut_top(mh).columns(2, gap);
    let slots = [mt[0], mt[1], mb[0], mb[1]];
    let sz = mini_sz.min(mh);
    for (&mr, &idx) in slots.iter().zip(items.iter().take(4)) {
        if let Some(app) = apps.get(idx) {
            let key = ui.st.cfg.bar.icons.get(&app.id).map_or(app.id.as_str(), |s| s.as_str());
            ui.picture(&IconRef::App(key.into()), mr.center(sz, sz));
        }
    }
}

fn folder_tile_win11(ui: &mut Ui, r: Rect, cat: Option<Category>, name: &str, items: &[usize], apps: &[smooth_platform::apps::App]) {
    let q = r.inset(2.0, 2.0);
    ui.spot(q, name, 12.0, Act::StartFolder(cat, Some(name.to_string())));
    let icon_r = rect(q.cx() - 20.0, q.y + 8.0, 40.0, 40.0);
    folder_icon_box(ui, icon_r, items, apps, 38.0, 14.0);
    let label_y = q.y + 8.0 + 40.0 + 4.0;
    let label_h = (q.bottom() - label_y - 2.0).max(16.0);
    ui.p.text(name, rect(q.x + 2.0, label_y, q.w - 4.0, label_h), TextStyle { size: 11.5, weight: 400, align: Align::Center, color: ui.c.text, wrap: true });
}

fn recent_grid(ui: &mut Ui, a: &mut Rect, heading: &'static str) {
    let (st, c) = (ui.st, ui.c);
    let n = recent(st);
    if n == 0 {
        return;
    }
    ui.text(heading, a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    for row in st.recent[..n].chunks(2) {
        for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
            r = r.inset(2.0, 2.0);
            ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
            r.cut_left(8.0);
            ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
            r.cut_left(10.0);
            ui.text(name, r, 12.5, 400, c.text);
        }
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    if searching(st) {
        return results_body(ui, a);
    }
    if win11(st) {
        return body_win11(ui, a);
    }
    ui.text(tr("Pinned"), a.cut_top(30.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    let pins = pinned(st);
    if pins.is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    for row in pins.chunks(COLS) {
        for (id, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, id);
        }
    }
    recent_grid(ui, &mut a, tr("Recent"));
    // The list takes a moment after the start.
    if !listed(st).is_empty() {
        ui.text(tr("All apps"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    }
    for row in listed(st).chunks(COLS) {
        for (app, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, &app.id);
        }
    }
}

fn body_overlay(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let apps = listed(st);
    if let Some(folder) = &st.start_folder {
        let idxs = folder_apps(st, folder);
        for chunk in idxs.chunks(OVERLAY_COLS) {
            for (&idx, r) in chunk.iter().zip(a.cut_top(OVERLAY_TILE).columns(OVERLAY_COLS, 2.0)) {
                tile_win11(ui, r, &apps[idx].id, 38.0);
            }
        }
        return;
    }
    let Some(cat) = st.start_category else { return };
    let entries = category_entries(st, cat);
    for chunk in entries.chunks(OVERLAY_COLS) {
        for (entry, r) in chunk.iter().zip(a.cut_top(OVERLAY_TILE).columns(OVERLAY_COLS, 2.0)) {
            match entry {
                StartEntry::App(idx) => tile_win11(ui, r, &apps[*idx].id, 38.0),
                StartEntry::Folder { name, items } => folder_tile_win11(ui, r, Some(cat), name, items, apps),
            }
        }
    }
}

fn body_win11(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let pins = pinned(st);
    let mut phead = a.cut_top(36.0).inset(6.0, 0.0);
    if pins.len() > WIN11_PIN_COLLAPSED {
        let (label, chev) = if st.cfg.search.start_pins_expanded { (tr("Show less"), g::UP) } else { (tr("Show all"), g::DOWN) };
        let bw = ui.p.measure(label, 12.0, 600) + 34.0;
        let br = phead.cut_right(bw).center(bw, 26.0);
        let mut inner = br.inset(8.0, 0.0);
        ui.p.icon(chev, inner.cut_right(14.0), 10.0, c.dim);
        ui.text(label, inner, 12.0, 600, c.text);
        ui.spot(br, label, 8.0, Act::StartPinsExpand);
    }
    ui.text(tr("Pinned"), phead, 13.5, 600, c.text);

    let shown = if st.cfg.search.start_pins_expanded { &pins[..] } else { &pins[..pins.len().min(WIN11_PIN_COLLAPSED)] };
    if shown.is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(WIN11_TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    } else {
        for row in shown.chunks(WIN11_COLS) {
            for (id, r) in row.iter().zip(a.cut_top(WIN11_TILE).columns(WIN11_COLS, 0.0)) {
                tile_win11(ui, r, id, 34.0);
            }
        }
    }

    recent_grid(ui, &mut a, tr("Recommended"));

    let apps = listed(st);
    if apps.is_empty() {
        return;
    }
    let mut ahead = a.cut_top(42.0).inset(6.0, 4.0);
    let cur = st.cfg.search.apps_view;
    let mode_label = match cur {
        StartAppsView::Category => tr("Category"),
        StartAppsView::Grid => tr("Grid"),
        StartAppsView::List => tr("List"),
    };
    let drop_text = format!("{} {mode_label}", tr("View:"));
    let dw = ui.p.measure(&drop_text, 12.0, 600) + 34.0;
    let dr = ahead.cut_right(dw).center(dw, 28.0);
    let mut d_in = dr.inset(10.0, 0.0);
    ui.p.icon(g::DOWN, d_in.cut_right(12.0), 10.0, c.dim);
    ui.text(&drop_text, d_in, 12.0, 600, c.text);
    ui.spot(dr, &drop_text, 8.0, Act::Open(What::Menu(Menu::StartView)));
    ui.text(tr("All"), ahead, 13.5, 600, c.text);

    match cur {
        StartAppsView::Category => {
            let side = cat_card_side(a.w);
            let groups = ranked_categories(st);
            for row_groups in groups.chunks(CAT_GRID_COLS) {
                let row_r = a.cut_top(side + CAT_LABEL_H + CAT_GAP_Y);
                let cols = row_r.columns(CAT_GRID_COLS, CAT_GAP_X);
                for ((cat, idxs), col_r) in row_groups.iter().zip(cols) {
                    let entries = collapse_folders(idxs, apps, |app| &app.folder);
                    let card_r = rect(col_r.x, col_r.y, col_r.w, side);
                    let label_r = rect(col_r.x, card_r.bottom() + 4.0, col_r.w, CAT_LABEL_H - 4.0);
                    ui.p.fill(card_r, 14.0, c.card);
                    ui.p.stroke(card_r, 14.0, 1.0, c.line);
                    ui.center(tr(cat.name()), label_r, 12.5, 400, c.text);
                    // Register category spot FIRST so individual large app icons added after it win hit-testing (rposition).
                    let open_cat = rect(col_r.x, col_r.y, col_r.w, side + CAT_LABEL_H);
                    ui.spot(open_cat, tr(cat.name()), 14.0, Act::StartCategory(Some(*cat))).glow = Some(14.0);

                    let mut inner = card_r.inset(16.0, 16.0);
                    let gap = 12.0;
                    let q_h = (inner.h - gap) / 2.0;
                    let top_cols = inner.cut_top(q_h).columns(2, gap);
                    inner.cut_top(gap);
                    let bot_cols = inner.cut_top(q_h).columns(2, gap);
                    let quads = [top_cols[0], top_cols[1], bot_cols[0], bot_cols[1]];
                    let big = (q_h - 14.0).clamp(24.0, CAT_BIG_ICON_MAX);
                    let has_cluster = entries.len() > 4;

                    for (slot, &qr) in quads.iter().enumerate() {
                        if slot == 3 && has_cluster {
                            let mut mini = qr.inset(4.0, 4.0);
                            let mgap = 4.0;
                            let mh = (mini.h - mgap) / 2.0;
                            let mt = mini.cut_top(mh).columns(2, mgap);
                            mini.cut_top(mgap);
                            let mb = mini.cut_top(mh).columns(2, mgap);
                            let minis = [mt[0], mt[1], mb[0], mb[1]];
                            let icon_sz = (mh - 4.0).clamp(12.0, CAT_MINI_ICON_MAX);
                            for (&mr, entry) in minis.iter().zip(entries.iter().skip(3).take(4)) {
                                let idx = match entry {
                                    StartEntry::App(i) => Some(*i),
                                    StartEntry::Folder { items, .. } => items.first().copied(),
                                };
                                if let Some(idx) = idx {
                                    let app = &apps[idx];
                                    let key = st.cfg.bar.icons.get(&app.id).map_or(app.id.as_str(), |s| s.as_str());
                                    ui.picture(&IconRef::App(key.into()), mr.center(icon_sz, icon_sz));
                                }
                            }
                            ui.spot(qr, tr(cat.name()), 10.0, Act::StartCategory(Some(*cat)));
                        } else if let Some(entry) = entries.get(slot) {
                            match entry {
                                StartEntry::App(idx) => {
                                    let app = &apps[*idx];
                                    ui.spot(qr, &app.name, 10.0, Act::Launch(app.id.clone())).alt = Act::Open(What::Menu(Menu::StartApp(app.id.clone())));
                                    let key = st.cfg.bar.icons.get(&app.id).map_or(app.id.as_str(), |s| s.as_str());
                                    ui.picture(&IconRef::App(key.into()), qr.center(big, big));
                                }
                                StartEntry::Folder { name, items } => {
                                    ui.spot(qr, name, 10.0, Act::StartFolder(Some(*cat), Some(name.clone())));
                                    folder_icon_box(ui, qr, items, apps, big, (big * 0.38).clamp(10.0, 13.0));
                                }
                            }
                        }
                    }
                }
            }
        }
        StartAppsView::Grid => {
            let all_idx: Vec<usize> = (0..apps.len()).collect();
            let entries = collapse_folders(&all_idx, apps, |app| &app.folder);
            for (letter, idxs) in group_by_letter(&entries, |e| match e {
                StartEntry::App(i) => apps[*i].name.as_str(),
                StartEntry::Folder { name, .. } => name.as_str(),
            }) {
                ui.text(&letter.to_string(), a.cut_top(LETTER_H).inset(8.0, 0.0), 12.5, 600, c.accent);
                for chunk in idxs.chunks(WIN11_COLS) {
                    for (&ei, r) in chunk.iter().zip(a.cut_top(WIN11_TILE).columns(WIN11_COLS, 0.0)) {
                        match &entries[ei] {
                            StartEntry::App(idx) => tile_win11(ui, r, &apps[*idx].id, 34.0),
                            StartEntry::Folder { name, items } => folder_tile_win11(ui, r, None, name, items, apps),
                        }
                    }
                }
            }
        }
        StartAppsView::List => {
            let all_idx: Vec<usize> = (0..apps.len()).collect();
            let entries = collapse_folders(&all_idx, apps, |app| &app.folder);
            for (letter, idxs) in group_by_letter(&entries, |e| match e {
                StartEntry::App(i) => apps[*i].name.as_str(),
                StartEntry::Folder { name, .. } => name.as_str(),
            }) {
                ui.text(&letter.to_string(), a.cut_top(LETTER_H).inset(8.0, 0.0), 12.5, 600, c.accent);
                for ei in idxs {
                    let mut r = a.cut_top(LIST_ROW).inset(4.0, 2.0);
                    match &entries[ei] {
                        StartEntry::App(idx) => {
                            let app = &apps[*idx];
                            ui.spot(r, &app.name, 10.0, Act::Launch(app.id.clone())).alt = Act::Open(What::Menu(Menu::StartApp(app.id.clone())));
                            r.cut_left(8.0);
                            let key = st.cfg.bar.icons.get(&app.id).map_or(app.id.as_str(), |s| s.as_str());
                            ui.picture(&IconRef::App(key.into()), r.cut_left(28.0).center(24.0, 24.0));
                            r.cut_left(10.0);
                            ui.text(&app.name, r, 13.0, 400, c.text);
                        }
                        StartEntry::Folder { name, items } => {
                            ui.spot(r, name, 10.0, Act::StartFolder(None, Some(name.clone())));
                            ui.p.icon(g::RIGHT, r.cut_right(20.0), 11.0, c.dim);
                            r.cut_left(8.0);
                            folder_icon_box(ui, r.cut_left(28.0), items, apps, 24.0, 9.0);
                            r.cut_left(10.0);
                            ui.text(name, r, 13.0, 400, c.text);
                        }
                    }
                }
            }
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let tab_items: Vec<_> = smooth_core::search::SearchTab::ALL.into_iter().map(|t| (crate::search::tab_label(t).to_string(), t == st.search_tab, Act::SearchTab(t))).collect();
    ui.segments(a.cut_top(32.0), &tab_items);
    a.cut_top(10.0);

    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("Tab", tr("Filter")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 16.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(10.0);

    let sections = crate::search::sections(&st.results, st.search_tab);
    let visible: Vec<usize> = sections.iter().flat_map(|s| s.items.iter().copied()).collect();
    let mut side = a.cut_right(a.w * 0.44);
    a.cut_right(14.0);
    if visible.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    let body_h: f32 = sections
        .iter()
        .map(|s| {
            let rh = if s.group == smooth_core::search::SearchGroup::BestMatch { BEST_ROW } else { SEARCH_ROW };
            SEARCH_HEAD + s.items.len() as f32 * rh + 4.0
        })
        .sum();
    ui.out.body = Some((a, body_h));

    let chosen_pos = st.selected.min(visible.len().saturating_sub(1));
    let real_idx = visible[chosen_pos];
    let Some(h) = st.results.get(real_idx) else { return };
    ui.card(side);
    side = side.inset(14.0, 14.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 74.0 } else { 56.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 70.0)),
        i => ui.picture(i, pic.center(52.0, 52.0)),
    }
    side.cut_top(8.0);
    let title_h = ui.p.shared().measure(&h.title, 15.0, 600, Some(side.w)).1.clamp(22.0, 42.0);
    ui.p.text(&h.title, side.cut_top(title_h), TextStyle { size: 15.0, weight: 600, align: Align::Center, color: c.text, wrap: true });
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(18.0), 12.0, 400, c.dim);

    // Rich metadata block (Windows 11 Search details pane).
    let mut meta: Vec<(&'static str, String)> = Vec::new();
    meta.push((tr("Type"), h.kind.to_string()));
    if !h.path.is_empty() {
        meta.push((tr("Location"), h.path.clone()));
    }
    if let Some(sz) = h.size {
        meta.push((tr("Size"), bytes(sz)));
    }
    if let Some(m) = h.modified.filter(|&m| m > 0) {
        let d = smooth_core::date::Date::of(m);
        let when = format!("{:04}-{:02}-{:02} {}", d.y, d.m, d.d, st.clock(smooth_core::date::minutes(m)));
        meta.push((tr("Modified"), when));
    }
    if meta.len() > 1 || !h.path.is_empty() {
        side.cut_top(8.0);
        ui.p.fill(side.cut_top(1.0), 0.0, c.line);
        side.cut_top(6.0);
        for (label, val) in meta {
            if side.h < 20.0 {
                break;
            }
            let mut mr = side.cut_top(19.0);
            let lw = 76.0;
            ui.text(label, mr.cut_left(lw), 11.5, 600, c.faint);
            ui.text(&val, mr, 11.5, 400, c.dim);
        }
    }

    side.cut_top(10.0);
    ui.button(side.cut_top(34.0), None, tr("Open"), Kind::Primary, Act::Result(real_idx));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(30.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 12.5, 400, if bad { c.bad } else { c.text });
    }
    let quick: Vec<(char, String, Act)> = if !h.quick.is_empty() {
        h.quick.clone()
    } else if let Act::Launch(id) = &h.act {
        st.search_jump
            .as_ref()
            .filter(|(k, _)| k == id)
            .map(|(_, entries)| {
                entries
                    .iter()
                    .take(5)
                    .map(|e| {
                        let gl = if e.is_task { g::BOLT } else { g::FILE };
                        let act = if !e.args.is_empty() { Act::LaunchCommand(e.target.clone(), e.args.clone(), false) } else { Act::Url(e.target.clone()) };
                        (gl, e.title.clone(), act)
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else {
        vec![]
    };
    if !quick.is_empty() && side.h >= 54.0 {
        side.cut_top(8.0);
        ui.p.fill(side.cut_top(1.0), 0.0, c.line);
        side.cut_top(6.0);
        ui.text(tr("Quick access"), side.cut_top(20.0).inset(6.0, 0.0), 11.5, 600, c.faint);
        for (gl, label, act) in quick.into_iter().take(5) {
            if side.h < 28.0 {
                break;
            }
            let mut r = side.cut_top(28.0);
            ui.spot(r, &label, 9.0, act);
            r.cut_left(10.0);
            ui.p.icon(gl, r.cut_left(16.0), 12.5, c.dim);
            r.cut_left(8.0);
            ui.text(&label, r, 12.0, 400, c.text);
        }
    }
}

fn results_body(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let sections = crate::search::sections(&st.results, st.search_tab);
    let mut flat = 0usize;
    let total: usize = sections.iter().map(|s| s.items.len()).sum();
    let selected = st.selected.min(total.saturating_sub(1));
    for sec in sections {
        let is_best = sec.group == smooth_core::search::SearchGroup::BestMatch;
        let row_h = if is_best { BEST_ROW } else { SEARCH_ROW };
        ui.text(crate::search::group_label(sec.group), a.cut_top(SEARCH_HEAD).inset(8.0, 0.0), 11.5, 600, c.faint);
        for real_idx in sec.items {
            let Some(h) = st.results.get(real_idx) else { continue };
            let r = a.cut_top(row_h);
            let q = r.inset(2.0, 1.5);
            let is_sel = flat == selected;
            if is_best && !is_sel {
                ui.p.fill(q, 12.0, c.card);
            }
            if is_sel {
                ui.out.ring = Some((q, 12.0));
            }
            let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 12.0, Act::Result(real_idx));
            s.role = Role::Radio(is_sel);
            s.alt = match (&h.act, &h.icon) {
                (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
                (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
                _ => Act::None,
            };
            let mut row = q.inset(10.0, 0.0);
            let icon_sz = if is_best { 32.0 } else { 26.0 };
            ui.picture(&h.icon, row.cut_left(icon_sz + 2.0).center(icon_sz, icon_sz));
            row.cut_left(10.0);
            let kw = ui.p.measure(h.kind, 11.0, 400) + 4.0;
            ui.right(h.kind, row.cut_right(kw), 11.0, 400, c.faint);
            row.cut_right(8.0);
            if h.sub.is_empty() {
                ui.text(&h.title, row, if is_best { 14.0 } else { 13.0 }, 600, c.text);
            } else {
                let top_off = if is_best { 7.0 } else { 4.0 };
                ui.text(&h.title, rect(row.x, row.y + top_off, row.w, 20.0), if is_best { 14.0 } else { 13.0 }, 600, c.text);
                ui.text(&h.sub, rect(row.x, row.y + top_off + 19.0, row.w, 16.0), 11.5, 400, c.dim);
            }
            flat += 1;
        }
        a.cut_top(4.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn sample_state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.search.start_style = StartStyle::Win11;
        st.cfg.bar.start_pins = Some((0..20).map(|i| format!("app{i}")).collect());
        for (id, name, folder) in [
            ("vscode", "VS Code", ""),
            ("wt", "Terminal", ""),
            ("docker", "Docker", ""),
            ("git", "Git Bash", ""),
            ("postman", "Postman", ""),
            ("chrome", "Chrome", ""),
            ("discord", "Discord", ""),
            ("slack", "Slack", ""),
            ("notion", "Notion", ""),
            ("rar1", "WinRAR", "WinRAR"),
            ("rar2", "WinRAR help", "WinRAR"),
            ("rar3", "Console RAR manual", "WinRAR"),
        ] {
            st.apps.push(smooth_platform::apps::App { id: id.into(), name: name.into(), folder: folder.into(), ..Default::default() });
        }
        st
    }

    #[test]
    fn win11_start_matches_folder_cards_subfolders_and_frecency() {
        let (_q, gfx) = test_gfx();
        let mut st = sample_state();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let area_w = WIN11_W - 2.0 * WIN11_PAD;
        let h_collapsed = body_height(&st, area_w);
        st.cfg.search.start_pins_expanded = true;
        assert!(body_height(&st, area_w) > h_collapsed);
        st.cfg.search.start_pins_expanded = false;

        // Chrome footer: Power + Windows Settings, no Lock button.
        let (pw, ph) = size(&st, ctx);
        let chrome_layer = gfx.layer().unwrap();
        let mut chrome_out = Out::default();
        chrome_layer
            .paint(pw, ph, 1.0, |p| {
                let mut ui = Ui::new(p, &st, ctx);
                draw(&mut ui);
                chrome_out = ui.out;
            })
            .unwrap();
        assert!(chrome_out.spots.iter().any(|s| matches!(s.act, Act::Open(What::Menu(Menu::Power)))));
        assert!(chrome_out.spots.iter().any(|s| matches!(&s.act, Act::Url(u) if u == "ms-settings:")));
        assert!(!chrome_out.spots.iter().any(|s| matches!(s.act, Act::Session(Session::Lock))));

        // Category view renders Utilities & Tools (with WinRAR folder), Productivity, Developer Tools.
        let body_layer = gfx.layer().unwrap();
        let mut body_out = Out::default();
        body_layer
            .paint(area_w, h_collapsed, 1.0, |p| {
                let mut ui = Ui::new(p, &st, ctx);
                body(&mut ui);
                body_out = ui.out;
            })
            .unwrap();
        assert!(body_out.spots.iter().any(|s| matches!(s.act, Act::Open(What::Menu(Menu::StartView)))));
        assert!(body_out.spots.iter().any(|s| matches!(s.act, Act::StartPinsExpand)));
        assert!(body_out.spots.iter().any(|s| matches!(&s.act, Act::StartFolder(Some(Category::UtilitiesAndTools), Some(f)) if f == "WinRAR")));

        // Open Utilities & Tools overlay -> emits ModalSpec while keeping Start body underneath.
        st.start_category = Some(Category::UtilitiesAndTools);
        let mut ov_chrome = Out::default();
        chrome_layer
            .paint(pw, ph, 1.0, |p| {
                let mut ui = Ui::new(p, &st, ctx);
                draw(&mut ui);
                ov_chrome = ui.out;
            })
            .unwrap();
        let ov_spec = ov_chrome.modal.expect("modal spec must be emitted when category is open");
        assert_eq!(ov_spec.key, "cat:UtilitiesAndTools");
        assert!(matches!(ov_spec.dismiss, Act::StartCategory(None)));
        assert_eq!(ov_chrome.body.unwrap().1, h_collapsed, "underlying Start body must stay alive with full height");
        let mut modal_chrome = Out::default();
        chrome_layer
            .paint(ov_spec.card.w, ov_spec.card.h, 1.0, |p| {
                let mut ui = Ui::new(p, &st, ctx);
                modal_draw(&mut ui);
                modal_chrome = ui.out;
            })
            .unwrap();
        assert!(modal_chrome.spots.iter().any(|s| matches!(s.act, Act::StartCategory(None))));
        let (ov_area, ov_h) = modal_chrome.body.unwrap();
        let mut ov_body = Out::default();
        body_layer
            .paint(ov_area.w, ov_h, 1.0, |p| {
                let mut ui = Ui::new(p, &st, ctx);
                modal_body(&mut ui);
                ov_body = ui.out;
            })
            .unwrap();
        assert!(ov_body.spots.iter().any(|s| matches!(&s.act, Act::StartFolder(Some(Category::UtilitiesAndTools), Some(f)) if f == "WinRAR")));

        // Drill into WinRAR subfolder -> modal key updates, Back button present + all 3 WinRAR shortcuts shown.
        st.start_folder = Some("WinRAR".into());
        let mut sub_start = Out::default();
        chrome_layer
            .paint(pw, ph, 1.0, |p| {
                let mut ui = Ui::new(p, &st, ctx);
                draw(&mut ui);
                sub_start = ui.out;
            })
            .unwrap();
        let sub_spec = sub_start.modal.expect("modal spec must remain open for subfolder");
        assert_eq!(sub_spec.key, "folder:WinRAR");
        let mut sub_chrome = Out::default();
        chrome_layer
            .paint(sub_spec.card.w, sub_spec.card.h, 1.0, |p| {
                let mut ui = Ui::new(p, &st, ctx);
                modal_draw(&mut ui);
                sub_chrome = ui.out;
            })
            .unwrap();
        assert!(sub_chrome.spots.iter().any(|s| matches!(s.act, Act::StartFolder(Some(Category::UtilitiesAndTools), None))));
        let (sub_area, sub_h) = sub_chrome.body.unwrap();
        let mut sub_body = Out::default();
        body_layer
            .paint(sub_area.w, sub_h, 1.0, |p| {
                let mut ui = Ui::new(p, &st, ctx);
                modal_body(&mut ui);
                sub_body = ui.out;
            })
            .unwrap();
        assert_eq!(sub_body.spots.iter().filter(|s| matches!(s.act, Act::Launch(_))).count(), 3);

        // Frecency pushes Developer Tools ahead of Utilities & Tools.
        let now = smooth_platform::util::now();
        st.usage.record("wt", now, 5.0);
        let cats = ranked_categories(&st);
        assert_eq!(cats[0].0, Category::DeveloperTools);
        assert_eq!(st.apps[cats[0].1[0]].id, "wt");

        // Verify icon constants are reduced as requested.
        assert_eq!(CAT_BIG_ICON_MAX, 34.0);
        assert_eq!(CAT_MINI_ICON_MAX, 15.0);
    }
}
