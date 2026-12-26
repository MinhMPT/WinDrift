//! Pure-Rust Windows Jump List reader for `.customDestinations-ms` and
//! `.automaticDestinations-ms` (OLE CFBF) files. No extra crate dependencies.
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub target: String,
    pub args: String,
    pub is_task: bool,
}

const LNK_SIG: [u8; 20] = [0x4C, 0x00, 0x00, 0x00, 0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46];
const CFBF_SIG: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const PKEY_FMTID_TITLE: [u8; 16] = [0xE0, 0x85, 0x9F, 0xF2, 0xF9, 0x4F, 0x68, 0x10, 0xAB, 0x91, 0x08, 0x00, 0x2B, 0x27, 0xB3, 0xD9];
const ENDOFCHAIN: u32 = 0xFFFF_FFFE;
const FREESECT: u32 = 0xFFFF_FFFF;

/// Microsoft's reflected CRC-64 used to name Jump List files from an AppUserModelID.
pub fn crc64_appid(s: &str) -> u64 {
    const POLY: u64 = 0x92C6_4265_D321_39A4;
    let mut crc = u64::MAX;
    for u in s.to_uppercase().encode_utf16() {
        for b in u.to_le_bytes() {
            crc ^= b as u64;
            for _ in 0..8 {
                if crc & 1 != 0 {
                    crc = (crc >> 1) ^ POLY;
                } else {
                    crc >>= 1;
                }
            }
        }
    }
    crc
}

/// Candidate Jump List CRC-64 hashes for an app given its AUMID/id and executable path.
pub fn candidate_hashes(id: &str, target: &str) -> Vec<u64> {
    let mut names: Vec<String> = vec![];
    if !id.is_empty() && !id.contains(":\\") {
        names.push(id.to_string());
    }
    let exe_l = target.to_lowercase();
    let stem = exe_l.rsplit(['\\', '/']).next().unwrap_or(&exe_l);
    match stem {
        "chrome.exe" => names.extend(["Chrome".into(), "Google.Chrome".into()]),
        "msedge.exe" => names.push("MSEdge".into()),
        "explorer.exe" => names.push("Microsoft.Windows.Explorer".into()),
        "code.exe" => names.push("Microsoft.VisualStudioCode".into()),
        "firefox.exe" => names.push("308046B0AF4A39CB".into()),
        "windowsterminal.exe" | "wt.exe" => names.push("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".into()),
        _ => {}
    }
    if !target.is_empty() {
        names.push(target.to_string());
        if let Some(norm) = normalize_known_folder(target) {
            names.push(norm);
        }
    }
    let mut out = vec![];
    let mut seen = HashSet::new();
    for n in names {
        let h = crc64_appid(&n);
        if seen.insert(h) {
            out.push(h);
        }
    }
    out
}

fn normalize_known_folder(path: &str) -> Option<String> {
    let l = path.to_lowercase();
    let prefixes = [
        (r"c:\program files (x86)", "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}"),
        (r"c:\program files", "{6D809377-6AF0-444B-8957-A3773F02200E}"),
        (r"c:\windows\system32", "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}"),
        (r"c:\windows", "{F38BF404-1D43-42F2-9305-67DE0B28FC23}"),
    ];
    for (p, guid) in prefixes {
        if let Some(rest) = l.strip_prefix(p) {
            if rest.is_empty() || rest.starts_with('\\') {
                return Some(format!("{guid}{}", &path[p.len()..]));
            }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let ll = local.to_lowercase();
        if l.starts_with(&ll) {
            return Some(format!("{{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}}{}", &path[local.len()..]));
        }
    }
    None
}

fn read_u16(b: &[u8], off: usize) -> Option<u16> {
    b.get(off..off + 2).map(|x| u16::from_le_bytes([x[0], x[1]]))
}
fn read_u32(b: &[u8], off: usize) -> Option<u32> {
    b.get(off..off + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
}
fn read_u64(b: &[u8], off: usize) -> Option<u64> {
    b.get(off..off + 8).map(|x| u64::from_le_bytes(x.try_into().unwrap()))
}
fn cstr_ansi(b: &[u8], off: usize) -> String {
    let Some(slice) = b.get(off..) else { return String::new() };
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).into_owned()
}
fn cstr_utf16(b: &[u8], off: usize) -> String {
    let Some(slice) = b.get(off..) else { return String::new() };
    let units: Vec<u16> = slice.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&u| u != 0).collect();
    String::from_utf16_lossy(&units)
}

/// Resolve Windows indirect resource strings like `@C:\path\app.exe,-123` using LoadLibraryExW + LoadStringW.
fn resolve_indirect(s: &str) -> String {
    let s = s.trim();
    let Some(rest) = s.strip_prefix('@') else { return s.to_string() };
    let Some((mod_path, id_part)) = rest.rsplit_once(',') else { return s.to_string() };
    let id_str = id_part.split(';').next().unwrap_or(id_part).trim();
    let Ok(raw_id) = id_str.parse::<i32>() else { return s.to_string() };
    let res_id = raw_id.unsigned_abs();
    let expanded = expand_env(mod_path.trim());
    unsafe {
        use windows::core::HSTRING;
        use windows::Win32::Foundation::FreeLibrary;
        use windows::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_AS_DATAFILE};
        use windows::Win32::UI::WindowsAndMessaging::LoadStringW;
        let Ok(hmod) = LoadLibraryExW(&HSTRING::from(expanded), None, LOAD_LIBRARY_AS_DATAFILE) else {
            return s.to_string();
        };
        let mut buf = [0u16; 256];
        let n = LoadStringW(Some(hmod.into()), res_id, windows::core::PWSTR(buf.as_mut_ptr()), buf.len() as i32);
        let _ = FreeLibrary(hmod);
        if n > 0 {
            String::from_utf16_lossy(&buf[..n as usize]).trim().to_string()
        } else {
            s.to_string()
        }
    }
}

fn expand_env(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        if let Some(j) = after.find('%') {
            let var = &after[..j];
            if let Ok(val) = std::env::var(var) {
                out.push_str(&val);
            } else {
                out.push('%');
                out.push_str(var);
                out.push('%');
            }
            rest = &after[j + 1..];
        } else {
            out.push_str(&rest[i..]);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

/// Extract `(title, target, args)` from a ShellLink (`.lnk`) byte slice.
pub fn parse_lnk(data: &[u8]) -> Option<(String, String, String)> {
    if data.len() < 76 || data[..20] != LNK_SIG {
        return None;
    }
    let flags = read_u32(data, 20)?;
    let mut off = 76usize;
    if flags & 0x01 != 0 {
        let sz = read_u16(data, off)? as usize;
        off = off.checked_add(2 + sz)?;
    }
    let mut target = String::new();
    if flags & 0x02 != 0 {
        let info_sz = read_u32(data, off)? as usize;
        let hdr_sz = read_u32(data, off + 4).unwrap_or(0) as usize;
        if let Some(info) = data.get(off..off + info_sz) {
            let li_flags = read_u32(info, 8).unwrap_or(0);
            if li_flags & 0x01 != 0 {
                if hdr_sz >= 0x24 {
                    let ub = read_u32(info, 28).unwrap_or(0) as usize;
                    let us = read_u32(info, 32).unwrap_or(0) as usize;
                    let base = if ub > 0 { cstr_utf16(info, ub) } else { String::new() };
                    let suf = if us > 0 { cstr_utf16(info, us) } else { String::new() };
                    target = base + &suf;
                }
                if target.is_empty() {
                    let lb = read_u32(info, 16).unwrap_or(0) as usize;
                    let ls = read_u32(info, 24).unwrap_or(0) as usize;
                    let base = if lb > 0 { cstr_ansi(info, lb) } else { String::new() };
                    let suf = if ls > 0 { cstr_ansi(info, ls) } else { String::new() };
                    target = base + &suf;
                }
            }
        }
        off = off.checked_add(info_sz)?;
    }
    let is_uni = flags & 0x80 != 0;
    let mut name = String::new();
    let mut args = String::new();
    let mut icon = String::new();
    for (bit, kind) in [(0x04u32, 0), (0x08, 1), (0x10, 2), (0x20, 3), (0x40, 4)] {
        if flags & bit != 0 {
            let len = read_u16(data, off)? as usize;
            off += 2;
            let byte_len = len * if is_uni { 2 } else { 1 };
            let raw = data.get(off..off + byte_len)?;
            let s = if is_uni {
                let u: Vec<u16> = raw.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
                String::from_utf16_lossy(&u)
            } else {
                String::from_utf8_lossy(raw).into_owned()
            };
            match kind {
                0 => name = s,
                3 => args = s,
                4 => icon = s,
                _ => {}
            }
            off += byte_len;
        }
    }
    let mut prop_title = String::new();
    while off + 4 <= data.len() {
        let bsz = read_u32(data, off).unwrap_or(0) as usize;
        if bsz < 8 || off + bsz > data.len() {
            break;
        }
        let sig = read_u32(data, off + 4).unwrap_or(0);
        let blk = &data[off..off + bsz];
        if sig == 0xA000_0001 && target.is_empty() && blk.len() >= 788 {
            let u = cstr_utf16(blk, 268);
            let raw = if u.is_empty() { cstr_ansi(blk, 8) } else { u };
            target = expand_env(&raw);
        } else if sig == 0xA000_0009 && prop_title.is_empty() {
            if let Some(t) = parse_property_store_title(&blk[8..]) {
                prop_title = t;
            }
        }
        off += bsz;
    }
    if target.is_empty() && !icon.is_empty() {
        target = expand_env(&icon);
    }
    let raw_title = if !prop_title.is_empty() {
        prop_title
    } else if !name.is_empty() {
        name
    } else if !target.is_empty() {
        target.rsplit(['\\', '/']).next().unwrap_or(&target).to_string()
    } else {
        return None;
    };
    let title = resolve_indirect(&raw_title);
    if title.is_empty() || title.starts_with('@') || target.is_empty() {
        return None;
    }
    Some((title, target, args))
}

fn parse_property_store_title(mut b: &[u8]) -> Option<String> {
    while b.len() >= 24 {
        let store_sz = read_u32(b, 0)? as usize;
        if store_sz < 24 || store_sz > b.len() {
            break;
        }
        let store = &b[..store_sz];
        // Serialized Property Storage signature: "1SPS" (0x53505331)
        if read_u32(store, 4) == Some(0x5350_5331) && store.get(8..24) == Some(&PKEY_FMTID_TITLE[..]) {
            let mut p = 24usize;
            while p + 9 <= store.len() {
                let vsz = read_u32(store, p).unwrap_or(0) as usize;
                if vsz < 9 || p + vsz > store.len() {
                    break;
                }
                let pid = read_u32(store, p + 4).unwrap_or(0);
                // PKEY_Title = PID 2, VT_LPWSTR = 0x001F
                if pid == 2 && read_u16(store, p + 9) == Some(0x001F) && p + 17 <= store.len() {
                    let chars = read_u32(store, p + 13).unwrap_or(0) as usize;
                    let start = p + 17;
                    let max_b = chars.saturating_mul(2).min(store.len().saturating_sub(start));
                    let s = cstr_utf16(&store[start..start + max_b], 0);
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
                p += vsz;
            }
        }
        b = &b[store_sz..];
    }
    None
}

/// Parse a `.customDestinations-ms` file into `(recent, tasks)`.
pub fn parse_custom(data: &[u8]) -> (Vec<Entry>, Vec<Entry>) {
    let mut recent = vec![];
    let mut tasks = vec![];
    if data.len() < 16 {
        return (recent, tasks);
    }
    let mut pos = 0usize;
    let mut current_is_task = false;
    while let Some(rel) = data[pos..].windows(LNK_SIG.len()).position(|w| w == LNK_SIG) {
        let off = pos + rel;
        // Detect a category header immediately before this `.lnk`:
        // either `[type: 0|2, count: 1..=50]` or real Windows `[0, type: 0|2, count]`.
        if off >= 8 {
            let prev = read_u32(data, off - 4).unwrap_or(u32::MAX);
            let prev2 = read_u32(data, off - 8).unwrap_or(u32::MAX);
            if (1..=50).contains(&prev) && matches!(prev2, 0 | 2) {
                current_is_task = prev2 == 2;
            }
        }
        if let Some((title, target, args)) = parse_lnk(&data[off..]) {
            let e = Entry { title, target, args, is_task: current_is_task };
            if current_is_task {
                tasks.push(e);
            } else {
                recent.push(e);
            }
        }
        pos = off + LNK_SIG.len();
    }
    (recent, tasks)
}

/// Minimal OLE CFBF parser for `.automaticDestinations-ms` files.
pub fn parse_automatic(data: &[u8]) -> Vec<Entry> {
    if data.len() < 512 || data[..8] != CFBF_SIG {
        return vec![];
    }
    let sec_shift = read_u16(data, 30).unwrap_or(9) as u32;
    let sec_sz = 1usize << sec_shift.clamp(9, 12);
    let mini_shift = read_u16(data, 32).unwrap_or(6) as u32;
    let mini_sz = 1usize << mini_shift.clamp(3, 9);
    let num_fat = read_u32(data, 44).unwrap_or(0) as usize;
    let dir_start = read_u32(data, 48).unwrap_or(ENDOFCHAIN);
    let mini_cutoff = read_u32(data, 56).unwrap_or(4096) as usize;
    let mini_fat_start = read_u32(data, 60).unwrap_or(ENDOFCHAIN);
    let num_mini_fat = read_u32(data, 64).unwrap_or(0) as usize;

    let sector = |s: u32| -> Option<&[u8]> {
        let start = (s as usize + 1).checked_mul(sec_sz)?;
        data.get(start..start.checked_add(sec_sz)?)
    };
    let mut fat = Vec::with_capacity(num_fat * (sec_sz / 4));
    for i in 0..num_fat.min(109) {
        let Some(fs) = read_u32(data, 76 + i * 4).filter(|&s| s != FREESECT) else { break };
        if let Some(bytes) = sector(fs) {
            for c in bytes.as_chunks::<4>().0 {
                fat.push(u32::from_le_bytes(*c));
            }
        }
    }
    let read_chain = |start: u32, max_bytes: usize| -> Vec<u8> {
        let mut out = Vec::new();
        let mut cur = start;
        let mut guard = 0usize;
        while cur != ENDOFCHAIN && cur != FREESECT && out.len() < max_bytes && guard < 4096 {
            let Some(bytes) = sector(cur) else { break };
            out.extend_from_slice(bytes);
            cur = fat.get(cur as usize).copied().unwrap_or(ENDOFCHAIN);
            guard += 1;
        }
        out
    };

    let dir_bytes = read_chain(dir_start, 256 * 1024);
    let mut streams: Vec<(String, u32, usize)> = vec![];
    let mut root_mini_start = ENDOFCHAIN;
    let mut root_mini_size = 0usize;
    for entry in dir_bytes.as_chunks::<128>().0 {
        let kind = entry[66];
        let name_len = read_u16(entry, 64).unwrap_or(0) as usize;
        let name = if name_len >= 2 { cstr_utf16(&entry[..name_len.min(64)], 0) } else { String::new() };
        let start = read_u32(entry, 116).unwrap_or(ENDOFCHAIN);
        let size = read_u64(entry, 120).unwrap_or(0) as usize;
        if kind == 5 {
            root_mini_start = start;
            root_mini_size = size;
        } else if kind == 2 && !name.is_empty() && size > 0 {
            streams.push((name, start, size));
        }
    }
    let mini_stream = if root_mini_start != ENDOFCHAIN { read_chain(root_mini_start, root_mini_size.min(4 * 1024 * 1024)) } else { vec![] };
    let mini_fat_bytes = if mini_fat_start != ENDOFCHAIN && num_mini_fat > 0 { read_chain(mini_fat_start, num_mini_fat * sec_sz) } else { vec![] };
    let mini_fat: Vec<u32> = mini_fat_bytes.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();

    let read_stream = |start: u32, size: usize| -> Vec<u8> {
        if size < mini_cutoff && !mini_stream.is_empty() && !mini_fat.is_empty() {
            let mut out = Vec::with_capacity(size);
            let mut cur = start;
            let mut guard = 0usize;
            while cur != ENDOFCHAIN && cur != FREESECT && out.len() < size && guard < 4096 {
                let off = cur as usize * mini_sz;
                let Some(bytes) = mini_stream.get(off..off + mini_sz) else { break };
                out.extend_from_slice(bytes);
                cur = mini_fat.get(cur as usize).copied().unwrap_or(ENDOFCHAIN);
                guard += 1;
            }
            out.truncate(size);
            out
        } else {
            let mut out = read_chain(start, size);
            out.truncate(size);
            out
        }
    };

    let mut out = vec![];
    for (name, start, size) in streams {
        if name.eq_ignore_ascii_case("DestList") || !(76..=512 * 1024).contains(&size) {
            continue;
        }
        let bytes = read_stream(start, size);
        if let Some((title, target, args)) = parse_lnk(&bytes) {
            out.push(Entry { title, target, args, is_task: false });
        }
    }
    out
}

/// Load Jump List entries for an app: up to `max_recent` recent/pinned items plus `max_tasks` tasks.
pub fn for_app(id: &str, target: &str, max_recent: usize, max_tasks: usize) -> Vec<Entry> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return vec![] };
    let base = PathBuf::from(appdata).join(r"Microsoft\Windows\Recent");
    for_app_in(&base, id, target, max_recent, max_tasks)
}

fn for_app_in(base: &Path, id: &str, target: &str, max_recent: usize, max_tasks: usize) -> Vec<Entry> {
    let mut recent = vec![];
    let mut tasks = vec![];
    let mut seen = HashSet::new();
    let mut push_unique = |dst: &mut Vec<Entry>, e: Entry, limit: usize| {
        if dst.len() >= limit {
            return;
        }
        let key = (e.title.to_lowercase(), e.target.to_lowercase(), e.args.to_lowercase());
        if seen.insert(key) {
            dst.push(e);
        }
    };
    for h in candidate_hashes(id, target) {
        let hex = format!("{h:016x}");
        let custom = base.join("CustomDestinations").join(format!("{hex}.customDestinations-ms"));
        if let Ok(bytes) = std::fs::read(&custom) {
            let (r, t) = parse_custom(&bytes);
            for e in r {
                push_unique(&mut recent, e, max_recent);
            }
            for e in t {
                push_unique(&mut tasks, e, max_tasks);
            }
        }
        let auto = base.join("AutomaticDestinations").join(format!("{hex}.automaticDestinations-ms"));
        if let Ok(bytes) = std::fs::read(&auto) {
            for e in parse_automatic(&bytes) {
                push_unique(&mut recent, e, max_recent);
            }
        }
        if recent.len() >= max_recent && tasks.len() >= max_tasks {
            break;
        }
    }
    recent.extend(tasks);
    recent
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_lnk(title: &str, target: &str, args: &str) -> Vec<u8> {
        let mut b = vec![0u8; 76];
        b[..20].copy_from_slice(&LNK_SIG);
        // Flags: HasName | HasArguments | IsUnicode
        let flags: u32 = 0x04 | 0x20 | 0x80;
        b[20..24].copy_from_slice(&flags.to_le_bytes());
        let push_str = |buf: &mut Vec<u8>, s: &str| {
            let u: Vec<u16> = s.encode_utf16().collect();
            buf.extend_from_slice(&(u.len() as u16).to_le_bytes());
            for ch in u {
                buf.extend_from_slice(&ch.to_le_bytes());
            }
        };
        push_str(&mut b, title);
        push_str(&mut b, args);
        // EnvVarDataBlock (0xA0000001) carrying target path
        let mut env_blk = vec![0u8; 788];
        env_blk[0..4].copy_from_slice(&788u32.to_le_bytes());
        env_blk[4..8].copy_from_slice(&0xA000_0001u32.to_le_bytes());
        for (i, ch) in target.encode_utf16().enumerate() {
            env_blk[268 + i * 2..270 + i * 2].copy_from_slice(&ch.to_le_bytes());
        }
        b.extend_from_slice(&env_blk);
        b.extend_from_slice(&0u32.to_le_bytes());
        b
    }

    #[test]
    fn crc64_matches_known_windows_app_ids() {
        assert_eq!(format!("{:016x}", crc64_appid("Chrome")), "5d696d521de238c3");
        assert_eq!(format!("{:016x}", crc64_appid("MSEdge")), "ccba5a5986c77e43");
        assert_eq!(format!("{:016x}", crc64_appid("Microsoft.Windows.Explorer")), "f01b4d95cf55d32a");
    }

    #[test]
    fn parses_synthetic_lnk_and_custom_destinations_with_limits() {
        let lnk1 = synthetic_lnk("New window", r"C:\Apps\chrome.exe", "");
        let (title, target, args) = parse_lnk(&lnk1).unwrap();
        assert_eq!((title.as_str(), target.as_str(), args.as_str()), ("New window", r"C:\Apps\chrome.exe", ""));

        let mut custom = vec![];
        custom.extend_from_slice(&2u32.to_le_bytes()); // category type 2 = Tasks
        custom.extend_from_slice(&2u32.to_le_bytes()); // 2 items
        custom.extend_from_slice(&lnk1);
        custom.extend_from_slice(&synthetic_lnk("New Incognito window", r"C:\Apps\chrome.exe", "--incognito"));
        let (recent, tasks) = parse_custom(&custom);
        assert!(recent.is_empty());
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[1].args, "--incognito");
        assert!(tasks[1].is_task);

        let dir = std::env::temp_dir().join(format!("windrift-jl-{}", std::process::id()));
        let cd = dir.join("CustomDestinations");
        std::fs::create_dir_all(&cd).unwrap();
        let hex = format!("{:016x}", crc64_appid("Chrome"));
        let mut many = vec![];
        many.extend_from_slice(&0u32.to_le_bytes()); // type 0 = Recent
        many.extend_from_slice(&8u32.to_le_bytes()); // 8 items
        for i in 0..8 {
            many.extend_from_slice(&synthetic_lnk(&format!("Site {i}"), r"C:\Apps\chrome.exe", ""));
        }
        many.extend_from_slice(&custom);
        std::fs::write(cd.join(format!("{hex}.customDestinations-ms")), many).unwrap();
        let got = for_app_in(&dir, "Chrome", r"C:\Apps\chrome.exe", 6, 4);
        assert!(got.iter().filter(|e| !e.is_task).count() <= 6);
        assert!(got.iter().filter(|e| e.is_task).count() <= 4);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rejects_non_cfbf_automatic_destinations() {
        assert!(parse_automatic(b"not an ole file").is_empty());
    }
}
