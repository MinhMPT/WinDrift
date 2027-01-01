//! Dedicated Local Music island popup (`Island::Music`).
//! Controls ONLY the built-in local mini music player (`st.local_track` / `st.local_cover` /
//! `st.local_library`), completely isolated from Windows SMTC players.
use crate::state::*;
use crate::ui::*;
use smooth_core::date::countdown;
use smooth_core::i18n::{pair, tr};
use smooth_core::rect;
use std::path::Path;

pub const W: f32 = 380.0;
const PAD: f32 = 16.0;
const CARD_H: f32 = 152.0;
const HEAD_H: f32 = 28.0;
const ROW: f32 = 38.0;
const VOL_H: f32 = 34.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (W.min(ctx.w - 24.0), 480.0f32.min(ctx.h - 90.0))
}

fn track_label(path: &Path) -> String {
    path.file_stem().or_else(|| path.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);

    // 1. Top control card (isolated local player only).
    let card_r = a.cut_top(CARD_H);
    a.cut_top(12.0);
    let playing = st.local_track.as_ref().is_some_and(|t| t.playing);
    let tint = st.local_cover.as_ref().and_then(|k| k.2).filter(|_| st.cfg.look.album_colour && st.pal.edge.is_none()).unwrap_or(c.accent);
    if playing {
        ui.wash(card_r, 18.0, tint, 0.08);
    } else {
        ui.card(card_r);
    }
    let mut inner = card_r.inset(12.0, 12.0);
    let mut head = inner.cut_top(50.0);
    let cover = head.cut_left(48.0).center(48.0, 48.0);
    match &st.local_cover {
        Some(k) => ui.p.image(&k.1, cover, 11.0, 1.0),
        None => {
            ui.plate(cover, 11.0, c.track);
            ui.p.icon(g::MUSIC, cover, 22.0, if playing { tint } else { c.dim });
        }
    }
    head.cut_left(12.0);
    let badge_text = tr("Local Music");
    let badge_w = (ui.p.measure(badge_text, 10.5, 600) + 12.0).min(head.w);
    let badge = rect(head.x, head.y, badge_w, 17.0);
    ui.p.fill(badge, 8.5, tint.alpha(0.18));
    ui.center(badge_text, badge, 10.5, 600, tint);

    let (title, sub) = match &st.local_track {
        Some(t) => {
            let artist = if t.artist.is_empty() { tr("Local Music") } else { t.artist.as_str() };
            (t.title.as_str(), artist)
        }
        None => (tr("Local Music"), tr("Pick a track below")),
    };
    ui.text(title, rect(head.x, head.y + 18.0, head.w, 19.0), 13.5, 600, c.text);
    ui.text(sub, rect(head.x, head.y + 35.0, head.w, 15.0), 11.5, 400, c.dim);

    inner.cut_top(8.0);
    let ctrl_row = inner.cut_top(42.0);
    let group = ctrl_row.center(138.0, 40.0);
    let [prev_r, play_r, next_r] =
        [0.0, 49.0, 104.0].map(|x| ui.fixed(rect(group.x + x, group.y + if x == 49.0 { 0.0 } else { 3.0 }, if x == 49.0 { 40.0 } else { 34.0 }, if x == 49.0 { 40.0 } else { 34.0 }), group));
    let can_prev = st.local_track.as_ref().is_some_and(|t| t.can_prev || t.now() > 3.0);
    let can_next = st.local_track.as_ref().is_some_and(|t| t.can_next);
    if can_prev {
        ui.icon_button(prev_r, g::PREV, tr("Previous"), Act::LocalPrev);
    } else {
        ui.p.icon(g::PREV, prev_r, 15.0, c.faint.alpha(0.45));
    }
    ui.p.circle(play_r.cx(), play_r.cy(), 20.0, c.accent);
    ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, play_r, 16.0, c.on_accent);
    ui.spot(play_r, if playing { tr("Pause") } else { tr("Play") }, 20.0, Act::LocalToggle);
    if can_next {
        ui.icon_button(next_r, g::NEXT, tr("Next"), Act::LocalNext);
    } else {
        ui.p.icon(g::NEXT, next_r, 15.0, c.faint.alpha(0.45));
    }

    // Seek bar directly underneath the 3 transport buttons when duration is known.
    if let Some(t) = st.local_track.as_ref().filter(|t| t.duration > 0.0) {
        let now = t.now();
        let mut ends = [now, t.duration].map(|s| countdown(s as i64));
        let tw = ui.p.measure(&ends[1], 11.0, 400) + 8.0;
        if st.rtl {
            ends.reverse();
        }
        let mut row = inner.cut_bottom(18.0);
        ui.text(&ends[0], row.cut_left(tw), 11.0, 400, c.dim);
        ui.right(&ends[1], row.cut_right(tw), 11.0, 400, c.dim);
        let bar = rect(row.x, row.cy() - 2.0, row.w, 4.0);
        let v = (now / t.duration).clamp(0.0, 1.0) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(ui.fixed(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), bar), 2.0, tint);
        ui.p.circle(ui.fixed(rect(bar.x + bar.w * v, bar.y, 0.0, 4.0), bar).x, bar.cy(), 5.0, tint.mix(c.text, 0.3));
        let spot = ui.spot(row, tr("Position"), 0.0, Act::Slide(Slide::LocalSeek));
        (spot.role, spot.glow, spot.value) = (Role::Slider, None, v);
    }

    // 3. Bottom volume & mute bar.
    let mut vol = a.cut_bottom(VOL_H);
    a.cut_bottom(8.0);
    let v = if st.local_muted { 0.0 } else { st.local_volume.clamp(0.0, 1.0) };
    let mute_b =
        ui.icon_button(vol.cut_left(30.0).center(28.0, 28.0), if st.local_muted { g::MUTE } else { super::bar::loud(v) }, if st.local_muted { tr("Unmute") } else { tr("Mute") }, Act::LocalMute);
    mute_b.role = Role::Toggle(st.local_muted);
    let pct = super::bar::percent(v);
    let pw = ui.p.measure(&pct, 12.0, 400).max(34.0) + 6.0;
    ui.right(&pct, vol.cut_right(pw), 12.0, 400, c.dim);
    let line = vol.inset(6.0, 0.0);
    let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
    ui.p.fill(bar, 2.0, c.track);
    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
    ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.5, c.text);
    let s = ui.spot(line, &pair(tr("Volume"), tr("Local player")), 0.0, Act::Slide(Slide::LocalVolume));
    (s.role, s.glow, s.value) = (Role::Slider, None, v);

    // 2. Middle section: header (`Local · N`) + scrollable library.
    let mut hdr = a.cut_top(HEAD_H);
    a.cut_top(4.0);
    ui.icon_button(hdr.cut_right(28.0).center(26.0, 26.0), g::ADD, tr("Open files…"), Act::OpenMusic).tip = Some(tr("Open files…").into());
    hdr.cut_right(2.0);
    ui.icon_button(hdr.cut_right(28.0).center(26.0, 26.0), g::FOLDER, tr("Choose folder…"), Act::PickMusicFolder).tip = Some(tr("Choose folder…").into());
    ui.text(&format!("{} · {}", tr("Local"), st.local_library.len()), hdr, 12.5, 600, c.dim);

    if st.local_library.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, (a.h - 42.0).max(60.0)), g::MUSIC, tr("No local music yet"), tr("Choose a folder or open audio files"));
        let btns = rect(a.cx() - 130.0, a.bottom() - 40.0, 260.0, 32.0);
        let [pick_b, open_b] = btns.columns(2, 8.0)[..] else { return };
        ui.button(pick_b, Some(g::FOLDER), tr("Choose folder…"), Kind::Primary, Act::PickMusicFolder);
        ui.button(open_b, Some(g::ADD), tr("Open files…"), Kind::Quiet, Act::OpenMusic);
        return;
    }

    ui.out.body = Some((a, st.local_library.len() as f32 * ROW));
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for (idx, path) in st.local_library.iter().enumerate() {
        let r = a.cut_top(ROW).inset(0.0, 1.0);
        if !ui.p.sees(r) {
            continue;
        }
        let active = st.local_index == Some(idx);
        let playing = active && st.local_track.as_ref().is_some_and(|t| t.playing);
        let name = track_label(path);
        if active {
            ui.chosen(r, 10.0, 0.16);
        }
        let s = ui.spot(r, &name, 10.0, Act::LocalPlayIndex(idx));
        s.role = Role::Radio(active);
        let mut inner = r.inset(10.0, 0.0);
        let icon = if playing {
            g::PLAY
        } else if active {
            g::PAUSE
        } else {
            g::MUSIC
        };
        ui.p.icon(icon, inner.cut_left(18.0), 12.0, if active { c.accent } else { c.faint });
        inner.cut_left(8.0);
        ui.p.verbatim(|| ui.text(&name, inner, 12.5, if active { 600 } else { 400 }, if active { c.text } else { c.dim }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_popup_size_fits_standard_and_narrow_screens() {
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        assert_eq!(size(ctx), (W, 480.0));
        let narrow = Ctx { apps: 0, monitor: 0, w: 360.0, h: 500.0 };
        assert_eq!(size(narrow), (336.0, 410.0));
    }

    #[test]
    fn music_popup_renders_empty_and_library_states() {
        use std::path::PathBuf;
        use windows::Win32::System::WinRT::*;
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(ctx);
        let gfx = smooth_compose::Gfx::new().unwrap();

        let mut empty_out = Out::default();
        gfx.offscreen(w as u32, h as u32, 1.0, |p| {
            let mut ui = Ui::new(p, &st, ctx);
            draw(&mut ui);
            empty_out = ui.done();
        })
        .unwrap();
        assert!(empty_out.body.is_none());
        assert!(empty_out.spots.iter().any(|s| matches!(s.act, Act::PickMusicFolder)));
        assert!(empty_out.spots.iter().any(|s| matches!(s.act, Act::OpenMusic)));

        st.local_library = vec![PathBuf::from(r"D:\Music\One.flac"), PathBuf::from(r"D:\Music\Two.mp3")];
        st.local_index = Some(0);
        let mut list_out = Out::default();
        gfx.offscreen(w as u32, h as u32, 1.0, |p| {
            let mut ui = Ui::new(p, &st, ctx);
            draw(&mut ui);
            list_out = ui.done();
        })
        .unwrap();
        assert_eq!(list_out.body.map(|b| b.1), Some(2.0 * ROW));
    }
}
