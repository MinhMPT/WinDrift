//! Pure-Rust text transforms for Clipboard (`Win+V`).
//! Invalid inputs return localized errors without altering the original text.
use crate::i18n::tr;
use crate::search::fold;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    JsonPretty,
    JsonMinify,
    Base64Encode,
    Base64Decode,
    UrlEncode,
    UrlDecode,
    Trim,
    Upper,
    Lower,
    Title,
    SortLines,
    DedupeLines,
}

impl Transform {
    pub const GROUPS: [&'static [Transform]; 3] = [
        &[Transform::JsonPretty, Transform::JsonMinify],
        &[Transform::Base64Encode, Transform::Base64Decode, Transform::UrlEncode, Transform::UrlDecode],
        &[Transform::Trim, Transform::Upper, Transform::Lower, Transform::Title, Transform::SortLines, Transform::DedupeLines],
    ];

    pub fn label(self) -> &'static str {
        match self {
            Transform::JsonPretty => tr("Format JSON"),
            Transform::JsonMinify => tr("Minify JSON"),
            Transform::Base64Encode => tr("Base64 encode"),
            Transform::Base64Decode => tr("Base64 decode"),
            Transform::UrlEncode => tr("URL encode"),
            Transform::UrlDecode => tr("URL decode"),
            Transform::Trim => tr("Trim whitespace"),
            Transform::Upper => tr("UPPERCASE"),
            Transform::Lower => tr("lowercase"),
            Transform::Title => tr("Title Case"),
            Transform::SortLines => tr("Sort lines"),
            Transform::DedupeLines => tr("Remove duplicate lines"),
        }
    }
}

pub fn apply(t: Transform, input: &str) -> Result<String, String> {
    match t {
        Transform::JsonPretty => format_json(input, true),
        Transform::JsonMinify => format_json(input, false),
        Transform::Base64Encode => Ok(base64_encode(input.as_bytes())),
        Transform::Base64Decode => base64_decode(input),
        Transform::UrlEncode => Ok(url_encode(input)),
        Transform::UrlDecode => url_decode(input),
        Transform::Trim => Ok(trim_whitespace(input)),
        Transform::Upper => Ok(input.to_uppercase()),
        Transform::Lower => Ok(input.to_lowercase()),
        Transform::Title => Ok(title_case(input)),
        Transform::SortLines => Ok(sort_lines(input)),
        Transform::DedupeLines => Ok(dedupe_lines(input)),
    }
}

// --- JSON parser/formatter preserving exact key order and raw number lexemes ---

enum JsonVal<'a> {
    Null,
    Bool(bool),
    Number(&'a str),
    Str(&'a str),
    Array(Vec<JsonVal<'a>>),
    Object(Vec<(&'a str, JsonVal<'a>)>),
}

struct JsonParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: usize,
    col: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, bytes: src.as_bytes(), pos: 0, line: 1, col: 1 }
    }

    fn err(&self) -> String {
        tr("Invalid JSON (line {}, column {})").replacen("{}", &self.line.to_string(), 1).replacen("{}", &self.col.to_string(), 1)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = self.bytes.get(self.pos).copied()?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
            self.col = 1;
        } else if (b & 0xC0) != 0x80 {
            // Advance column once per UTF-8 scalar start byte.
            self.col += 1;
        }
        Some(b)
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.bump();
        }
    }

    fn parse(&mut self) -> Result<JsonVal<'a>, String> {
        self.skip_ws();
        let val = self.parse_value()?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(self.err());
        }
        Ok(val)
    }

    fn parse_value(&mut self) -> Result<JsonVal<'a>, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonVal::Str),
            Some(b't') => {
                self.expect_bytes(b"true")?;
                Ok(JsonVal::Bool(true))
            }
            Some(b'f') => {
                self.expect_bytes(b"false")?;
                Ok(JsonVal::Bool(false))
            }
            Some(b'n') => {
                self.expect_bytes(b"null")?;
                Ok(JsonVal::Null)
            }
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonVal::Number),
            _ => Err(self.err()),
        }
    }

    fn expect_bytes(&mut self, expected: &[u8]) -> Result<(), String> {
        for &e in expected {
            if self.peek() != Some(e) {
                return Err(self.err());
            }
            self.bump();
        }
        Ok(())
    }

    fn parse_object(&mut self) -> Result<JsonVal<'a>, String> {
        self.bump(); // '{'
        self.skip_ws();
        let mut pairs = Vec::new();
        if self.peek() == Some(b'}') {
            self.bump();
            return Ok(JsonVal::Object(pairs));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(self.err());
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(self.err());
            }
            self.bump();
            let val = self.parse_value()?;
            pairs.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b'}') => {
                    self.bump();
                    return Ok(JsonVal::Object(pairs));
                }
                _ => return Err(self.err()),
            }
        }
    }

    fn parse_array(&mut self) -> Result<JsonVal<'a>, String> {
        self.bump(); // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.bump();
            return Ok(JsonVal::Array(items));
        }
        loop {
            let val = self.parse_value()?;
            items.push(val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b']') => {
                    self.bump();
                    return Ok(JsonVal::Array(items));
                }
                _ => return Err(self.err()),
            }
        }
    }

    fn parse_string(&mut self) -> Result<&'a str, String> {
        let start = self.pos;
        self.bump(); // opening '"'
        loop {
            match self.peek() {
                None => return Err(self.err()),
                Some(b'"') => {
                    self.bump();
                    return Ok(&self.src[start..self.pos]);
                }
                Some(b'\\') => {
                    self.bump();
                    match self.peek() {
                        Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => {
                            self.bump();
                        }
                        Some(b'u') => {
                            self.bump();
                            for _ in 0..4 {
                                match self.peek() {
                                    Some(b) if b.is_ascii_hexdigit() => {
                                        self.bump();
                                    }
                                    _ => return Err(self.err()),
                                }
                            }
                        }
                        _ => return Err(self.err()),
                    }
                }
                Some(b) if b < 0x20 => return Err(self.err()),
                Some(_) => {
                    self.bump();
                }
            }
        }
    }

    fn parse_number(&mut self) -> Result<&'a str, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.bump();
        }
        match self.peek() {
            Some(b'0') => {
                self.bump();
            }
            Some(b'1'..=b'9') => {
                self.bump();
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.bump();
                }
            }
            _ => return Err(self.err()),
        }
        if self.peek() == Some(b'.') {
            self.bump();
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err());
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.bump();
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.bump();
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.bump();
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err());
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.bump();
            }
        }
        Ok(&self.src[start..self.pos])
    }
}

fn write_json(val: &JsonVal<'_>, out: &mut String, pretty: bool, depth: usize) {
    match val {
        JsonVal::Null => out.push_str("null"),
        JsonVal::Bool(true) => out.push_str("true"),
        JsonVal::Bool(false) => out.push_str("false"),
        JsonVal::Number(raw) | JsonVal::Str(raw) => out.push_str(raw),
        JsonVal::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if pretty {
                    out.push('\n');
                    push_indent(out, depth + 1);
                }
                write_json(item, out, pretty, depth + 1);
            }
            if pretty {
                out.push('\n');
                push_indent(out, depth);
            }
            out.push(']');
        }
        JsonVal::Object(pairs) => {
            if pairs.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (i, (k, v)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if pretty {
                    out.push('\n');
                    push_indent(out, depth + 1);
                }
                out.push_str(k);
                out.push(':');
                if pretty {
                    out.push(' ');
                }
                write_json(v, out, pretty, depth + 1);
            }
            if pretty {
                out.push('\n');
                push_indent(out, depth);
            }
            out.push('}');
        }
    }
}

fn push_indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn format_json(input: &str, pretty: bool) -> Result<String, String> {
    let mut parser = JsonParser::new(input);
    let val = parser.parse()?;
    let mut out = String::with_capacity(input.len() + input.len() / 4);
    write_json(&val, &mut out, pretty, 0);
    Ok(out)
}

// --- Base64 (RFC 4648 standard + URL-safe decode, optional padding) ---

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 0x3F) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 0x3F) as usize] as char } else { '=' });
    }
    out
}

fn b64_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    }
}

fn base64_decode(input: &str) -> Result<String, String> {
    let bad = || tr("Invalid Base64 data").to_string();
    let clean: Vec<u8> = input.bytes().filter(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n')).collect();
    if clean.is_empty() {
        return Err(bad());
    }
    // Separate optional trailing '=' padding (only allowed at the very end, max 2).
    let mut end = clean.len();
    let mut pad = 0usize;
    while end > 0 && clean[end - 1] == b'=' {
        end -= 1;
        pad += 1;
    }
    if pad > 2 {
        return Err(bad());
    }
    let body = &clean[..end];
    if body.contains(&b'=') || (pad > 0 && clean.len() % 4 != 0) || body.len() % 4 == 1 {
        return Err(bad());
    }
    let mut out = Vec::with_capacity(body.len() * 3 / 4);
    for chunk in body.chunks(4) {
        let mut v = [0u8; 4];
        for (i, &b) in chunk.iter().enumerate() {
            v[i] = b64_val(b).ok_or_else(bad)?;
        }
        match chunk.len() {
            4 => {
                out.push((v[0] << 2) | (v[1] >> 4));
                out.push((v[1] << 4) | (v[2] >> 2));
                out.push((v[2] << 6) | v[3]);
            }
            3 => {
                if (v[2] & 0x03) != 0 {
                    return Err(bad());
                }
                out.push((v[0] << 2) | (v[1] >> 4));
                out.push((v[1] << 4) | (v[2] >> 2));
            }
            2 => {
                if (v[1] & 0x0F) != 0 {
                    return Err(bad());
                }
                out.push((v[0] << 2) | (v[1] >> 4));
            }
            _ => return Err(bad()),
        }
    }
    String::from_utf8(out).map_err(|_| tr("Decoded Base64 is not valid UTF-8").to_string())
}

// --- URL percent-encoding / decoding ---

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

fn url_decode(input: &str) -> Result<String, String> {
    let bad = || tr("Invalid percent-encoding in URL").to_string();
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = bytes.get(i + 1).copied().and_then(hex_val).ok_or_else(bad)?;
            let lo = bytes.get(i + 2).copied().and_then(hex_val).ok_or_else(bad)?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| tr("Decoded URL is not valid UTF-8").to_string())
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

// --- Text & lines ---

fn trim_whitespace(input: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut prev_empty = false;
    for raw in input.split('\n') {
        let line = raw.trim();
        if line.is_empty() {
            if !out.is_empty() && !prev_empty {
                out.push("");
                prev_empty = true;
            }
        } else {
            out.push(line);
            prev_empty = false;
        }
    }
    while out.last() == Some(&"") {
        out.pop();
    }
    out.join("\n")
}

fn title_case(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut start_word = true;
    for c in input.chars() {
        if c.is_alphanumeric() {
            if start_word {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            start_word = false;
        } else {
            out.push(c);
            start_word = true;
        }
    }
    out
}

fn line_ending(input: &str) -> &'static str {
    if input.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

fn sort_lines(input: &str) -> String {
    let sep = line_ending(input);
    let mut lines: Vec<&str> = input.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    lines.sort_by_cached_key(|l| {
        let folded: String = l.chars().map(fold).collect();
        (folded, l.to_lowercase(), *l)
    });
    lines.join(sep)
}

fn dedupe_lines(input: &str) -> String {
    let sep = line_ending(input);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in input.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if seen.insert(line) {
            out.push(line);
        }
    }
    out.join(sep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_preserves_key_order_and_number_lexemes() {
        let raw = r#"{"z":1.00,"a":[1e10,-0.0,true,null,{}],"b":"hi\n\"x\""}"#;
        let pretty = apply(Transform::JsonPretty, raw).unwrap();
        assert_eq!(pretty, "{\n  \"z\": 1.00,\n  \"a\": [\n    1e10,\n    -0.0,\n    true,\n    null,\n    {}\n  ],\n  \"b\": \"hi\\n\\\"x\\\"\"\n}");
        let minified = apply(Transform::JsonMinify, &pretty).unwrap();
        assert_eq!(minified, raw);
    }

    #[test]
    fn json_reports_line_and_column_on_error() {
        let err = apply(Transform::JsonPretty, "{\n  \"a\": [1, 2,]\n}").unwrap_err();
        assert!(err.contains("line 2"), "{err}");
        assert!(err.contains("column 14"), "{err}");
        assert!(apply(Transform::JsonPretty, "").is_err());
        assert!(apply(Transform::JsonPretty, r#"{"a": 1} extra"#).is_err());
    }

    #[test]
    fn base64_encode_and_flexible_decode() {
        let msg = "Xin chào WinDrift!";
        let enc = apply(Transform::Base64Encode, msg).unwrap();
        assert_eq!(apply(Transform::Base64Decode, &enc).unwrap(), msg);
        // Whitespace and missing padding + URL-safe characters.
        let url_safe = enc.replace('+', "-").replace('/', "_").trim_end_matches('=').to_string();
        let spaced = format!("  {}\n  {}  ", &url_safe[..6], &url_safe[6..]);
        assert_eq!(apply(Transform::Base64Decode, &spaced).unwrap(), msg);
        // Invalid inputs.
        assert!(apply(Transform::Base64Decode, "").is_err());
        assert!(apply(Transform::Base64Decode, "a").is_err());
        assert!(apply(Transform::Base64Decode, "ab=c").is_err());
        assert!(apply(Transform::Base64Decode, "****").is_err());
        assert!(apply(Transform::Base64Decode, "AB==").is_err()); // non-zero trailing bits
        assert!(apply(Transform::Base64Decode, "//8=").is_err()); // invalid UTF-8
    }

    #[test]
    fn url_encode_and_decode() {
        let raw = "hello world?a=1&b=tiếng việt+ok";
        let enc = apply(Transform::UrlEncode, raw).unwrap();
        assert_eq!(enc, "hello%20world%3Fa%3D1%26b%3Dti%E1%BA%BFng%20vi%E1%BB%87t%2Bok");
        assert_eq!(apply(Transform::UrlDecode, &enc).unwrap(), raw);
        assert_eq!(apply(Transform::UrlDecode, "a+b%20c").unwrap(), "a+b c");
        assert!(apply(Transform::UrlDecode, "bad%2").is_err());
        assert!(apply(Transform::UrlDecode, "bad%ZZ").is_err());
        assert!(apply(Transform::UrlDecode, "%FF").is_err());
    }

    #[test]
    fn trim_case_sort_and_dedupe() {
        assert_eq!(apply(Transform::Trim, "\n  hello  \r\n\n\n\tworld\t\n\n").unwrap(), "hello\n\nworld");
        assert_eq!(apply(Transform::Upper, "đường phố").unwrap(), "ĐƯỜNG PHỐ");
        assert_eq!(apply(Transform::Lower, "ĐƯỜNG PHỐ").unwrap(), "đường phố");
        assert_eq!(apply(Transform::Title, "xin CHÀO thế_giới 123abc").unwrap(), "Xin Chào Thế_Giới 123abc");
        let sorted = apply(Transform::SortLines, "đèn\nbàn\nán\nan\ndê").unwrap();
        assert_eq!(sorted, "an\nán\nbàn\ndê\nđèn");
        let deduped = apply(Transform::DedupeLines, "b\r\na\r\nb\r\nc\r\na").unwrap();
        assert_eq!(deduped, "b\r\na\r\nc");
    }

    #[test]
    fn groups_contain_all_twelve_transforms() {
        let count: usize = Transform::GROUPS.iter().map(|g| g.len()).sum();
        assert_eq!(count, 12);
    }
}
