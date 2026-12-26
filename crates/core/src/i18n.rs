//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static VIETNAMESE: AtomicBool = AtomicBool::new(false);

pub fn set_vietnamese(on: bool) {
    VIETNAMESE.store(on, Ordering::Relaxed);
}
pub fn vietnamese() -> bool {
    VIETNAMESE.load(Ordering::Relaxed)
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("vi.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}

pub fn tr(en: &'static str) -> &'static str {
    if vietnamese() {
        table().get(en).copied().unwrap_or(en)
    } else {
        en
    }
}
pub fn known(en: &str) -> bool {
    table().contains_key(en)
}

/// `n` of something, with Vietnamese noun phrase: `plural(5, "app", "apps", "ứng dụng")`.
pub fn plural(n: u64, one: &str, many: &str, vi: &str) -> String {
    let word = if vietnamese() {
        vi
    } else if n == 1 {
        one
    } else {
        many
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_VI: [&str; 12] = ["Tháng 1", "Tháng 2", "Tháng 3", "Tháng 4", "Tháng 5", "Tháng 6", "Tháng 7", "Tháng 8", "Tháng 9", "Tháng 10", "Tháng 11", "Tháng 12"];
const MONTHS_VI_LOW: [&str; 12] = ["tháng 1", "tháng 2", "tháng 3", "tháng 4", "tháng 5", "tháng 6", "tháng 7", "tháng 8", "tháng 9", "tháng 10", "tháng 11", "tháng 12"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_VI: [&str; 7] = ["Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy", "Chủ Nhật"];
const SHORT_VI: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

pub fn weekday(w: usize) -> &'static str {
    if vietnamese() {
        DAYS_VI[w % 7]
    } else {
        DAYS[w % 7]
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    if vietnamese() {
        SHORT_VI[w % 7]
    } else {
        &DAYS[w % 7][..3]
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    if vietnamese() {
        MONTHS_VI[i]
    } else {
        MONTHS[i]
    }
}
/// Capitalize the first character of a string.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `Thứ Năm, 24 tháng 12`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    if vietnamese() {
        format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_VI_LOW[i])
    } else {
        format!("{}, {} {}", weekday(d.weekday()), MONTHS[i], d.d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let f = |n| plural(n, "file", "files", "tệp");
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set_vietnamese(true);
        assert_eq!((0..7).map(weekday_short).collect::<Vec<_>>(), ["T2", "T3", "T4", "T5", "T6", "T7", "CN"]);
        assert_eq!((0..7).map(weekday).collect::<Vec<_>>(), ["Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy", "Chủ Nhật"]);
        assert_eq!([f(1), f(5)], ["1 tệp", "5 tệp"].map(String::from));
        assert_eq!(month(12), "Tháng 12");
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thứ Năm, 24 tháng 12");
        set_vietnamese(false);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }
}
