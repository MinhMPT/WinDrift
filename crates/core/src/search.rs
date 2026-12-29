//! Ranking for Start and Alt+Tab: accent-blind, forgiving, and fast enough to run on every key.

/// Filter tabs shown at the top of Start search (Windows 11 Search style).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchTab {
    #[default]
    All,
    Apps,
    Documents,
    Settings,
    Web,
}

impl SearchTab {
    pub const ALL: [SearchTab; 5] = [Self::All, Self::Settings, Self::Apps, Self::Documents, Self::Web];
    pub fn step(self, dir: isize) -> Self {
        let i = Self::ALL.iter().position(|&t| t == self).unwrap_or(0) as isize;
        let next = (i + dir).rem_euclid(Self::ALL.len() as isize) as usize;
        Self::ALL[next]
    }
}

/// Visual result grouping in Start search.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SearchGroup {
    BestMatch,
    Apps,
    Documents,
    Folders,
    Settings,
    Commands,
    Windows,
    Web,
}

pub fn fold(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'ą' | 'á' | 'à' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' | 'ä' | 'å' => 'a',
        'ć' | 'ç' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'ę' | 'é' | 'è' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' | 'ë' | 'ě' => 'e',
        'í' | 'ì' | 'ỉ' | 'ĩ' | 'ị' | 'î' | 'ï' => 'i',
        'ł' | 'ľ' | 'ĺ' => 'l',
        'ń' | 'ñ' | 'ň' => 'n',
        'ó' | 'ò' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ớ' | 'ờ' | 'ở' | 'ỡ' | 'ợ' | 'ö' | 'ø' | 'ő' => 'o',
        'ř' | 'ŕ' => 'r',
        'ś' | 'š' | 'ß' | 'ș' | 'ş' => 's',
        'ť' | 'ț' | 'ţ' => 't',
        'ú' | 'ù' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' | 'û' | 'ü' | 'ů' | 'ű' => 'u',
        'ý' | 'ỳ' | 'ỷ' | 'ỹ' | 'ỵ' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        c => c,
    }
}

/// Higher is better; `None` when `query` does not match. Every query word must match somewhere.
pub fn score(query: &str, name: &str) -> Option<i32> {
    let name: Vec<char> = name.chars().collect();
    let low: Vec<char> = name.iter().map(|&c| fold(c)).collect();
    let start = |i: usize| i == 0 || !low[i - 1].is_alphanumeric() || (name[i].is_uppercase() && name[i - 1].is_lowercase()) || (low[i].is_ascii_digit() && !low[i - 1].is_ascii_digit());
    let mut total = 0;
    let mut any = false;
    for word in query.split_whitespace() {
        any = true;
        let q: Vec<char> = word.chars().map(fold).collect();
        total += word_score(&q, &low, &start)?;
    }
    any.then_some(total - (low.len() as i32) / 4)
}

fn word_score(q: &[char], low: &[char], start: &dyn Fn(usize) -> bool) -> Option<i32> {
    let n = q.len();
    if n > low.len() {
        return None;
    }
    let mut best: Option<i32> = None;
    for i in 0..=low.len() - n {
        if low[i..i + n] == *q {
            let s = if i == 0 && n == low.len() {
                1000
            } else if i == 0 {
                800
            } else if start(i) {
                600
            } else {
                300 - i.min(40) as i32
            };
            best = best.max(Some(s + n as i32 * 4));
        }
    }
    if best.is_some() {
        return best;
    }
    // Initials: "vsc" finds Visual Studio Code.
    let initials: Vec<char> = (0..low.len()).filter(|&i| low[i].is_alphanumeric() && start(i)).map(|i| low[i]).collect();
    if n >= 2 && initials.starts_with(q) {
        return Some(500 + n as i32 * 4);
    }
    // Letters in order, starting at a word, without big holes.
    if n < 3 {
        return None;
    }
    (0..low.len())
        .filter(|&i| low[i] == q[0] && start(i))
        .filter_map(|s| {
            let (mut at, mut gaps) = (s, 0i32);
            for &c in &q[1..] {
                let next = low[at + 1..].iter().position(|&x| x == c)?;
                gaps += next as i32;
                at += next + 1;
            }
            (gaps <= n as i32).then_some(200 - gaps * 15)
        })
        .max()
}

/// Score a file or folder hit with exact-stem boost and mild recency weighting.
pub fn score_file(query: &str, name: &str, is_folder: bool, modified: Option<i64>, now: i64) -> Option<i32> {
    let stem = if is_folder { name } else { name.rsplit_once('.').filter(|(s, _)| !s.is_empty()).map_or(name, |(s, _)| s) };
    let mut best = score(query, name).into_iter().chain(score(query, stem)).max()?;
    let q_norm: String = query.split_whitespace().map(|w| w.chars().map(fold).collect::<String>()).collect::<Vec<_>>().join(" ");
    let stem_norm: String = stem.chars().map(fold).collect();
    if !q_norm.is_empty() && stem_norm == q_norm {
        best += 120;
    }
    if let Some(m) = modified.filter(|&m| m > 0 && now >= m) {
        let age_days = (now - m) / 86_400;
        if age_days <= 7 {
            best += 40;
        } else if age_days <= 30 {
            best += 20;
        }
    }
    if is_folder {
        best += 5;
    }
    // Keep file scores competitive with apps when the filename is an exact match, without beating exact apps.
    Some((best / 2).max(50))
}

/// `yt lofi` and friends. Returns the label and the address.
pub fn shortcut(query: &str) -> Option<(&'static str, String)> {
    let (key, rest) = query.trim().split_once(' ')?;
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    let (name, base) = match key.to_lowercase().as_str() {
        "yt" => ("YouTube", "https://www.youtube.com/results?search_query="),
        "gh" => ("GitHub", "https://github.com/search?q="),
        "wiki" | "w" => ("Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
        "maps" => ("Google Maps", "https://www.google.com/maps/search/"),
        "so" => ("Stack Overflow", "https://stackoverflow.com/search?q="),
        "crates" => ("crates.io", "https://crates.io/search?q="),
        _ => return None,
    };
    Some((name, format!("{base}{}", encode(rest))))
}

pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Expand Windows `%VAR%` prefixes and detect direct filesystem paths (`C:\...`, `\\server\...`).
pub fn expand_env_path(q: &str) -> Option<String> {
    let q = q.trim().trim_matches('"');
    if q.is_empty() {
        return None;
    }
    let bytes = q.as_bytes();
    let is_drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/');
    if is_drive || q.starts_with(r"\\") {
        return Some(q.replace('/', "\\"));
    }
    if let Some(rest) = q.strip_prefix('%') {
        let end = rest.find('%')?;
        let var = &rest[..end];
        let tail = &rest[end + 1..];
        let allowed = ["USERPROFILE", "LOCALAPPDATA", "APPDATA", "TEMP", "TMP", "WINDIR", "SYSTEMROOT", "PROGRAMFILES", "PROGRAMFILES(X86)", "PROGRAMDATA"];
        if allowed.iter().any(|v| v.eq_ignore_ascii_case(var)) {
            if let Ok(val) = std::env::var(var) {
                return Some(format!("{val}{tail}").replace('/', "\\"));
            }
        }
    }
    None
}

/// Whether `q` is a Windows Settings / shell / Defender URI.
pub fn is_windows_uri(q: &str) -> bool {
    let q = q.trim();
    if q.contains(char::is_whitespace) {
        return false;
    }
    let low = q.to_ascii_lowercase();
    low == "windowsdefender:" || ["ms-settings:", "shell:", "windowsdefender:"].iter().any(|p| low.starts_with(p) && low.len() > p.len())
}

/// `example.com/x` typed into search is an address, `file.txt` is not.
pub fn as_url(q: &str) -> Option<String> {
    let q = q.trim();
    if q.contains(char::is_whitespace) {
        return None;
    }
    if ["https://", "http://"].iter().any(|s| q.get(..s.len()).is_some_and(|b| b.eq_ignore_ascii_case(s))) {
        return (q.len() > 10).then(|| q.to_string());
    }
    let host = q.split(['/', '?', '#']).next()?;
    let (host, port) = host.split_once(':').unwrap_or((host, "443"));
    let tld = host.rsplit('.').next()?.to_ascii_lowercase();
    let known = ["com", "org", "net", "io", "dev", "vn", "pl", "eu", "de", "uk", "app", "ai", "gg", "tv", "me", "co", "gov", "edu", "xyz", "rs"];
    (host.contains('.') && !host.starts_with('.') && !host.contains('@') && port.parse::<u16>().is_ok() && known.contains(&tld.as_str())).then(|| format!("https://{q}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn best<'a>(q: &str, names: &[&'a str]) -> Option<&'a str> {
        names.iter().filter_map(|n| score(q, n).map(|s| (s, *n))).max_by_key(|x| x.0).map(|x| x.1)
    }
    #[test]
    fn ranks() {
        let apps = ["Visual Studio Code", "Discord", "Disk Cleanup", "Microsoft Edge", "Settings", "Cài đặt", "Paint 3D", "Notepad++", "Steam"];
        assert_eq!(best("disc", &apps), Some("Discord"));
        assert_eq!(best("vsc", &apps), Some("Visual Studio Code"));
        assert_eq!(best("code", &apps), Some("Visual Studio Code"));
        assert_eq!(best("cai dat", &apps), Some("Cài đặt"));
        assert_eq!(best("edge mic", &apps), Some("Microsoft Edge"));
        assert_eq!(best("dscrd", &apps), Some("Discord"));
        assert_eq!(best("qqq", &apps), None);
        assert_eq!(best("", &apps), None);
        assert!(score("steam", "Steam") > score("steam", "Steam Support Center"));
    }
    #[test]
    fn accents_need_not_be_typed() {
        for (typed, name) in
            [("priklad", "Příklad"), ("tazky", "Ťažký"), ("dabel", "Ďábel"), ("lubica", "Ľubica"), ("erzsebet furdo", "Erzsébet Fürdő"), ("stiri tari", "Știri Țări"), ("dorde", "Đorđe")]
        {
            assert!(score(typed, name).is_some(), "{typed}");
            assert_eq!(score(typed, name), score(name, name), "{typed}");
        }
    }
    #[test]
    fn files_score_exact_stem_and_recency() {
        let now = 1_767_000_000;
        let exact = score_file("report", "report.docx", false, Some(now - 3600), now).unwrap();
        let longer = score_file("report", "report_2025_final_draft.docx", false, Some(now - 3600), now).unwrap();
        let old = score_file("report", "report.docx", false, Some(now - 90 * 86_400), now).unwrap();
        assert!(exact > longer);
        assert!(exact > old);
        assert!(score_file("bao cao", "Báo cáo quý 4.xlsx", false, Some(now), now).is_some());
        assert_eq!(SearchTab::All.step(1), SearchTab::Settings);
        assert_eq!(SearchTab::All.step(-1), SearchTab::Web);
        assert_eq!(SearchTab::Web.step(1), SearchTab::All);
    }

    #[test]
    fn env_paths_and_windows_uris() {
        assert!(is_windows_uri("ms-settings:display"));
        assert!(is_windows_uri("shell:startup"));
        assert!(is_windows_uri("windowsdefender:"));
        assert!(!is_windows_uri("ms-settings:"));
        assert!(!is_windows_uri("ms-settings: bad"));
        assert_eq!(expand_env_path(r"C:\Windows\System32").as_deref(), Some(r"C:\Windows\System32"));
        assert_eq!(expand_env_path(r"\\server\share").as_deref(), Some(r"\\server\share"));
        assert!(expand_env_path("notepad.exe").is_none());
        if let Ok(val) = std::env::var("WINDIR") {
            assert_eq!(expand_env_path(r"%WINDIR%\System32"), Some(format!(r"{val}\System32")));
        }
    }

    #[test]
    fn urls_and_shortcuts() {
        assert_eq!(as_url("github.com/x").as_deref(), Some("https://github.com/x"));
        assert_eq!(as_url("notes.txt"), None);
        assert_eq!(as_url("hello world.com"), None);
        for q in ["GITHUB.COM", "example.com:8443/x", "example.com?q=a.b", "example.com#top"] {
            assert_eq!(as_url(q), Some(format!("https://{q}")));
        }
        assert_eq!(as_url("HTTPS://Example.com").as_deref(), Some("HTTPS://Example.com"));
        for q in ["ola@example.com", "example.com:x", "example.com:", "example.com:99999", "notes.txt?a.com", ".com:80", "https://"] {
            assert_eq!(as_url(q), None, "{q}");
        }
        assert_eq!(shortcut("yt lo fi").unwrap().1, "https://www.youtube.com/results?search_query=lo%20fi");
        assert_eq!(encode("tiếng"), "ti%E1%BA%BFng");
    }
}
