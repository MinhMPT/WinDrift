//! What a notification says and shows, taken from its original text (XML).

/// The words in it, one entry for each piece of text that is not empty.
pub fn lines(xml: &str) -> Vec<String> {
    let mut out = vec![];
    // Buttons and fields come after the visible part.
    let mut rest = &xml[..xml.find("</visual").unwrap_or(xml.len())];
    while let Some(i) = rest.find("<text") {
        rest = &rest[i + 5..];
        let Some(end) = end_of_tag(rest) else { break };
        let (tag, after) = (&rest[..end], &rest[end + 1..]);
        rest = after;
        if tag.ends_with('/') || !tag.is_empty() && !tag.starts_with(char::is_whitespace) {
            continue;
        }
        let Some(n) = after.find("</text") else { break };
        let words = match after[..n].trim().strip_prefix("<![CDATA[").and_then(|t| t.strip_suffix("]]>")) {
            Some(t) => t.trim().to_string(),
            None => plain(&after[..n]).trim().to_string(),
        };
        rest = &after[n..];
        if !words.is_empty() {
            // However a file ends its lines, XML has only one way.
            out.push(words.replace("\r\n", "\n"));
        }
    }
    out
}
/// A `>` inside of quotes does not end a tag.
fn end_of_tag(s: &str) -> Option<usize> {
    let mut quote = None;
    s.char_indices().find_map(|(i, c)| {
        match (quote, c) {
            (None, '>') => return Some(i),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if q == c => quote = None,
            _ => {}
        }
        None
    })
}

/// A picture shown beside the words, usually whoever wrote them.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub path: String,
    pub round: bool,
}

/// The picture that stands in for the app's icon, if it is a file on this PC.
pub fn face(xml: &str) -> Option<Face> {
    let mut rest = xml;
    while let Some(i) = rest.find("<image") {
        rest = &rest[i + 6..];
        let tag = &rest[..rest.find('>')?];
        if attr(tag, "placement").is_some_and(|p| p.eq_ignore_ascii_case("appLogoOverride")) {
            let path = file(&attr(tag, "src")?)?;
            return Some(Face { path, round: attr(tag, "hint-crop").is_some_and(|c| c.eq_ignore_ascii_case("circle")) });
        }
    }
    None
}

/// Whether a toast should stay visible until the user acts on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scenario {
    #[default]
    Default,
    IncomingCall,
    Alarm,
    Reminder,
}
impl Scenario {
    pub fn is_persistent(self) -> bool {
        !matches!(self, Scenario::Default)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationType {
    Foreground,
    Background,
    Protocol,
    SystemDismiss,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionOption {
    pub id: String,
    pub content: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputKind {
    Text { placeholder: Option<String>, default_value: Option<String> },
    Selection { default_id: Option<String>, options: Vec<SelectionOption> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Input {
    pub id: String,
    pub title: Option<String>,
    pub kind: InputKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub content: String,
    pub arguments: String,
    pub activation: ActivationType,
    pub input_id: Option<String>,
}

const MAX_INPUTS: usize = 5;
const MAX_ACTIONS: usize = 5;
const MAX_SELECTIONS: usize = 32;

/// The scenario declared on `<toast scenario="..."/>`.
pub fn scenario(xml: &str) -> Scenario {
    let Some(i) = xml.find("<toast") else { return Scenario::Default };
    let rest = &xml[i + 6..];
    let Some(end) = end_of_tag(rest) else { return Scenario::Default };
    let tag = &rest[..end];
    if !tag.starts_with(char::is_whitespace) {
        return Scenario::Default;
    }
    match attr(tag, "scenario") {
        Some(s) if s.eq_ignore_ascii_case("incomingCall") => Scenario::IncomingCall,
        Some(s) if s.eq_ignore_ascii_case("alarm") => Scenario::Alarm,
        Some(s) if s.eq_ignore_ascii_case("reminder") => Scenario::Reminder,
        _ => Scenario::Default,
    }
}

/// Parses `<actions>` inputs and buttons from a Windows toast XML payload.
/// Skips `placement="contextMenu"`, caps inputs/actions at 5 and selections at 32.
pub fn actions(xml: &str) -> (Vec<Input>, Vec<Action>) {
    let Some(start) = find_actions_body(xml) else { return (vec![], vec![]) };
    let Some(close) = start.find("</actions") else { return (vec![], vec![]) };
    let body = &start[..close];

    let mut inputs = Vec::new();
    let mut rest = body;
    while inputs.len() < MAX_INPUTS {
        let Some(i) = rest.find("<input") else { break };
        rest = &rest[i + 6..];
        let Some(end) = end_of_tag(rest) else { break };
        let tag = &rest[..end];
        let after = &rest[end + 1..];
        if !tag.is_empty() && !tag.starts_with(|c: char| c.is_whitespace() || c == '/') {
            rest = after;
            continue;
        }
        let self_closing = tag.trim_end().ends_with('/');
        let (inner, next) = if self_closing {
            ("", after)
        } else if let Some(close_i) = after.find("</input") {
            let skip = after[close_i..].find('>').map_or(after.len(), |g| close_i + g + 1);
            (&after[..close_i], &after[skip..])
        } else {
            ("", after)
        };
        rest = next;

        let Some(id) = attr(tag, "id").filter(|s| !s.is_empty()) else { continue };
        let title = attr(tag, "title").filter(|s| !s.trim().is_empty());
        let kind_str = attr(tag, "type").unwrap_or_default();
        if kind_str.eq_ignore_ascii_case("text") {
            let placeholder = attr(tag, "placeHolderContent").filter(|s| !s.trim().is_empty());
            let default_value = attr(tag, "defaultInput");
            inputs.push(Input { id, title, kind: InputKind::Text { placeholder, default_value } });
        } else if kind_str.eq_ignore_ascii_case("selection") {
            let default_id = attr(tag, "defaultInput").filter(|s| !s.is_empty());
            let options = parse_selections(inner);
            if !options.is_empty() {
                inputs.push(Input { id, title, kind: InputKind::Selection { default_id, options } });
            }
        }
    }

    let mut actions = Vec::new();
    let mut rest = body;
    while actions.len() < MAX_ACTIONS {
        let Some(i) = rest.find("<action") else { break };
        rest = &rest[i + 7..];
        let Some(end) = end_of_tag(rest) else { break };
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        if !tag.is_empty() && !tag.starts_with(|c: char| c.is_whitespace() || c == '/') {
            continue;
        }
        if attr(tag, "placement").is_some_and(|p| p.eq_ignore_ascii_case("contextMenu")) {
            continue;
        }
        let arguments = attr(tag, "arguments").unwrap_or_default();
        let activation = match attr(tag, "activationType") {
            None => ActivationType::Foreground,
            Some(a) if a.eq_ignore_ascii_case("foreground") => ActivationType::Foreground,
            Some(a) if a.eq_ignore_ascii_case("background") => ActivationType::Background,
            Some(a) if a.eq_ignore_ascii_case("protocol") => {
                if !is_link(&arguments) {
                    continue;
                }
                ActivationType::Protocol
            }
            Some(a) if a.eq_ignore_ascii_case("system:dismiss") => ActivationType::SystemDismiss,
            Some(a) if a.eq_ignore_ascii_case("system") && arguments.eq_ignore_ascii_case("dismiss") => ActivationType::SystemDismiss,
            Some(_) => continue,
        };
        let content = attr(tag, "content").unwrap_or_default();
        let input_id = attr(tag, "hint-inputId").filter(|s| !s.is_empty());
        if content.trim().is_empty() && input_id.is_none() && activation != ActivationType::SystemDismiss {
            continue;
        }
        actions.push(Action { content, arguments, activation, input_id });
    }

    (inputs, actions)
}

fn find_actions_body(xml: &str) -> Option<&str> {
    let mut rest = xml;
    while let Some(i) = rest.find("<actions") {
        rest = &rest[i + 8..];
        let end = end_of_tag(rest)?;
        let tag = &rest[..end];
        let after = &rest[end + 1..];
        if tag.trim_end().ends_with('/') {
            return None;
        }
        if tag.is_empty() || tag.starts_with(char::is_whitespace) {
            return Some(after);
        }
        rest = after;
    }
    None
}

fn parse_selections(inner: &str) -> Vec<SelectionOption> {
    let mut out = Vec::new();
    let mut rest = inner;
    while out.len() < MAX_SELECTIONS {
        let Some(i) = rest.find("<selection") else { break };
        rest = &rest[i + 10..];
        let Some(end) = end_of_tag(rest) else { break };
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        if !tag.is_empty() && !tag.starts_with(|c: char| c.is_whitespace() || c == '/') {
            continue;
        }
        let Some(id) = attr(tag, "id").filter(|s| !s.is_empty()) else { continue };
        let Some(content) = attr(tag, "content").filter(|s| !s.trim().is_empty()) else { continue };
        out.push(SelectionOption { id, content });
    }
    out
}

/// Whether the notification asks Windows not to play a sound (`<audio silent="true"/>`).
pub fn silent(xml: &str) -> bool {
    let mut rest = xml;
    while let Some(i) = rest.find("<audio") {
        rest = &rest[i + 6..];
        let Some(end) = end_of_tag(rest) else { break };
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        if !tag.is_empty() && !tag.starts_with(|c: char| c.is_whitespace() || c == '/') {
            continue;
        }
        if attr(tag, "silent").is_some_and(|v| v.eq_ignore_ascii_case("true")) {
            return true;
        }
    }
    false
}

/// Where a click on it leads, if that is an address anybody can open. Everything else in `launch` is
/// for the program that sent it.
pub fn link(xml: &str) -> Option<String> {
    let rest = &xml[xml.find("<toast")? + 6..];
    let tag = &rest[..end_of_tag(rest)?];
    if !tag.starts_with(char::is_whitespace) || !attr(tag, "activationType")?.eq_ignore_ascii_case("protocol") {
        return None;
    }
    attr(tag, "launch").filter(|l| is_link(l))
}
/// `ms-settings:…` or `https://…`, but no file and nothing that starts a program by its path.
pub fn is_link(s: &str) -> bool {
    let Some((scheme, _)) = s.split_once(':') else { return false };
    // One letter is a drive.
    let named = scheme.len() > 1 && scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    named && !["file", "shell"].iter().any(|n| scheme.eq_ignore_ascii_case(n))
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let mut at = 0;
    loop {
        let i = at + tag[at..].find(name)?;
        at = i + name.len();
        let Some(v) = tag[at..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        if !tag[..i].ends_with(char::is_whitespace) {
            continue;
        }
        let q = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let v = &v[1..];
        return Some(plain(&v[..v.find(q)?]));
    }
}
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').unwrap_or(0);
        let c = match rest.get(1..end).unwrap_or("") {
            "quot" => Some('"'),
            "apos" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        };
        // Whatever it is instead stays as it is.
        out.push(c.unwrap_or('&'));
        rest = &rest[if c.is_some() { end + 1 } else { 1 }..];
    }
    out + rest
}
/// `C:\…` or `file:///C:/…`. Whatever would have to be fetched is left alone.
fn file(src: &str) -> Option<String> {
    let p = match src.get(..5) {
        Some(f) if f.eq_ignore_ascii_case("file:") => decode(src[5..].trim_start_matches('/')),
        _ => src.to_string(),
    };
    let p = p.replace('/', "\\");
    let b = p.as_bytes();
    (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\').then_some(p)
}
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => {
                out.push(c);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_words() {
        let xml = &r#"<toast launch="a>b"><visual><binding template="ToastGeneric"><text hint-maxLines="1"> Ola &amp; Jan </text><text/><text></text>
            <image src="x"/><group><subgroup><text id='2' lang="a>b">1 &lt; 2 &#380;&#x142;&nbsp;</text></subgroup></group><text><![CDATA[a & b]]></text><text>c{end}d</text></binding></visual>
            <actions><input id="r" type="text"/><action content="x"/><text>no</text></actions></toast>"#
            .replace("{end}", "\r\n");
        assert_eq!(lines(xml), ["Ola & Jan", "1 < 2 żł&nbsp;", "a & b", "c\nd"]);
        for x in ["", "<text", "<text>", "<text>ą", "<texts>a</texts>", "<text a=\"", "<toast><visual/></toast>", "&", "<text>&</text"] {
            assert!(lines(x).iter().all(|l| l == "&"), "{x}");
        }
    }
    #[test]
    fn finds_who_wrote() {
        let f = |p: &str, round| Some(Face { path: p.into(), round });
        assert_eq!(face(r#"<toast><image placement="hero" src="C:\a.png"/><image placement="appLogoOverride" hint-crop="circle" src="C:\b &amp; c.png"/></toast>"#), f(r"C:\b & c.png", true));
        assert_eq!(face("<image src='file:///C%3A%5CTemp%5Cz%C4%85b.png' placement = 'appLogoOverride'/>"), f(r"C:\Temp\ząb.png", false));
        assert_eq!(face(r#"<image id="1" placement="appLogoOverride" src="C:\Temp/x"/>"#), f(r"C:\Temp\x", false));
    }
    #[test]
    fn finds_where_a_click_leads() {
        let to = |l: &str| Some(l.to_string());
        assert_eq!(link(r#"<toast activationType="protocol" launch="ms-settings:printers"><visual/></toast>"#), to("ms-settings:printers"));
        assert_eq!(link("<?xml version='1.0'?><toast launch='https://example.com/?a=1&amp;b=>' scenario='reminder' activationType = 'Protocol'/>"), to("https://example.com/?a=1&b=>"));
        for x in [
            "",
            "<toast",
            "<toast>",
            "<toasts activationType=\"protocol\" launch=\"a-b:c\"/>",
            // Only the program itself knows what this means.
            r#"<toast launch="ms-settings:printers"/>"#,
            r#"<toast activationType="foreground" launch="ms-settings:printers"/>"#,
            r#"<toast activationType="protocol"/>"#,
            // A button leads somewhere else than the notification.
            r#"<toast><actions><action activationType="protocol" launch="ms-settings:printers"/></actions></toast>"#,
            // Nothing that would start a program or open a file.
            r#"<toast activationType="protocol" launch=""/>"#,
            r#"<toast activationType="protocol" launch="calc.exe"/>"#,
            r#"<toast activationType="protocol" launch="C:\Windows\notepad.exe"/>"#,
            r#"<toast activationType="protocol" launch="\\server\a.exe"/>"#,
            r#"<toast activationType="protocol" launch="File:///C:/Windows/notepad.exe"/>"#,
            r#"<toast activationType="protocol" launch="shell:AppsFolder\x"/>"#,
            r#"<toast activationType="protocol" launch=" ms-settings:printers"/>"#,
            r#"<toast activationType="protocol" launch="1a:b"/>"#,
        ] {
            assert_eq!(link(x), None, "{x}");
        }
    }
    #[test]
    fn leaves_the_rest_alone() {
        for x in [
            "",
            "<image",
            "<image >",
            r#"<image src="C:\a.png"/>"#,
            r#"<image placement="appLogoOverride" src="https://example.com/a.png"/>"#,
            r#"<image placement="appLogoOverride" src="ms-appx:///a.png"/>"#,
            r#"<image placement="appLogoOverride" src="\\server\a.png"/>"#,
            r#"<image placement="appLogoOverride" xsrc="C:\a.png"/>"#,
            "<image placement=\"appLogoOverride\" src=\"ą",
        ] {
            assert_eq!(face(x), None, "{x}");
        }
    }
    #[test]
    fn reads_silent_audio() {
        assert!(silent(r#"<toast><audio silent="true"/></toast>"#));
        assert!(silent(r#"<toast><audio src="ms-winsoundevent:Notification.Default" silent = 'True'/></toast>"#));
        assert!(!silent(r#"<toast><audio silent="false"/></toast>"#));
        assert!(!silent(r#"<toast><visual><text>hi</text></visual></toast>"#));
        assert!(!silent(r#"<toast><audios silent="true"/></toast>"#));
        for x in ["", "<audio", "<audio silent="] {
            assert!(!silent(x), "{x}");
        }
    }

    #[test]
    fn reads_scenario() {
        assert_eq!(scenario(r#"<toast scenario="incomingCall"><visual/></toast>"#), Scenario::IncomingCall);
        assert_eq!(scenario(r#"<toast scenario='Alarm'><visual/></toast>"#), Scenario::Alarm);
        assert_eq!(scenario(r#"<toast scenario="reminder"><visual/></toast>"#), Scenario::Reminder);
        assert!(Scenario::IncomingCall.is_persistent());
        assert!(Scenario::Alarm.is_persistent());
        assert!(Scenario::Reminder.is_persistent());
        assert!(!Scenario::Default.is_persistent());
        assert_eq!(scenario(r#"<toast scenario="urgent"><visual/></toast>"#), Scenario::Default);
        assert_eq!(scenario(r#"<toasts scenario="alarm"/>"#), Scenario::Default);
        assert_eq!(scenario(""), Scenario::Default);
    }

    #[test]
    fn reads_inputs_and_actions_with_limits_and_safety() {
        let xml = r#"<toast><visual><text>Hi</text></visual><actions>
            <input id="reply" type="text" title="Message" placeHolderContent="Type a reply" defaultInput="Ok"/>
            <input id="snooze" type="selection" defaultInput="15" title="Snooze">
                <selection id="5" content="5 min"/>
                <selection id="15" content="15 min"/>
            </input>
            <action content="Send" arguments="action=reply" activationType="background" hint-inputId="reply"/>
            <action content="Open" arguments="https://example.com" activationType="protocol"/>
            <action content="Bad" arguments="file:///C:/Windows/cmd.exe" activationType="protocol"/>
            <action content="Hidden" arguments="ctx" placement="contextMenu"/>
            <action content="Dismiss" arguments="dismiss" activationType="system"/>
            <action content="Dismiss2" arguments="" activationType="system:dismiss"/>
            <action content="Unsupported" arguments="snooze" activationType="system"/>
            <action content="Call" arguments="answer"/>
        </actions></toast>"#;
        let (inputs, acts) = actions(xml);
        assert_eq!(inputs.len(), 2);
        assert_eq!(inputs[0], Input { id: "reply".into(), title: Some("Message".into()), kind: InputKind::Text { placeholder: Some("Type a reply".into()), default_value: Some("Ok".into()) } });
        assert_eq!(
            inputs[1],
            Input {
                id: "snooze".into(),
                title: Some("Snooze".into()),
                kind: InputKind::Selection {
                    default_id: Some("15".into()),
                    options: vec![SelectionOption { id: "5".into(), content: "5 min".into() }, SelectionOption { id: "15".into(), content: "15 min".into() }],
                }
            }
        );
        assert_eq!(acts.len(), 5);
        assert_eq!(acts[0], Action { content: "Send".into(), arguments: "action=reply".into(), activation: ActivationType::Background, input_id: Some("reply".into()) });
        assert_eq!(acts[1], Action { content: "Open".into(), arguments: "https://example.com".into(), activation: ActivationType::Protocol, input_id: None });
        assert_eq!(acts[2], Action { content: "Dismiss".into(), arguments: "dismiss".into(), activation: ActivationType::SystemDismiss, input_id: None });
        assert_eq!(acts[3], Action { content: "Dismiss2".into(), arguments: "".into(), activation: ActivationType::SystemDismiss, input_id: None });
        assert_eq!(acts[4], Action { content: "Call".into(), arguments: "answer".into(), activation: ActivationType::Foreground, input_id: None });
    }

    #[test]
    fn caps_inputs_actions_and_selections() {
        let mut xml = String::from("<toast><actions>");
        for i in 0..8 {
            xml.push_str(&format!(r#"<input id="t{i}" type="text"/>"#));
        }
        xml.push_str(r#"<input id="s" type="selection">"#);
        for i in 0..40 {
            xml.push_str(&format!(r#"<selection id="{i}" content="Opt {i}"/>"#));
        }
        xml.push_str("</input>");
        for i in 0..8 {
            xml.push_str(&format!(r#"<action content="Btn {i}" arguments="a{i}"/>"#));
        }
        xml.push_str("</actions></toast>");
        let (inputs, acts) = actions(&xml);
        assert_eq!(inputs.len(), 5);
        assert_eq!(acts.len(), 5);

        let sel_xml = {
            let mut s = String::from(r#"<toast><actions><input id="s" type="selection">"#);
            for i in 0..40 {
                s.push_str(&format!(r#"<selection id="{i}" content="Opt {i}"/>"#));
            }
            s.push_str("</input></actions></toast>");
            s
        };
        let (sel_inputs, _) = actions(&sel_xml);
        let InputKind::Selection { options, .. } = &sel_inputs[0].kind else { panic!("expected selection") };
        assert_eq!(options.len(), 32);
    }

    #[test]
    fn malformed_actions_are_safe() {
        for x in ["", "<actions/>", "<actions>", "<toast><actions><input id='x' type='selection'></input><action content=''/></actions></toast>"] {
            let (i, a) = actions(x);
            assert!(i.is_empty() && a.is_empty(), "{x}");
        }
    }
}
