//! Floating panel listing active browser downloads and recently completed files.
use crate::state::*;
use crate::ui::*;
use smooth_core::downloads::{DownloadItem, DownloadState};
use smooth_core::i18n::tr;
use smooth_core::rect;

const W: f32 = 420.0;
const PAD: f32 = 16.0;
const HEAD_H: f32 = 34.0;
const ROW_H: f32 = 64.0;
const MAX_H: f32 = 440.0;

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let rows = st.downloads.len();
    let body_h = if rows == 0 { 112.0 } else { (rows as f32 * ROW_H).min(MAX_H - PAD * 2.0 - HEAD_H - 12.0) };
    (W.min(ctx.w - 24.0), (PAD * 2.0 + HEAD_H + 12.0 + body_h).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD_H);
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Close"), Act::Close);
    if let Some(dir) = smooth_platform::downloads::default_dir() {
        head.cut_right(4.0);
        ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::FOLDER, tr("Open Downloads folder"), Act::Url(dir.to_string_lossy().into_owned()));
    }
    if st.downloads.iter().any(DownloadItem::is_completed) {
        head.cut_right(6.0);
        let label = tr("Clear");
        let bw = ui.p.measure(label, 12.0, 600) + 20.0;
        ui.button(head.cut_right(bw).center(bw, 28.0), None, label, Kind::Quiet, Act::DownloadsClear);
    }
    let active = st.downloads.iter().filter(|d| d.is_active()).count();
    let title = if active > 0 { format!("{} ({active})", tr("Downloads")) } else { tr("Downloads").to_string() };
    ui.p.icon(g::DOWNLOAD, head.cut_left(22.0), 16.0, c.accent);
    head.cut_left(8.0);
    ui.text(&title, head, 15.0, 600, c.text);
    a.cut_top(12.0);
    if st.downloads.is_empty() {
        ui.empty(a, g::DOWNLOAD, tr("No downloads"), tr("Browser downloads appear here automatically"));
        return;
    }
    ui.out.body = Some((a, st.downloads.len() as f32 * ROW_H));
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area();
    for item in &st.downloads {
        let r = a.cut_top(ROW_H).inset(0.0, 3.0);
        draw_row(ui, item, r);
    }
}

/// Shared row renderer used by both the floating Downloads panel and Home's Downloads tab.
pub fn draw_row(ui: &mut Ui, item: &DownloadItem, r: smooth_core::Rect) {
    let c = ui.c;
    ui.p.fill(r, 12.0, c.card);
    let reveal_path = if item.is_completed() { item.path.clone() } else { item.temp_path.clone().unwrap_or_else(|| item.path.clone()) };
    let open_act = if item.is_completed() && !smooth_core::downloads::starts_something(&item.name) {
        Act::Url(item.path.clone())
    } else {
        Act::Reveal(reveal_path.clone())
    };
    ui.spot(r, &item.name, 12.0, open_act);

    let mut inner = r.inset(10.0, 8.0);
    let icon_r = inner.cut_left(32.0).center(28.0, 28.0);
    if item.is_completed() {
        ui.picture(&IconRef::File(item.path.clone()), icon_r);
    } else {
        ui.p.fill(icon_r, 8.0, c.accent.alpha(0.16));
        ui.p.icon(g::DOWNLOAD, icon_r, 15.0, c.accent);
    }
    inner.cut_left(10.0);

    ui.icon_button(inner.cut_right(28.0).center(26.0, 26.0), g::CLOSE, tr("Dismiss"), Act::DownloadDismiss(item.id.clone()));
    inner.cut_right(2.0);
    ui.icon_button(inner.cut_right(28.0).center(26.0, 26.0), g::FOLDER, tr("Show in folder"), Act::Reveal(reveal_path));
    inner.cut_right(6.0);

    ui.text(&item.name, inner.cut_top(18.0), 13.0, 600, c.text);
    let status = status_line(&ui.st.cfg.bar, item);
    ui.text(&status, inner.cut_top(16.0), 11.5, 400, if item.is_completed() { c.good } else { c.dim });

    if item.state == DownloadState::Active {
        let bar = rect(inner.x, inner.bottom() - 4.0, inner.w, 4.0);
        ui.p.fill(bar, 2.0, c.track);
        let frac = item.progress().unwrap_or(0.35);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * frac).max(6.0), 4.0), 2.0, c.accent);
    }
}

pub fn status_line(bar: &smooth_core::config::Bar, item: &DownloadItem) -> String {
    match item.state {
        DownloadState::Completed => format!("{} · {}", tr("Download complete"), bytes(item.received)),
        DownloadState::Active => {
            let mut parts = Vec::with_capacity(3);
            if let Some(total) = item.total.filter(|&t| t > 0) {
                parts.push(format!("{} / {}", bytes(item.received), bytes(total)));
            } else {
                parts.push(bytes(item.received));
            }
            if let Some(p) = item.progress() {
                parts.push(super::bar::percent(p));
            }
            if item.speed > 1.0 {
                parts.push(super::bar::speed(bar, item.speed));
            }
            parts.join(" · ")
        }
    }
}
