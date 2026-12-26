//! Grouping and categorization rules matching Windows 11 25H2's unified Start menu.
use crate::search::fold;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    UtilitiesAndTools,
    Productivity,
    DeveloperTools,
    Games,
    Entertainment,
    Creativity,
    Accessibility,
    Other,
}

impl Category {
    pub const ALL: &'static [Category] =
        &[Category::UtilitiesAndTools, Category::Productivity, Category::DeveloperTools, Category::Games, Category::Entertainment, Category::Creativity, Category::Accessibility, Category::Other];

    pub fn name(self) -> &'static str {
        match self {
            Category::UtilitiesAndTools => "Utilities & Tools",
            Category::Productivity => "Productivity",
            Category::DeveloperTools => "Developer Tools",
            Category::Games => "Games",
            Category::Entertainment => "Entertainment",
            Category::Creativity => "Creativity",
            Category::Accessibility => "Accessibility",
            Category::Other => "Other",
        }
    }
}

/// Minimum apps required before Windows 11 promotes a named category card instead of folding into Other.
pub const MIN_CATEGORY_APPS: usize = 3;

/// Either a standalone app or a collapsed Start Menu subfolder (e.g. WinRAR, Node.js).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartEntry {
    App(usize),
    Folder { name: String, items: Vec<usize> },
}

fn has_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

/// Classify an installed app into one of the 8 Windows 11 25H2 Start menu categories.
pub fn classify(id: &str, name: &str, target: &str) -> Category {
    classify_with_folder(id, name, target, "")
}

/// Classify an app using its Start Menu subfolder name when present so every shortcut inside
/// a folder (e.g. WinRAR or Node.js) stays together in the same category.
pub fn classify_with_folder(id: &str, name: &str, target: &str, folder: &str) -> Category {
    let id_l = id.to_lowercase();
    if id_l.starts_with("steam:") {
        return Category::Games;
    }
    let hay = if folder.is_empty() { format!("{id_l} {} {}", name.to_lowercase(), target.to_lowercase()) } else { folder.to_lowercase() };
    let cat = classify_text(&hay);
    if cat == Category::Other && !folder.is_empty() {
        classify_text(&format!("{id_l} {} {}", name.to_lowercase(), target.to_lowercase()))
    } else {
        cat
    }
}

fn classify_text(hay: &str) -> Category {
    if has_any(hay, &["magnifier", "narrator", "on-screen keyboard", "osk", "live captions", "voice access", "accessibility", "high contrast", "ease of access"]) {
        return Category::Accessibility;
    }
    if has_any(
        hay,
        &[
            "xbox",
            "roblox",
            "epic games",
            "riot",
            "battle.net",
            "ubisoft",
            "minecraft",
            "solitaire",
            "casual games",
            "playnite",
            "gog galaxy",
            "steam",
            "valorant",
            "league of legends",
            "genshin",
            "game",
            "delta force",
            "tlauncher",
        ],
    ) {
        return Category::Games;
    }
    if has_any(
        hay,
        &[
            "visual studio",
            "vscode",
            "vs code",
            "windows terminal",
            "terminal",
            "powershell",
            "git",
            "github",
            "docker",
            "antigravity",
            "cursor",
            "jetbrains",
            "pycharm",
            "intellij",
            "webstorm",
            "rider",
            "clion",
            "goland",
            "rustrover",
            "wsl",
            "postman",
            "sublime",
            "notepad++",
            "claude",
            "codex",
            "python",
            "node.js",
            "nodejs",
            "android studio",
            "neovim",
            "mysql",
            "dbeaver",
            "cmake",
            "msys2",
            "anaconda",
            "windows kits",
            "java",
        ],
    ) {
        return Category::DeveloperTools;
    }
    if has_any(
        hay,
        &[
            "paint",
            "photoshop",
            "illustrator",
            "figma",
            "blender",
            "clipchamp",
            "camera",
            "photos",
            "obs",
            "gimp",
            "inkscape",
            "premiere",
            "after effects",
            "davinci",
            "canva",
            "lightroom",
            "audacity",
            "sound recorder",
            "krita",
        ],
    ) {
        return Category::Creativity;
    }
    if has_any(hay, &["media player", "spotify", "vlc", "netflix", "disney", "prime video", "movies", "groove", "music", "apple tv", "itunes", "youtube", "twitch", "kodi", "foobar2000"]) {
        return Category::Entertainment;
    }
    if has_any(
        hay,
        &[
            "edge",
            "chrome",
            "firefox",
            "brave",
            "opera",
            "vivaldi",
            "arc",
            "discord",
            "slack",
            "teams",
            "telegram",
            "zalo",
            "whatsapp",
            "zoom",
            "skype",
            "messenger",
            "outlook",
            "mail",
            "word",
            "excel",
            "powerpoint",
            "onenote",
            "notion",
            "obsidian",
            "notepad",
            "calendar",
            "clock",
            "to do",
            "sticky notes",
            "office",
            "libreoffice",
            "acrobat",
            "onedrive",
            "journal",
            "copilot",
            "linkedin",
            "thunderbird",
            "phone link",
        ],
    ) {
        return Category::Productivity;
    }
    if has_any(
        hay,
        &[
            "snipping tool",
            "settings",
            "calculator",
            "file explorer",
            "explorer.exe",
            "control panel",
            "task manager",
            "registry editor",
            "regedit",
            "device manager",
            "event viewer",
            "disk cleanup",
            "disk management",
            "defrag",
            "defender",
            "windows security",
            "command prompt",
            "cmd.exe",
            "7-zip",
            "winrar",
            "everything",
            "powertoys",
            "smooth",
            "backup",
            "microsoft store",
            "quick assist",
            "remote desktop",
            "system information",
            "resource monitor",
            "character map",
            "services",
            "nvidia",
            "geforce",
            "realtek",
            "scrcpy",
            "autoclicker",
            "macro",
            "cpu-z",
            "hwinfo",
            "vmware",
            "radmin",
            "deskin",
            "bcuninstaller",
        ],
    ) {
        return Category::UtilitiesAndTools;
    }
    Category::Other
}

/// Group items by Windows 11 Start category (without frecency weighting).
pub fn group_by_category<T>(items: &[T], get: impl Fn(&T) -> (&str, &str, &str)) -> Vec<(Category, Vec<usize>)> {
    group_by_category_ranked(
        items,
        |x| {
            let (id, name, target) = get(x);
            (id, name, target, "")
        },
        |_| 0.0,
    )
}

/// Group items by Windows 11 Start category and rank both apps within each category and the
/// categories themselves (including `Other`) by descending frecency score.
pub fn group_by_category_ranked<T>(items: &[T], get: impl Fn(&T) -> (&str, &str, &str, &str), score: impl Fn(&T) -> f64) -> Vec<(Category, Vec<usize>)> {
    let mut buckets: Vec<(Category, Vec<usize>)> = Category::ALL.iter().copied().map(|c| (c, vec![])).collect();
    for (idx, item) in items.iter().enumerate() {
        let (id, name, target, folder) = get(item);
        let cat = classify_with_folder(id, name, target, folder);
        if let Some((_, list)) = buckets.iter_mut().find(|(c, _)| *c == cat) {
            list.push(idx);
        }
    }
    let mut other = vec![];
    let mut out = vec![];
    for (cat, list) in buckets {
        if cat == Category::Other {
            other.extend(list);
        } else if list.len() >= MIN_CATEGORY_APPS {
            out.push((cat, list));
        } else {
            other.extend(list);
        }
    }
    if !other.is_empty() {
        out.push((Category::Other, other));
    }

    let scores: Vec<f64> = items.iter().map(score).collect();
    for (_, list) in &mut out {
        list.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]).then_with(|| a.cmp(&b)));
    }

    let order_of = |cat: Category| Category::ALL.iter().position(|c| *c == cat).unwrap_or(usize::MAX);
    let cat_score = |list: &[usize]| -> f64 {
        let top = list.first().map_or(0.0, |&i| scores[i]);
        let rest: f64 = list.iter().skip(1).map(|&i| scores[i]).sum();
        top + 0.35 * rest
    };
    out.sort_by(|(ca, la), (cb, lb)| cat_score(lb).total_cmp(&cat_score(la)).then_with(|| order_of(*ca).cmp(&order_of(*cb))));
    out
}

/// Collapse items sharing the same non-empty Start Menu subfolder (when >= 2 items share it)
/// into a single `StartEntry::Folder`, preserving first-appearance (frecency) order.
pub fn collapse_folders<T>(idxs: &[usize], apps: &[T], folder_of: impl Fn(&T) -> &str) -> Vec<StartEntry> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut members: HashMap<String, Vec<usize>> = HashMap::new();
    for &idx in idxs {
        let f = folder_of(&apps[idx]).trim();
        if !f.is_empty() {
            let key = f.to_lowercase();
            *counts.entry(key.clone()).or_default() += 1;
            members.entry(key).or_default().push(idx);
        }
    }
    let mut emitted: HashMap<String, bool> = HashMap::new();
    let mut out = Vec::with_capacity(idxs.len());
    for &idx in idxs {
        let f = folder_of(&apps[idx]).trim();
        let key = f.to_lowercase();
        if !f.is_empty() && counts.get(&key).copied().unwrap_or(0) >= 2 {
            if !emitted.contains_key(&key) {
                emitted.insert(key.clone(), true);
                out.push(StartEntry::Folder { name: f.to_string(), items: members.remove(&key).unwrap_or_default() });
            }
        } else {
            out.push(StartEntry::App(idx));
        }
    }
    out
}

/// First heading bucket for an app name in Grid/List views: `'A'..='Z'` or `'#'`.
pub fn letter_of(name: &str) -> char {
    let Some(c) = name.trim().chars().next() else { return '#' };
    let ch = fold(c).to_ascii_uppercase();
    if ch.is_ascii_uppercase() {
        ch
    } else {
        '#'
    }
}

/// Group items by alphabetical heading (`'#'`, `'A'..='Z'`), preserving item order within each bucket.
pub fn group_by_letter<'a, T>(items: &'a [T], name: impl Fn(&'a T) -> &'a str) -> Vec<(char, Vec<usize>)> {
    let mut out: Vec<(char, Vec<usize>)> = vec![];
    for (idx, item) in items.iter().enumerate() {
        let key = letter_of(name(item));
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some((_, list)) => list.push(idx),
            None => out.push((key, vec![idx])),
        }
    }
    out.sort_by_key(|(k, _)| if *k == '#' { (0u8, '#') } else { (1u8, *k) });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_eight_windows_11_categories() {
        assert_eq!(classify("snip", "Snipping Tool", ""), Category::UtilitiesAndTools);
        assert_eq!(classify("calc", "Calculator", ""), Category::UtilitiesAndTools);
        assert_eq!(classify("settings", "Settings", ""), Category::UtilitiesAndTools);
        assert_eq!(classify("rar", "WinRAR", ""), Category::UtilitiesAndTools);
        assert_eq!(classify("edge", "Microsoft Edge", ""), Category::Productivity);
        assert_eq!(classify("discord", "Discord", ""), Category::Productivity);
        assert_eq!(classify("notion", "Notion", ""), Category::Productivity);
        assert_eq!(classify("code", "Visual Studio Code", ""), Category::DeveloperTools);
        assert_eq!(classify("wt", "Terminal", ""), Category::DeveloperTools);
        assert_eq!(classify("steam://rungameid/570", "Dota 2", ""), Category::Games);
        assert_eq!(classify("roblox", "Roblox", ""), Category::Games);
        assert_eq!(classify("spotify", "Spotify", ""), Category::Entertainment);
        assert_eq!(classify("vlc", "VLC Media Player", ""), Category::Entertainment);
        assert_eq!(classify("paint", "Paint", ""), Category::Creativity);
        assert_eq!(classify("ps", "Photoshop", ""), Category::Creativity);
        assert_eq!(classify("osk", "On-Screen Keyboard", ""), Category::Accessibility);
        assert_eq!(classify("mag", "Magnifier", ""), Category::Accessibility);
        assert_eq!(classify("mystery", "FooBarX", ""), Category::Other);
    }

    #[test]
    fn folds_categories_with_fewer_than_three_apps_into_other() {
        let apps = vec![("vscode", "VS Code", ""), ("wt", "Windows Terminal", ""), ("docker", "Docker Desktop", ""), ("spotify", "Spotify", ""), ("vlc", "VLC", "")];
        let groups = group_by_category(&apps, |a| *a);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0], (Category::DeveloperTools, vec![0, 1, 2]));
        assert_eq!(groups[1], (Category::Other, vec![3, 4]));
    }

    #[test]
    fn ranks_categories_including_other_and_apps_by_frecency() {
        let apps = vec![
            ("calc", "Calculator", "", "", 0.0),
            ("settings", "Settings", "", "", 0.0),
            ("snip", "Snipping Tool", "", "", 0.0),
            ("vscode", "VS Code", "", "", 1.0),
            ("wt", "Terminal", "", "", 4.0),
            ("docker", "Docker", "", "", 0.0),
            ("foo", "CustomApp", "", "", 10.0),
        ];
        let groups = group_by_category_ranked(&apps, |a| (a.0, a.1, a.2, a.3), |a| a.4);
        assert_eq!(groups[0].0, Category::Other, "highest frecency pushes Other to top");
        assert_eq!(groups[1].0, Category::DeveloperTools);
        assert_eq!(groups[1].1, vec![4, 3, 5], "highest frecency app leads inside its category");
        assert_eq!(groups[2].0, Category::UtilitiesAndTools);
    }

    #[test]
    fn collapses_winrar_and_nodejs_subfolders_into_folder_entries() {
        let apps = vec![
            ("rar1", "WinRAR", "", "WinRAR"),
            ("rar2", "WinRAR help", "", "WinRAR"),
            ("rar3", "Console RAR manual", "", "WinRAR"),
            ("solo", "Calculator", "", ""),
            ("node1", "Node.js", "", "Node.js"),
            ("node2", "Node.js command prompt", "", "Node.js"),
            ("single_dir", "OneTool", "", "SingleFolder"),
        ];
        let all: Vec<usize> = (0..apps.len()).collect();
        let entries = collapse_folders(&all, &apps, |a| a.3);
        assert_eq!(
            entries,
            vec![StartEntry::Folder { name: "WinRAR".into(), items: vec![0, 1, 2] }, StartEntry::App(3), StartEntry::Folder { name: "Node.js".into(), items: vec![4, 5] }, StartEntry::App(6),]
        );
        // All WinRAR shortcuts stay in UtilitiesAndTools because of folder classification.
        assert_eq!(classify_with_folder("rar2", "WinRAR help", "", "WinRAR"), Category::UtilitiesAndTools);
        assert_eq!(classify_with_folder("rar3", "Console RAR manual", "", "WinRAR"), Category::UtilitiesAndTools);
    }

    #[test]
    fn groups_by_letter_with_hash_first() {
        let apps = ["7-Zip", "Antigravity", "Alpha", "Đồng hồ App", "VS Code"];
        let groups = group_by_letter(&apps, |a| *a);
        assert_eq!(groups, vec![('#', vec![0]), ('A', vec![1, 2]), ('D', vec![3]), ('V', vec![4])]);
    }
}
