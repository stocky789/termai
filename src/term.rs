//! The terminal view: an xterm-compatible screen (vt100 parser), drawn cell by
//! cell with egui, keyboard and paste input, mouse selection and scrollback.

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Vec2};

use crate::style::Icon;

#[derive(Clone)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color32,
    pub fg: Color32,
    pub cursor: Color32,
    pub selection: Color32,
    pub ansi: [Color32; 16],
    /// A glass theme: the tint over the window's blurred backdrop.
    pub glass: Option<Color32>,
}

impl Theme {
    /// Drawn as glass now: a glass theme, in a window that is glass.
    pub fn glass_on(&self) -> bool {
        self.glass.is_some() && crate::style::glass()
    }
    /// What fills the terminal: nothing on glass (the window's tint shows through).
    pub fn fill(&self) -> Color32 {
        if self.glass_on() {
            Color32::TRANSPARENT
        } else {
            self.bg
        }
    }
    /// One surface with the chrome: drawn with the design tokens, not tints of its own colours.
    pub fn tokens(&self) -> bool {
        self.glass_on() || self.bg == crate::style::BG_BASE_SOLID
    }
}

const fn c(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Text TermAI adds after commands the AI runs so it can tell when they finish
/// (the shell prints ESC ] 7717 ; exit-code BEL). The echo is hidden on screen.
pub const MARK_SH: &str = "; printf '\\033]7717;%s\\007' $?";
pub const MARK_PS: &str = "; Write-Host -NoNewline \"$([char]27)]7717;$(if ($?) {0} else {1})$([char]7)\"";
/// fish and csh/tcsh keep the exit code in $status, not $?.
pub const MARK_STATUS: &str = "; printf '\\033]7717;%s\\007' $status";
const HIDDEN: &[&str] = &[MARK_SH, MARK_PS, MARK_STATUS];

/// Removes TermAI's marker text from copied or AI-bound text.
pub fn without_markers(s: &str) -> String {
    if !s.contains("7717") {
        return s.to_string();
    }
    let mut out = s.to_string();
    for h in HIDDEN {
        out = out.replace(h, "");
    }
    out
}

pub const DEFAULT_THEME: &str = "TermAI Dark";

/// Cached static list of built-in themes (built once per process).
pub fn themes_slice() -> &'static [Theme] {
    static THEMES: std::sync::OnceLock<Vec<Theme>> = std::sync::OnceLock::new();
    THEMES.get_or_init(build_themes).as_slice()
}

pub fn themes() -> Vec<Theme> {
    themes_slice().to_vec()
}

fn build_themes() -> Vec<Theme> {
    // Glass themes: `glass` is the window's tint (its alpha = how much of the blurred
    // desktop it hides) and `bg` the same colour, opaque, for where glass is off.
    let glass = |r: u8, g: u8, b: u8, a: u8| Some(Color32::from_rgba_unmultiplied(r, g, b, a));
    vec![
        // Glacial blue-black glass with the GitHub Dark palette.
        Theme {
            name: "Black Ice",
            bg: c(0x0a0d13),
            fg: c(0xe6edf3),
            cursor: c(0x58a6ff),
            selection: Color32::from_rgba_unmultiplied(0x58, 0xa6, 0xff, 0x47),
            ansi: [
                c(0x484f58), c(0xff7b72), c(0x3fb950), c(0xd29922), c(0x58a6ff), c(0xbc8cff), c(0x39c5cf), c(0xb1bac4),
                c(0x6e7681), c(0xffa198), c(0x56d364), c(0xe3b341), c(0x79c0ff), c(0xd2a8ff), c(0x56d4dd), c(0xffffff),
            ],
            glass: glass(0x0a, 0x0d, 0x13, 0xc8),
        },
        // Neutral graphite glass.
        Theme {
            name: "Smoked Glass",
            bg: c(0x121315),
            fg: c(0xdcdfe5),
            cursor: c(0xe6e8ee),
            selection: Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, 0x30),
            ansi: [
                c(0x3a3d44), c(0xf7768e), c(0x9ece6a), c(0xe0af68), c(0x7aa2f7), c(0xbb9af7), c(0x7dcfff), c(0xc0c4cf),
                c(0x6b707c), c(0xff8fa3), c(0xb5e48c), c(0xffc777), c(0x8fb3ff), c(0xcba6f7), c(0xa4e4ff), c(0xffffff),
            ],
            glass: glass(0x12, 0x13, 0x15, 0xc4),
        },
        // Teal-black glass.
        Theme {
            name: "Deep Sea",
            bg: c(0x041218),
            fg: c(0xd3e7ea),
            cursor: c(0x5eead4),
            selection: Color32::from_rgba_unmultiplied(0x2d, 0xd4, 0xbf, 0x40),
            ansi: [
                c(0x2a4650), c(0xff7a85), c(0x5ee6a8), c(0xf0c674), c(0x5cb8ff), c(0xc4a1ff), c(0x4fd8e0), c(0xb8ccd1),
                c(0x56727c), c(0xff9aa2), c(0x86f0c0), c(0xffd98a), c(0x8accff), c(0xd8bdff), c(0x86e8ee), c(0xf2fbfc),
            ],
            glass: glass(0x04, 0x12, 0x18, 0xc8),
        },
        // Violet-black glass.
        Theme {
            name: "Nebula",
            bg: c(0x100a1c),
            fg: c(0xe6e0f7),
            cursor: c(0xb794ff),
            selection: Color32::from_rgba_unmultiplied(0x9f, 0x7a, 0xea, 0x48),
            ansi: [
                c(0x3a3054), c(0xff7eb6), c(0x8de0a6), c(0xf2cc8f), c(0x82aaff), c(0xc59cff), c(0x7ad7f0), c(0xc9c2de),
                c(0x655b88), c(0xff9dc8), c(0xa8ecbc), c(0xffdca8), c(0xa3c1ff), c(0xd9bcff), c(0xa2e6f7), c(0xffffff),
            ],
            glass: glass(0x10, 0x0a, 0x1c, 0xc8),
        },
        // Warm amber-black glass.
        Theme {
            name: "Ember",
            bg: c(0x160c09),
            fg: c(0xf2e6da),
            cursor: c(0xff9e64),
            selection: Color32::from_rgba_unmultiplied(0xff, 0x9e, 0x64, 0x40),
            ansi: [
                c(0x45322b), c(0xff6b6b), c(0xa3d17a), c(0xf2b866), c(0x7fb4e6), c(0xe39ad3), c(0x79cfc0), c(0xd9c8ba),
                c(0x75594e), c(0xff8f8a), c(0xbfe39a), c(0xffd08a), c(0xa3ccf2), c(0xf0b8e2), c(0xa0e2d5), c(0xfff7ef),
            ],
            glass: glass(0x16, 0x0c, 0x09, 0xc8),
        },
        // The default: neutral near-black like Warp, bg = the app's solid base so the terminal and
        // the chrome are one surface (CO-2).
        Theme {
            name: "TermAI Dark",
            bg: c(0x0f1013),
            fg: c(0xd4d7de),
            cursor: c(0x4c8dff),
            selection: Color32::from_rgba_unmultiplied(0x4c, 0x8d, 0xff, 0x4d),
            ansi: [
                c(0x2b2f38), c(0xf7768e), c(0x9ece6a), c(0xe0af68), c(0x7aa2f7), c(0xbb9af7), c(0x7dcfff), c(0xc0c4cf),
                c(0x5c6370), c(0xff8fa3), c(0xb5e48c), c(0xffc777), c(0x8fb3ff), c(0xcba6f7), c(0xa4e4ff), c(0xffffff),
            ],
            glass: None,
        },
        Theme {
            name: "Tokyo Night",
            bg: c(0x1a1b26),
            fg: c(0xc0caf5),
            cursor: c(0xc0caf5),
            selection: Color32::from_rgba_unmultiplied(0x33, 0x46, 0x7c, 0xb0),
            ansi: [
                c(0x15161e), c(0xf7768e), c(0x9ece6a), c(0xe0af68), c(0x7aa2f7), c(0xbb9af7), c(0x7dcfff), c(0xa9b1d6),
                c(0x414868), c(0xf7768e), c(0x9ece6a), c(0xe0af68), c(0x7aa2f7), c(0xbb9af7), c(0x7dcfff), c(0xc0caf5),
            ],
            glass: None,
        },
        Theme {
            name: "Catppuccin Mocha",
            bg: c(0x1e1e2e),
            fg: c(0xcdd6f4),
            cursor: c(0xf5e0dc),
            selection: Color32::from_rgba_unmultiplied(0x58, 0x5b, 0x70, 0xb0),
            ansi: [
                c(0x45475a), c(0xf38ba8), c(0xa6e3a1), c(0xf9e2af), c(0x89b4fa), c(0xf5c2e7), c(0x94e2d5), c(0xbac2de),
                c(0x585b70), c(0xf38ba8), c(0xa6e3a1), c(0xf9e2af), c(0x89b4fa), c(0xf5c2e7), c(0x94e2d5), c(0xa6adc8),
            ],
            glass: None,
        },
        Theme {
            name: "One Dark",
            bg: c(0x21252b),
            fg: c(0xabb2bf),
            cursor: c(0x528bff),
            selection: Color32::from_rgba_unmultiplied(0x3e, 0x44, 0x51, 0xd0),
            ansi: [
                c(0x282c34), c(0xe06c75), c(0x98c379), c(0xe5c07b), c(0x61afef), c(0xc678dd), c(0x56b6c2), c(0xabb2bf),
                c(0x5c6370), c(0xe06c75), c(0x98c379), c(0xe5c07b), c(0x61afef), c(0xc678dd), c(0x56b6c2), c(0xffffff),
            ],
            glass: None,
        },
        Theme {
            name: "GitHub Dark",
            bg: c(0x0d1117),
            fg: c(0xe6edf3),
            cursor: c(0x2f81f7),
            selection: Color32::from_rgba_unmultiplied(0x26, 0x4f, 0x78, 0xc0),
            ansi: [
                c(0x484f58), c(0xff7b72), c(0x3fb950), c(0xd29922), c(0x58a6ff), c(0xbc8cff), c(0x39c5cf), c(0xb1bac4),
                c(0x6e7681), c(0xffa198), c(0x56d364), c(0xe3b341), c(0x79c0ff), c(0xd2a8ff), c(0x56d4dd), c(0xffffff),
            ],
            glass: None,
        },
        Theme {
            name: "Midnight Green",
            bg: c(0x0d1211),
            fg: c(0x3ccf8e),
            cursor: c(0x3ccf8e),
            selection: Color32::from_rgba_unmultiplied(0x3c, 0xcf, 0x8e, 0x50),
            ansi: [
                c(0x26302d), c(0xf25e61), c(0x2fa36b), c(0xe0af68), c(0x4c8dff), c(0xc678dd), c(0x45c8dc), c(0xd4d7de),
                c(0x5c6b66), c(0xff7b7e), c(0x62e0a6), c(0xffc777), c(0x8fb3ff), c(0xd6a8ff), c(0x7ddfec), c(0xffffff),
            ],
            glass: None,
        },
        Theme {
            name: "Night Owl",
            bg: c(0x011627),
            fg: c(0xd6deeb),
            cursor: c(0x80a4c2),
            selection: Color32::from_rgba_unmultiplied(90, 120, 200, 90),
            ansi: [
                c(0x011627), c(0xef5350), c(0x22da6e), c(0xaddb67), c(0x82aaff), c(0xc792ea), c(0x21c7a8), c(0xd6deeb),
                c(0x575656), c(0xef5350), c(0x22da6e), c(0xffeb95), c(0x82aaff), c(0xc792ea), c(0x7fdbca), c(0xffffff),
            ],
            glass: None,
        },
        Theme {
            name: "Dracula",
            bg: c(0x282a36),
            fg: c(0xf8f8f2),
            cursor: c(0xf8f8f2),
            selection: Color32::from_rgba_unmultiplied(68, 71, 90, 160),
            ansi: [
                c(0x21222c), c(0xff5555), c(0x50fa7b), c(0xf1fa8c), c(0xbd93f9), c(0xff79c6), c(0x8be9fd), c(0xf8f8f2),
                c(0x6272a4), c(0xff6e6e), c(0x69ff94), c(0xffffa5), c(0xd6acff), c(0xff92df), c(0xa4ffff), c(0xffffff),
            ],
            glass: None,
        },
        Theme {
            name: "Solarized Dark",
            bg: c(0x002b36),
            fg: c(0x839496),
            cursor: c(0x93a1a1),
            selection: Color32::from_rgba_unmultiplied(7, 54, 66, 200),
            ansi: [
                c(0x073642), c(0xdc322f), c(0x859900), c(0xb58900), c(0x268bd2), c(0xd33682), c(0x2aa198), c(0xeee8d5),
                c(0x002b36), c(0xcb4b16), c(0x586e75), c(0x657b83), c(0x839496), c(0x6c71c4), c(0x93a1a1), c(0xfdf6e3),
            ],
            glass: None,
        },
        Theme {
            name: "Nord",
            bg: c(0x2e3440),
            fg: c(0xd8dee9),
            cursor: c(0xd8dee9),
            selection: Color32::from_rgba_unmultiplied(67, 76, 94, 180),
            ansi: [
                c(0x3b4252), c(0xbf616a), c(0xa3be8c), c(0xebcb8b), c(0x81a1c1), c(0xb48ead), c(0x88c0d0), c(0xe5e9f0),
                c(0x4c566a), c(0xbf616a), c(0xa3be8c), c(0xebcb8b), c(0x81a1c1), c(0xb48ead), c(0x8fbcbb), c(0xeceff4),
            ],
            glass: None,
        },
        Theme {
            name: "Gruvbox Dark",
            bg: c(0x282828),
            fg: c(0xebdbb2),
            cursor: c(0xebdbb2),
            selection: Color32::from_rgba_unmultiplied(80, 73, 69, 180),
            ansi: [
                c(0x282828), c(0xcc241d), c(0x98971a), c(0xd79921), c(0x458588), c(0xb16286), c(0x689d6a), c(0xa89984),
                c(0x928374), c(0xfb4934), c(0xb8bb26), c(0xfabd2f), c(0x83a598), c(0xd3869b), c(0x8ec07c), c(0xebdbb2),
            ],
            glass: None,
        },
        Theme {
            name: "Paper Light",
            bg: c(0xfafafa),
            fg: c(0x383a42),
            cursor: c(0x526fff),
            selection: Color32::from_rgba_unmultiplied(82, 111, 255, 60),
            ansi: [
                c(0x383a42), c(0xe45649), c(0x50a14f), c(0xc18401), c(0x0184bc), c(0xa626a4), c(0x0997b3), c(0xfafafa),
                c(0x4f525e), c(0xe06c75), c(0x98c379), c(0xe5c07b), c(0x61afef), c(0xc678dd), c(0x56b6c2), c(0xffffff),
            ],
            glass: None,
        },
    ]
}

pub fn theme_by_name(name: &str) -> Theme {
    let all = themes_slice();
    all.iter().find(|t| t.name == name).or_else(|| all.iter().find(|t| t.name == DEFAULT_THEME)).cloned().unwrap_or_else(|| all[0].clone())
}

fn xterm_256(i: u8, t: &Theme) -> Color32 {
    match i {
        0..=15 => t.ansi[i as usize],
        16..=231 => {
            let i = i - 16;
            let lvl = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Color32::from_rgb(lvl(i / 36), lvl((i / 6) % 6), lvl(i % 6))
        }
        _ => {
            let g = 8 + (i - 232) * 10;
            Color32::from_rgb(g, g, g)
        }
    }
}

fn resolve(col: vt100::Color, default: Color32, t: &Theme, bold: bool) -> Color32 {
    match col {
        vt100::Color::Default => default,
        vt100::Color::Idx(i) => xterm_256(if bold && i < 8 { i + 8 } else { i }, t),
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
    }
}

/// Removes escape sequences so the AI and the agent can read plain output.
pub fn strip_ansi(bytes: &[u8]) -> String {
    let s = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(ch) = it.next() {
        match ch {
            '\x1b' => match it.next() {
                Some('[') => {
                    for n in it.by_ref() {
                        if ('@'..='~').contains(&n) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    while let Some(n) = it.next() {
                        if n == '\x07' {
                            break;
                        }
                        if n == '\x1b' {
                            it.next();
                            break;
                        }
                    }
                }
                Some('(') | Some(')') => {
                    it.next();
                }
                _ => {}
            },
            '\r' => {}
            '\x07' | '\x08' | '\x00' => {}
            _ => out.push(ch),
        }
    }
    out
}

// =====================================================================
// Shell integration markers (OSC 133 / OSC 7 / TermAI's 7717 and 7719)
// =====================================================================

/// What a shell-integration escape sequence says.
#[derive(Clone, Debug, PartialEq)]
pub enum MarkKind {
    /// OSC 133;A — the prompt starts.
    PromptStart,
    /// OSC 133;B — the prompt ends, the command line starts.
    InputStart,
    /// OSC 133;C — the command was entered, its output starts.
    OutputStart,
    /// OSC 133;D[;exit] — the command finished.
    Finished(Option<i32>),
    /// OSC 7;file://host/path — the shell's current folder.
    Cwd(String),
    /// ESC ] 7717 ; exit BEL — TermAI's per-command marker (agent commands).
    AgentExit(Option<i32>),
    /// ESC ] 7719 ; name BEL — which shell TermAI's hooks run in.
    Shell(String),
}

/// A marker together with where the cursor was when it arrived.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub kind: MarkKind,
    /// Absolute row: rows ever scrolled off + scrollback length + cursor row.
    pub abs: i64,
    pub col: u16,
    pub alt: bool,
}

/// Parses the parameters of an OSC sequence (split on ';', as vt100 hands them over).
pub fn parse_osc(params: &[&[u8]]) -> Option<MarkKind> {
    let head = *params.first()?;
    let arg = |i: usize| params.get(i).map(|p| String::from_utf8_lossy(p).trim().to_string());
    match head {
        b"133" => {
            let sub = arg(1)?;
            match sub.chars().next()? {
                'A' => Some(MarkKind::PromptStart),
                'B' => Some(MarkKind::InputStart),
                'C' => Some(MarkKind::OutputStart),
                'D' => Some(MarkKind::Finished(arg(2).and_then(|c| c.parse().ok()))),
                _ => None,
            }
        }
        b"7" => {
            let url = params[1..].iter().map(|p| String::from_utf8_lossy(p).to_string()).collect::<Vec<_>>().join(";");
            cwd_from_url(&url).map(MarkKind::Cwd)
        }
        b"7717" => Some(MarkKind::AgentExit(arg(1).and_then(|c| c.parse().ok()))),
        b"7719" => arg(1).filter(|s| !s.is_empty()).map(MarkKind::Shell),
        _ => None,
    }
}

/// "file://host/home/me/x%20y" → "/home/me/x y"; "file://PC/C:/Users/me" → "C:/Users/me".
pub fn cwd_from_url(url: &str) -> Option<String> {
    let rest = url.trim().strip_prefix("file://")?;
    let path = &rest[rest.find('/')?..];
    let mut out = Vec::with_capacity(path.len());
    let b = path.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&path[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    let mut p = String::from_utf8_lossy(&out).to_string();
    // Windows drive paths come as /C:/...
    if p.len() >= 3 && p.as_bytes()[0] == b'/' && p.as_bytes()[2] == b':' {
        p.remove(0);
    }
    (!p.is_empty()).then_some(p)
}

/// Maximum decoded payload accepted from an OSC 52 clipboard write (256 KiB).
const OSC52_MAX_BYTES: usize = 256 * 1024;
/// Maximum OSC 8 hyperlink spans retained per terminal.
const OSC8_LINKS_CAP: usize = 2000;

/// An OSC 8 hyperlink span recorded in absolute terminal coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Osc8Span {
    pub url: String,
    pub start_abs: i64,
    pub start_col: u16,
    pub end_abs: i64,
    pub end_col: u16,
}

fn is_safe_url(url: &str) -> bool {
    let u = url.trim();
    if u.is_empty() || u.len() > 4096 || u.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let lower = u.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")
}

fn osc_rgb(col: Color32) -> String {
    let dup = |v: u8| ((v as u16) << 8) | (v as u16);
    format!("rgb:{:04x}/{:04x}/{:04x}", dup(col.r()), dup(col.g()), dup(col.b()))
}

fn decode_osc52(data: &[u8]) -> Option<String> {
    if data.is_empty() {
        return Some(String::new());
    }
    // Base64 expands by ~4/3; reject huge payloads before allocating.
    if data.len() > OSC52_MAX_BYTES * 4 / 3 + 16 {
        return None;
    }
    let clean: Vec<u8> = data.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() > OSC52_MAX_BYTES * 4 / 3 + 4 {
        return None;
    }
    let decoded = if clean.len().is_multiple_of(4) {
        data_encoding::BASE64.decode(&clean).ok()?
    } else {
        let trimmed = clean.iter().copied().take_while(|&b| b != b'=').collect::<Vec<_>>();
        data_encoding::BASE64_NOPAD.decode(&trimmed).ok()?
    };
    if decoded.len() > OSC52_MAX_BYTES {
        return None;
    }
    String::from_utf8(decoded).ok()
}

/// vt100 callbacks: records shell-integration markers at the exact cursor position
/// they arrived at, answers terminal queries (DSR/DA1/DA2/XTVERSION/OSC 10/11) at
/// the exact stream point, handles OSC 52 clipboard writes and OSC 8 hyperlinks, and
/// counts rows dropped off the top of the scrollback so rows can be numbered absolutely.
pub struct Hooks {
    /// Rows that left the scrollback for good (capacity reached or erased with CSI 3 J).
    pub evicted: i64,
    pub marks: Vec<Mark>,
    pub replies: Vec<u8>,
    pub pending_clipboard: Option<String>,
    pub links: Vec<Osc8Span>,
    active_link: Option<(String, i64, u16)>,
    pub theme_fg: Color32,
    pub theme_bg: Color32,
}

impl Default for Hooks {
    fn default() -> Self {
        let def = theme_by_name(DEFAULT_THEME);
        Self {
            evicted: 0,
            marks: Vec::new(),
            replies: Vec::new(),
            pending_clipboard: None,
            links: Vec::new(),
            active_link: None,
            theme_fg: def.fg,
            theme_bg: def.bg,
        }
    }
}

impl vt100::Callbacks for Hooks {
    fn copy_to_clipboard(&mut self, _screen: &mut vt100::Screen, _ty: &[u8], data: &[u8]) {
        if let Some(text) = decode_osc52(data) {
            self.pending_clipboard = Some(text);
        }
    }

    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        i1: Option<u8>,
        i2: Option<u8>,
        params: &[&[u16]],
        c: char,
    ) {
        if i2.is_some() {
            return;
        }
        let p0 = params.first().and_then(|p| p.first().copied()).unwrap_or(0);
        match (i1, c) {
            // DSR: Cursor Position Report (\x1b[6n) at the exact stream position.
            (None, 'n') if p0 == 6 => {
                let (r, col) = screen.cursor_position();
                self.replies.extend_from_slice(format!("\x1b[{};{}R", r + 1, col + 1).as_bytes());
            }
            // DSR: Device Status Report (\x1b[5n).
            (None, 'n') if p0 == 5 => {
                self.replies.extend_from_slice(b"\x1b[0n");
            }
            // DA1: Primary Device Attributes (\x1b[c or \x1b[0c).
            (None, 'c') if p0 == 0 && params.len() <= 1 => {
                self.replies.extend_from_slice(b"\x1b[?62;22c");
            }
            // DA2: Secondary Device Attributes (\x1b[>c or \x1b[>0c).
            (Some(b'>'), 'c') if p0 == 0 && params.len() <= 1 => {
                self.replies.extend_from_slice(b"\x1b[>0;10;1c");
            }
            // XTVERSION (\x1b[>q or \x1b[>0q).
            (Some(b'>'), 'q') if p0 == 0 && params.len() <= 1 => {
                self.replies.extend_from_slice(b"\x1bP>|TermAI\x1b\\");
            }
            _ => {}
        }
    }

    fn unhandled_osc(&mut self, screen: &mut vt100::Screen, params: &[&[u8]]) {
        match params {
            [b"10", b"?"] => {
                self.replies.extend_from_slice(format!("\x1b]10;{}\x1b\\", osc_rgb(self.theme_fg)).as_bytes());
                return;
            }
            [b"11", b"?"] => {
                self.replies.extend_from_slice(format!("\x1b]11;{}\x1b\\", osc_rgb(self.theme_bg)).as_bytes());
                return;
            }
            _ => {}
        }
        if matches!(params.first().copied(), Some(b"8")) {
            let (r, col) = screen.cursor_position();
            let abs = self.evicted + screen.scrollback_len() as i64 + r as i64;
            if let Some((url, start_abs, start_col)) = self.active_link.take() {
                if (abs, col) > (start_abs, start_col) {
                    self.links.push(Osc8Span { url, start_abs, start_col, end_abs: abs, end_col: col });
                }
            }
            let uri = params
                .get(2..)
                .map(|rest| rest.iter().map(|p| String::from_utf8_lossy(p)).collect::<Vec<_>>().join(";"))
                .unwrap_or_default();
            let uri = uri.trim();
            if !uri.is_empty() && is_safe_url(uri) {
                self.active_link = Some((uri.to_string(), abs, col));
            }
            return;
        }
        if let Some(kind) = parse_osc(params) {
            let (r, c) = screen.cursor_position();
            let abs = self.evicted + screen.scrollback_len() as i64 + r as i64;
            self.marks.push(Mark { kind, abs, col: c, alt: screen.alternate_screen() });
        }
    }

    fn on_scroll(&mut self, _: vt100::capture::RowContents<'_>, alternate_screen: bool) {
        if !alternate_screen {
            self.evicted += 1;
        }
    }
}

/// One command and its output (a Warp-style block).
#[derive(Clone, Debug)]
pub struct Block {
    pub id: u64,
    pub prompt_abs: i64,
    /// Where the command line starts (133;B).
    pub input: Option<(i64, u16)>,
    /// Where the output starts (133;C).
    pub output: Option<(i64, u16)>,
    /// Where the command finished (133;D).
    pub end: Option<(i64, u16)>,
    pub command: String,
    pub cwd: Option<String>,
    pub exit: Option<i32>,
    pub finished: bool,
    pub started_at: Option<f64>,
    pub finished_at: Option<f64>,
    pub wall_start: Option<std::time::SystemTime>,
    /// Run by TermAI's AI (suggestion, chat or agent).
    pub ai: bool,
    /// Plain output, saved when the command finished.
    pub output_text: Option<String>,
    /// Lines in `output_text` (counted once, not every frame its folded header shows).
    output_text_lines: usize,
    /// The person closed the failure footer.
    pub dismissed: bool,
    /// Folded to one header row. None follows the default (AI blocks fold, the
    /// person's own commands don't); Some is what the person (or the AI panel) chose.
    pub collapsed: Option<bool>,
    /// The output as a table (docker ps, kubectl get, …; blockfmt.rs) and the row
    /// its text starts on.
    pub table: Option<std::sync::Arc<crate::blockfmt::Table>>,
    table_first: i64,
    /// The person asked for the program's own output instead of the table.
    pub raw: bool,
}

impl Block {
    fn new(id: u64, prompt_abs: i64, cwd: Option<String>) -> Self {
        Block {
            id,
            prompt_abs,
            input: None,
            output: None,
            end: None,
            command: String::new(),
            cwd,
            exit: None,
            finished: false,
            started_at: None,
            finished_at: None,
            wall_start: None,
            ai: false,
            output_text: None,
            output_text_lines: 0,
            dismissed: false,
            collapsed: None,
            table: None,
            table_first: 0,
            raw: false,
        }
    }
    /// Whether the block is drawn folded: one header row instead of its prompt,
    /// command and output (a running block keeps a short live tail under the
    /// header). Commands the AI ran fold by default.
    pub fn is_collapsed(&self) -> bool {
        self.output.is_some() && self.collapsed.unwrap_or(self.ai)
    }
    pub fn running(&self) -> bool {
        self.output.is_some() && !self.finished
    }
    pub fn failed(&self) -> bool {
        self.finished && self.exit.map(|c| c != 0).unwrap_or(false)
    }
    /// Seconds the command took (or has been running).
    pub fn duration(&self, now: f64) -> Option<f64> {
        let s = self.started_at?;
        Some(self.finished_at.unwrap_or(now) - s)
    }
    /// The last row of the block given the cursor row (for running/prompt blocks).
    fn own_last(&self, cursor_abs: i64) -> i64 {
        match self.end {
            Some((r, c)) if self.finished => (if c == 0 { r - 1 } else { r }).max(self.prompt_abs),
            _ => cursor_abs.max(self.prompt_abs),
        }
    }
}

/// Where an AI card sits in the terminal's timeline: after a block (after its last
/// row, whatever that becomes while it runs), or after an absolute row when the shell
/// has no blocks. Taken once, when the card first shows (`Terminal::anchor_now`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Anchor {
    Block(u64),
    /// The row, how many times the screen had been cleared then (a later clear
    /// wipes the rows it was on), and how many times the history had been rewrapped
    /// to a new width (the row's text may have moved since).
    Row(i64, u32, u32),
}

/// An AI card the caller draws into the timeline (ai_timeline.rs): `rows` view lines
/// tall, so scrolling stays in whole lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub key: u64,
    pub anchor: Anchor,
    pub rows: u16,
}

/// A card placed this frame: after absolute row `after` (a folded block's last row
/// for cards that follow it). `card` indexes `Terminal::cards`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Placed {
    card: usize,
    after: i64,
    rows: u16,
}

/// A position in the timeline: an absolute row and how many of the card lines after
/// it are included (None: all of them).
type Pos = (i64, Option<u32>);

pub struct Terminal {
    pub parser: vt100::Parser<Hooks>,
    pub cols: u16,
    pub rows: u16,
    /// Where the view ends when scrolled back (None: the live end, following new
    /// output). An absolute timeline position, independent of the parser's own
    /// scrollback window: AI cards add lines the parser knows nothing about, so a
    /// view inside the first screenful of rows (a long prompt card in a new session)
    /// could not be expressed as a scrollback offset.
    at: Option<Pos>,
    /// Wheel movement not yet a whole line (points).
    wheel: f32,
    /// The AI cards of the timeline, set by the caller before `show`.
    pub cards: Vec<Card>,
    /// Finished blocks an AI card draws itself (set by the caller before `show`): they
    /// take no lines of the view.
    pub owned: Vec<u64>,
    /// Screen clears (CSI 2 J) seen so far (see `Anchor::Row`).
    clears: u32,
    /// Plain-text copy of everything the session printed (capped), for the AI.
    pub transcript: String,
    /// Selection ends as (absolute row, column); a folded block's header row counts as its prompt row.
    sel_start: Option<(i64, u16)>,
    sel_end: Option<(i64, u16)>,
    /// The selected text, worked out whenever the selection changes.
    sel_text: Option<String>,
    /// First and last row key of the lines drawn last frame (for select all).
    view_span: Option<(i64, i64)>,
    /// Rows above this were on screen when it was last cleared (CSI 2 J): at the
    /// bottom of the history they are not pulled back in to fill space left by folded blocks.
    clear_floor: i64,
    pub has_focus: bool,
    pub last_output: f64,
    /// Last key press or paste (the cursor stops blinking after 10 s idle).
    pub last_input: f64,
    /// Characters dropped from the front of `transcript` so far (keeps offsets stable).
    pub drained: usize,
    /// How many command-finished markers arrived (7717 or OSC 133;D), and the last exit code.
    pub exits: u64,
    pub last_exit: Option<i32>,
    /// Incomplete transcript bytes. Only a trailing clear prefix is also pending in the parser.
    text_carry: Vec<u8>,
    /// Answers to send back to the program (DSR, DA1/DA2, XTVERSION, OSC 10/11).
    pub replies: Vec<u8>,
    /// Pending OSC 52 clipboard write, copied to the system clipboard on next draw.
    pub pending_clipboard: Option<String>,
    /// OSC 8 hyperlink spans recorded in absolute terminal coordinates.
    osc8_links: Vec<Osc8Span>,
    /// Active mouse button held while mouse protocol forwarding is enabled: (button, col, row).
    mouse_down: Option<(u8, u16, u16)>,
    /// Last screen cell reported for AnyMotion mouse protocol.
    last_mouse_cell: Option<(u16, u16)>,
    /// True while a Shift+drag local selection is in progress during mouse reporting.
    shift_selecting: bool,
    /// Active IME preedit text while composing CJK / dead-key characters.
    ime_preedit: String,
    /// Terminal output / scrollback search state (Ctrl+Shift+F / Cmd+F).
    pub search_open: bool,
    pub search_query: String,
    /// Logical matches as `(start_abs, start_col, end_col_on_start_row)` in ascending order.
    pub search_matches: Vec<(i64, u16, u16)>,
    /// All per-row highlight spans `(abs_row, col_start, col_end, match_idx)` sorted by `(abs_row, col_start)`.
    pub(crate) search_spans: Vec<(i64, u16, u16, usize)>,
    pub search_current: usize,
    /// Anchored `(start_abs, start_col)` of the current match so it survives rescans and eviction.
    search_anchor: Option<(i64, u16)>,
    search_focus: bool,
    search_dirty: bool,
    /// Last `now` (seconds) when `update_search` ran, for throttling rescans while streaming.
    search_last_scan: f64,
    /// Cached scan metadata so streaming output can incrementally scan only new / live rows.
    search_scanned_query: String,
    search_scanned_alt: bool,
    search_scanned_cols: u16,
    search_scanned_clears: u32,
    search_scanned_rewrapped: u32,
    /// Exclusive upper bound of immutable scrollback already scanned, or `None` for a full scan.
    search_scanned_until: Option<i64>,
    /// Cached `blockfmt::Table` layout per `block_id -> (cols, budget, lines)`.
    table_cache: std::sync::Mutex<std::collections::HashMap<u64, (u16, usize, std::sync::Arc<Vec<crate::blockfmt::TLine>>)>>,
    /// Shell integration: OSC 133 markers have been seen in this session.
    pub integration: bool,
    /// When the last OSC 133 marker arrived (to notice nested shells without hooks).
    pub last_mark_at: f64,
    /// The shell's current folder (OSC 7).
    pub cwd: Option<String>,
    /// Which shell TermAI's hooks run in ("bash", "zsh", "fish", "pwsh").
    pub shell: Option<String>,
    pub blocks: Vec<Block>,
    next_block: u64,
    pub selected_block: Option<u64>,
    /// The pinned editor sent a command; it is hidden until the shell starts it.
    pub submitted: Option<f64>,
    /// The next command that starts was run by the AI.
    pub next_is_ai: bool,
    /// True while an AI agent command is actively running in this terminal (even without OSC 133).
    pub ai_running: bool,
    /// Visible rows above the bottom dock (`reserve_bottom`), clamped to `1..=rows`.
    vis_rows: u16,
    /// Rows from here on are hidden while TermAI's hooks are typed in (cleared at the next prompt).
    pub hide_from: Option<(i64, f64)>,
    /// The lowest row of the live screen holding anything (absolute), worked out after
    /// each chunk of output. A program that moves the cursor up to redraw its progress
    /// lines (docker pull, compose up) leaves its rows below the cursor: the running
    /// block still ends there, so the view doesn't jump at every redraw.
    ink_abs: i64,
    /// The width the view wants, waiting to settle before the history is rewrapped
    /// to it (cols, rows, since).
    pending_size: Option<(u16, u16, f64)>,
    /// The grid has had a real size from the view.
    sized: bool,
    /// How many times the history was rewrapped to a new width, and the latest
    /// rewraps (for anchors taken before them).
    rewrapped: u32,
    rewraps: std::collections::VecDeque<Rewrap>,
    /// Pinned input editor and other per-session view state (see termview.rs).
    pub view: crate::termview::ViewState,
}

const TRANSCRIPT_CAP: usize = 400_000;
/// Blocks kept per session.
const BLOCKS_CAP: usize = 500;
/// Output rows saved per finished block (the newest are kept).
const BLOCK_TEXT_ROWS: i64 = 2000;

// Terminal padding and block geometry (px).
const PAD_L: f32 = 22.0;
const PAD_R: f32 = 18.0;
const PAD_T: f32 = 10.0;
const PAD_B: f32 = 8.0;
/// Blocks are full-width sections that share one hairline, so no gap between them.
const BLOCK_GAP: f32 = 0.0;
const BLOCK_PAD_T: f32 = 12.0;
const BLOCK_PAD_B: f32 = 12.0;
const FOOTER_H: f32 = 30.0;
/// Padding above and below a folded block's header row (a compact one-line card).
const FOLD_PAD: f32 = 7.0;
/// Output rows a running folded block keeps under its header (its live tail).
const TAIL_ROWS: i64 = 4;
/// The smallest grid a rect resizes the terminal to (smaller rects keep the last size).
const MIN_COLS: u16 = 20;
const MIN_ROWS: u16 = 3;
/// Seconds a new width must hold before the history is rewrapped to it.
const RESIZE_SETTLE: f64 = 0.12;
/// Maximum number of (newest) search matches kept per terminal.
const SEARCH_MAX_MATCHES: usize = 10_000;
/// Minimum seconds between search rescans while output is streaming with an unchanged query.
const SEARCH_RESCAN_INTERVAL: f64 = 0.15;
/// Rows scanned per bottom-up chunk during search.
const SEARCH_CHUNK_ROWS: i64 = 512;

/// One rewrap of the history to a new width (`Terminal::rewrap`): where each old
/// row's text went.
#[derive(Clone, Debug)]
struct Rewrap {
    /// The old absolute row of `starts[0]`.
    first: i64,
    /// Per old row from `first`: the new row its line starts on, and the row's offset
    /// in that line (in cells).
    starts: Vec<(i64, u32)>,
    /// The new width and the old one.
    cols: i64,
    old_cols: u16,
    /// How far rows after the rewritten ones moved.
    shift: i64,
}

impl Rewrap {
    /// The new place of old cell (`a`, `col`).
    fn cell(&self, a: i64, col: u16) -> (i64, u16) {
        if a < self.first {
            return (a, col);
        }
        match self.starts.get((a - self.first) as usize) {
            Some(&(start, off)) => {
                let o = off as i64 + col as i64;
                (start + o / self.cols, (o % self.cols) as u16)
            }
            None => (a + self.shift, (col as i64).min(self.cols - 1) as u16),
        }
    }
    /// The new row of old row `a`'s first cell.
    fn row(&self, a: i64) -> i64 {
        self.cell(a, 0).0
    }
    /// The last new row old row `a`'s text reaches (what follows the row follows this).
    fn row_last(&self, a: i64) -> i64 {
        if a < self.first {
            return a;
        }
        let wraps_on = self.starts.get((a + 1 - self.first) as usize).is_some_and(|n| n.1 > 0);
        if wraps_on {
            // Its line goes on: the row's own last cell.
            self.cell(a, self.old_cols.saturating_sub(1)).0
        } else {
            // The row ends its line: up to the row before the next line starts.
            self.row(a).max(self.row(a + 1) - 1)
        }
    }
}

/// Writes one row's cells as text with SGR attributes (`pen`: the attributes last
/// written). A row that doesn't wrap loses its trailing blanks; a wrapped one keeps
/// every cell, its line goes on in the next row.
fn encode_row(buf: &mut Vec<u8>, cells: &[vt100::Cell], wrapped: bool, pen: &mut Option<Pen>) {
    let blank = |c: &vt100::Cell| (c.contents().is_empty() || c.contents() == " ") && c.bgcolor() == vt100::Color::Default && !c.inverse() && !c.underline();
    let n = if wrapped { cells.len() } else { cells.iter().rposition(|c| !blank(c)).map(|i| i + 1).unwrap_or(0) };
    for c in &cells[..n] {
        if c.is_wide_continuation() {
            continue;
        }
        let now = pen_of(c);
        if pen.as_ref() != Some(&now) {
            buf.extend_from_slice(&sgr_of(c));
            *pen = Some(now);
        }
        let t = c.contents();
        buf.extend_from_slice(if t.is_empty() { b" " } else { t.as_bytes() });
    }
}

/// A cell's attributes (fg, bg, bold, dim, italic, underline, inverse), to compare.
type Pen = (vt100::Color, vt100::Color, bool, bool, bool, bool, bool);

fn pen_of(c: &vt100::Cell) -> Pen {
    (c.fgcolor(), c.bgcolor(), c.bold(), c.dim(), c.italic(), c.underline(), c.inverse())
}

/// The SGR sequence that sets exactly a cell's attributes.
fn sgr_of(c: &vt100::Cell) -> Vec<u8> {
    let mut s = String::from("\x1b[0");
    for (on, code) in [(c.bold(), "1"), (c.dim(), "2"), (c.italic(), "3"), (c.underline(), "4"), (c.inverse(), "7")] {
        if on {
            s.push(';');
            s.push_str(code);
        }
    }
    for (col, base) in [(c.fgcolor(), 30u8), (c.bgcolor(), 40u8)] {
        match col {
            vt100::Color::Default => {}
            vt100::Color::Idx(i) if i < 8 => s.push_str(&format!(";{}", base + i)),
            vt100::Color::Idx(i) if i < 16 => s.push_str(&format!(";{}", base + 60 + i - 8)),
            vt100::Color::Idx(i) => s.push_str(&format!(";{};5;{i}", base + 8)),
            vt100::Color::Rgb(r, g, b) => s.push_str(&format!(";{};2;{r};{g};{b}", base + 8)),
        }
    }
    s.push('m');
    s.into_bytes()
}

impl Terminal {
    pub fn new(cols: u16, rows: u16, scrollback: usize) -> Self {
        let nz = |v: u16| std::num::NonZeroU16::new(v.max(2)).unwrap();
        Self {
            parser: vt100::Parser::new_with_callbacks(nz(rows), nz(cols), scrollback, Hooks::default()),
            cols,
            rows,
            at: None,
            wheel: 0.0,
            cards: Vec::new(),
            owned: Vec::new(),
            clears: 0,
            transcript: String::new(),
            sel_start: None,
            sel_end: None,
            sel_text: None,
            view_span: None,
            clear_floor: 0,
            has_focus: false,
            last_output: 0.0,
            last_input: 0.0,
            drained: 0,
            exits: 0,
            last_exit: None,
            text_carry: Vec::new(),
            replies: Vec::new(),
            pending_clipboard: None,
            osc8_links: Vec::new(),
            mouse_down: None,
            last_mouse_cell: None,
            shift_selecting: false,
            ime_preedit: String::new(),
            search_open: false,
            search_query: String::new(),
            search_matches: Vec::new(),
            search_spans: Vec::new(),
            search_current: 0,
            search_anchor: None,
            search_focus: false,
            search_dirty: false,
            search_last_scan: -1.0,
            search_scanned_query: String::new(),
            search_scanned_alt: false,
            search_scanned_cols: 0,
            search_scanned_clears: 0,
            search_scanned_rewrapped: 0,
            search_scanned_until: None,
            table_cache: std::sync::Mutex::new(std::collections::HashMap::new()),
            integration: false,
            last_mark_at: 0.0,
            cwd: None,
            shell: None,
            blocks: Vec::new(),
            next_block: 1,
            selected_block: None,
            submitted: None,
            next_is_ai: false,
            ai_running: false,
            vis_rows: rows.max(1),
            hide_from: None,
            ink_abs: 0,
            pending_size: None,
            sized: false,
            rewrapped: 0,
            rewraps: Default::default(),
            view: Default::default(),
        }
    }

    /// Updates the theme foreground/background colors reported to OSC 10 / OSC 11 queries.
    pub fn set_theme_colors(&mut self, fg: Color32, bg: Color32) {
        let cb = self.parser.callbacks_mut();
        cb.theme_fg = fg;
        cb.theme_bg = bg;
    }

    /// Whether the running program has enabled xterm mouse protocol reporting.
    pub fn mouse_reporting(&self) -> bool {
        self.parser.screen().mouse_protocol_mode() != vt100::MouseProtocolMode::None
    }

    /// Opens the terminal output / scrollback search bar (prefilling with any short
    /// single-line selection).
    pub fn open_search(&mut self) {
        self.search_open = true;
        self.search_focus = true;
        if let Some(sel) = self.selection_text() {
            let trimmed = sel.trim();
            if !trimmed.is_empty() && !trimmed.contains('\n') && trimmed.len() <= 80 {
                self.search_query = trimmed.to_string();
            }
        }
        self.search_anchor = None;
        self.search_scanned_until = None;
        self.search_dirty = true;
        self.update_search();
        if !self.search_matches.is_empty() {
            self.scroll_to_match(self.search_current);
        }
    }

    /// Closes the terminal search bar and clears highlighted matches.
    pub fn close_search(&mut self) {
        self.search_open = false;
        self.search_focus = false;
        self.search_matches.clear();
        self.search_spans.clear();
        self.search_current = 0;
        self.search_anchor = None;
        self.search_dirty = false;
        self.search_scanned_until = None;
    }

    /// Jumps to the next (newer) search match, wrapping around.
    pub fn search_next(&mut self) {
        if self.search_dirty {
            self.update_search();
        }
        if self.search_matches.is_empty() {
            return;
        }
        self.search_current = (self.search_current + 1) % self.search_matches.len();
        let m = self.search_matches[self.search_current];
        self.search_anchor = Some((m.0, m.1));
        self.scroll_to_match(self.search_current);
    }

    /// Jumps to the previous (older) search match, wrapping around.
    pub fn search_prev(&mut self) {
        if self.search_dirty {
            self.update_search();
        }
        if self.search_matches.is_empty() {
            return;
        }
        let n = self.search_matches.len();
        self.search_current = (self.search_current + n - 1) % n;
        let m = self.search_matches[self.search_current];
        self.search_anchor = Some((m.0, m.1));
        self.scroll_to_match(self.search_current);
    }

    /// Recomputes `search_matches` across scrollback and live rows (case-insensitive).
    pub fn update_search(&mut self) {
        self.update_search_at(self.last_output);
    }

    /// Recomputes `search_matches` at timestamp `now`, incrementally scanning only
    /// newly scrolled / live rows when possible, joining soft-wrapped runs, stripping
    /// hidden shell-integration markers, and retaining the newest `SEARCH_MAX_MATCHES`.
    fn update_search_at(&mut self, now: f64) {
        self.search_dirty = false;
        self.search_last_scan = now;
        if self.search_query.is_empty() {
            self.search_matches.clear();
            self.search_spans.clear();
            self.search_current = 0;
            self.search_anchor = None;
            self.search_scanned_query.clear();
            self.search_scanned_until = None;
            return;
        }
        let needle = self.search_query.to_lowercase();
        let alt = self.parser.screen().alternate_screen();
        let cols = self.cols;
        let query_same = self.search_scanned_query == needle && self.search_scanned_alt == alt;
        let prev_anchor = if query_same {
            self.search_matches
                .get(self.search_current)
                .map(|&(a, c, _)| (a, c))
                .or(self.search_anchor)
        } else {
            None
        };

        if alt {
            let top = self.base_abs();
            let screen = self.parser.screen();
            let rows: Vec<(i64, String, bool)> = screen
                .rows(0, cols)
                .enumerate()
                .map(|(r, line)| (top + r as i64, line, screen.row_wrapped(r as u16)))
                .collect();
            let mut collected: Vec<Vec<(i64, u16, u16)>> = Vec::new();
            collect_runs_newest_first(&rows, &needle, cols, SEARCH_MAX_MATCHES, &mut collected);
            collected.reverse();
            self.search_matches.clear();
            self.search_spans.clear();
            push_search_matches(&mut self.search_matches, &mut self.search_spans, collected);
            self.search_scanned_query = needle;
            self.search_scanned_alt = true;
            self.search_scanned_cols = cols;
            self.search_scanned_clears = self.clears;
            self.search_scanned_rewrapped = self.rewrapped;
            self.search_scanned_until = None;
        } else {
            let ev = self.parser.callbacks().evicted;
            let base = self.base_abs();
            let end = self.end_abs();
            // Stable boundary: start of the wrapped run containing `base` (rows at or
            // below `base` are on the live screen and can be rewritten in place).
            let mut stable_end = base.max(ev);
            let mut walked = 0usize;
            while stable_end > ev && walked < 64 && self.abs_row_wrapped(stable_end - 1) {
                stable_end -= 1;
                walked += 1;
            }
            let can_incremental = !self.search_scanned_alt
                && self.search_scanned_query == needle
                && self.search_scanned_cols == cols
                && self.search_scanned_clears == self.clears
                && self.search_scanned_rewrapped == self.rewrapped;

            if let Some(prev_stable) = self.search_scanned_until.filter(|_| can_incremental) {
                // 1. Drop matches whose starting row was evicted from scrollback.
                let ev_drop = self.search_matches.partition_point(|m| m.0 < ev);
                if ev_drop > 0 {
                    self.search_matches.drain(..ev_drop);
                    self.search_spans.retain_mut(|s| {
                        if s.3 < ev_drop {
                            false
                        } else {
                            s.3 -= ev_drop;
                            true
                        }
                    });
                }
                // 2. Drop matches in the mutable tail (`>= rescan_from`) and scan only that tail.
                let rescan_from = prev_stable.max(ev);
                let tail_start = self.search_matches.partition_point(|m| m.0 < rescan_from);
                if tail_start < self.search_matches.len() {
                    self.search_matches.truncate(tail_start);
                    self.search_spans.retain(|s| s.3 < tail_start);
                }
                let mut collected = self.scan_search_range(rescan_from, end, &needle, SEARCH_MAX_MATCHES);
                collected.reverse();
                push_search_matches(&mut self.search_matches, &mut self.search_spans, collected);
                if self.search_matches.len() > SEARCH_MAX_MATCHES {
                    let drop_n = self.search_matches.len() - SEARCH_MAX_MATCHES;
                    self.search_matches.drain(..drop_n);
                    self.search_spans.retain_mut(|s| {
                        if s.3 < drop_n {
                            false
                        } else {
                            s.3 -= drop_n;
                            true
                        }
                    });
                }
            } else {
                let mut collected = self.scan_search_range(ev, end, &needle, SEARCH_MAX_MATCHES);
                collected.reverse();
                self.search_matches.clear();
                self.search_spans.clear();
                push_search_matches(&mut self.search_matches, &mut self.search_spans, collected);
            }
            self.search_scanned_query = needle;
            self.search_scanned_alt = false;
            self.search_scanned_cols = cols;
            self.search_scanned_clears = self.clears;
            self.search_scanned_rewrapped = self.rewrapped;
            self.search_scanned_until = Some(stable_end);
        }

        if self.search_matches.is_empty() {
            self.search_current = 0;
            self.search_anchor = None;
        } else if let Some(anchor) = prev_anchor {
            let idx = self.search_matches.partition_point(|&(a, c, _)| (a, c) < anchor);
            self.search_current = idx.min(self.search_matches.len() - 1);
            let m = self.search_matches[self.search_current];
            self.search_anchor = Some((m.0, m.1));
        } else {
            self.search_current = self.search_matches.len() - 1;
            let m = self.search_matches[self.search_current];
            self.search_anchor = Some((m.0, m.1));
        }
    }

    /// Returns whether absolute row `abs` is soft-wrapped onto `abs + 1`.
    fn abs_row_wrapped(&mut self, abs: i64) -> bool {
        if self.parser.screen().alternate_screen() {
            return false;
        }
        let ev = self.parser.callbacks().evicted;
        let len = self.parser.screen().scrollback_len() as i64;
        let rows = self.rows as i64;
        if abs < ev || abs >= ev + len + rows {
            return false;
        }
        let idx = abs - ev;
        let keep = self.parser.screen().scrollback();
        let offset = if idx < len { (len - idx) as usize } else { 0 };
        self.parser.screen_mut().set_scrollback(offset);
        let top_idx = len - self.parser.screen().scrollback() as i64;
        let r = idx - top_idx;
        let wrapped = if (0..rows).contains(&r) {
            self.parser.screen().row_wrapped(r as u16)
        } else {
            false
        };
        self.parser.screen_mut().set_scrollback(keep);
        wrapped
    }

    /// Scans `scan_from..=scan_to` newest-first in chunks, returning up to `cap`
    /// logical matches in newest-first order (each match is a non-empty list of
    /// `(abs_row, col_start, col_end)` spans in ascending row order).
    fn scan_search_range(&mut self, scan_from: i64, scan_to: i64, needle: &str, cap: usize) -> Vec<Vec<(i64, u16, u16)>> {
        let mut collected = Vec::new();
        if scan_to < scan_from || cap == 0 {
            return collected;
        }
        let cols = self.cols;
        let mut chunk_end = scan_to;
        while chunk_end >= scan_from && collected.len() < cap {
            let mut chunk_start = (chunk_end - SEARCH_CHUNK_ROWS + 1).max(scan_from);
            let mut walked = 0usize;
            while chunk_start > scan_from && walked < 64 && self.abs_row_wrapped(chunk_start - 1) {
                chunk_start -= 1;
                walked += 1;
            }
            let raw_rows = self.abs_rows(chunk_start, chunk_end);
            if !raw_rows.is_empty() {
                let rows: Vec<(i64, String, bool)> = raw_rows
                    .into_iter()
                    .enumerate()
                    .map(|(i, (line, wrapped))| (chunk_start + i as i64, line, wrapped))
                    .collect();
                collect_runs_newest_first(&rows, needle, cols, cap, &mut collected);
            }
            if chunk_start <= scan_from {
                break;
            }
            chunk_end = chunk_start - 1;
        }
        collected
    }

    fn scroll_to_match(&mut self, idx: usize) {
        let Some(&(abs_row, _, _)) = self.search_matches.get(idx) else { return };
        if self.parser.screen().alternate_screen() {
            return;
        }
        let cursor = self.end_abs();
        let folds = self.folds(cursor);
        if let Some(f) = fold_at(&folds, abs_row) {
            let bi = folds[f].block;
            if let Some(b) = self.blocks.get_mut(bi) {
                b.collapsed = Some(false);
            }
        }
        let folds = self.folds(cursor);
        let placed = self.placed(&folds, cursor);
        let half = (self.rows as i32 / 2).max(1);
        let bottom = step_pos(&folds, &placed, (abs_row, Some(0)), -half);
        self.set_pos(bottom, &folds, &placed);
    }

    /// Rows ever dropped + rows in the scrollback (the absolute number of screen row 0).
    fn base_abs(&self) -> i64 {
        self.parser.callbacks().evicted + self.parser.screen().scrollback_len() as i64
    }

    /// Absolute row of the cursor.
    pub fn cursor_abs(&self) -> i64 {
        self.base_abs() + self.parser.screen().cursor_position().0 as i64
    }

    /// Where the live output ends: the cursor's row, or a row below it that still holds
    /// text (a program redrawing the lines above, see `ink_abs`).
    pub fn end_abs(&self) -> i64 {
        let cursor = self.cursor_abs();
        if self.parser.screen().alternate_screen() {
            return cursor;
        }
        cursor.max(self.ink_abs.min(self.base_abs() + self.rows as i64 - 1))
    }

    /// Finds the lowest screen row below the cursor that holds anything.
    fn update_ink(&mut self) {
        let screen = self.parser.screen();
        if screen.alternate_screen() {
            return;
        }
        let (cr, _) = screen.cursor_position();
        let base = self.base_abs();
        let cols = self.cols;
        let mut ink = base + cr as i64;
        for r in (cr + 1..self.rows).rev() {
            let blank = (0..cols).all(|c| screen.cell(r, c).is_none_or(|x| {
                let t = x.contents();
                (t.is_empty() || t == " ") && x.bgcolor() == vt100::Color::Default && !x.inverse()
            }));
            if !blank {
                ink = base + r as i64;
                break;
            }
        }
        // While a program redraws above its last line, the blank row under that line
        // (where the cursor stood before it went up) stays part of the output.
        if ink > base + cr as i64 && self.ink_abs == ink + 1 {
            ink += 1;
        }
        self.ink_abs = ink;
    }

    fn is_ai_running(&self) -> bool {
        self.ai_running || self.blocks.last().is_some_and(|b| b.ai && !b.finished && b.output.is_some())
    }

    /// Lowest non-blank row on the visible screen (absolute), if any.
    fn last_used_screen_row(&self) -> Option<i64> {
        let screen = self.parser.screen();
        let base = self.base_abs();
        let cols = self.cols;
        for r in (0..self.rows).rev() {
            let blank = (0..cols).all(|c| {
                screen.cell(r, c).is_none_or(|x| {
                    let t = x.contents();
                    (t.is_empty() || t == " ") && x.bgcolor() == vt100::Color::Default && !x.inverse()
                })
            });
            if !blank {
                return Some(base + r as i64);
            }
        }
        None
    }

    fn handle_clear_seq(&mut self, seq: &[u8]) {
        if self.parser.screen().alternate_screen() {
            self.parser.process(seq);
            return;
        }
        if seq == b"\x1b[3J" {
            // An AI command running `clear` (which emits CSI 3 J on Linux) must not wipe
            // the user's scrollback history and drop all earlier AI cards from the timeline.
            if self.is_ai_running() {
                return;
            }
            let len0 = self.parser.screen().scrollback_len() as i64;
            let ev0 = self.parser.callbacks().evicted;
            self.parser.process(seq);
            let len1 = self.parser.screen().scrollback_len() as i64;
            let dropped = (len0 - len1).max(0);
            let already = self.parser.callbacks().evicted - ev0;
            if dropped > already {
                self.parser.callbacks_mut().evicted += dropped - already;
            }
            self.search_scanned_until = None;
            return;
        }
        if self.is_ai_running() {
            // Push existing on-screen rows into scrollback before clearing so earlier blocks
            // and AI cards keep their exact absolute row positions instead of vanishing or
            // being overwritten by subsequent command output.
            let top = self.base_abs();
            let (cr, cc) = self.parser.screen().cursor_position();
            let card_last = self.cards.iter().filter_map(|c| self.anchor_row(c.anchor, self.end_abs())).filter(|&r| r >= top).max();
            let last_used = self.last_used_screen_row().into_iter().chain(card_last).max();
            if let Some(last) = last_used {
                let push = (last - top + 1).clamp(0, self.rows as i64) as usize;
                if push > 0 && self.rows > 0 {
                    let bottom_cmd = format!("\x1b[{};1H", self.rows);
                    self.parser.process(bottom_cmd.as_bytes());
                    let nl = vec![b'\n'; push];
                    self.parser.process(&nl);
                    let restore_cmd = format!("\x1b[{};{}H", cr as usize + 1, cc as usize + 1);
                    self.parser.process(restore_cmd.as_bytes());
                }
            }
            self.parser.process(seq);
            self.search_scanned_until = None;
            return;
        }
        self.parser.process(seq);
        let top = self.base_abs();
        let cursor = self.cursor_abs();
        // Keep finished blocks above the cleared screen, plus any command currently running
        // so output printed after `clear; …` still lands inside its block.
        self.blocks.retain(|b| b.prompt_abs < top || (!b.finished && b.output.is_some()));
        for b in &mut self.blocks {
            if !b.finished && b.output.is_some() && b.prompt_abs >= top {
                let start = cursor.min(b.prompt_abs);
                b.prompt_abs = start;
                if let Some((r, _)) = b.input {
                    if r > start {
                        b.input = Some((start, 0));
                    }
                }
                if let Some((r, _)) = b.output {
                    if r > start {
                        b.output = Some((start, 0));
                    }
                }
            }
        }
        self.osc8_links.retain(|l| l.end_abs < top);
        self.clear_floor = top;
        self.clears += 1;
        self.search_scanned_until = None;
    }

    pub fn feed(&mut self, bytes: &[u8], now: f64) {
        // A clear may be suppressed or preceded by synthetic cursor moves. Never send
        // part of it to vt100. `incomplete_tail` already saves these prefixes for the
        // transcript; all other carried bytes have already gone through vt100.
        let mut data = std::mem::take(&mut self.text_carry);
        let parser_start = data.len() - trailing_clear_prefix(&data).len();
        data.extend_from_slice(bytes);
        let mut rest = &data[parser_start..];
        while let Some(p) = find_clear(rest) {
            let (head, tail) = rest.split_at(p);
            self.parser.process(head);
            // OSC 133 may have started or finished a command in this same read.
            // Capture its text and ownership before clearing the screen.
            self.apply_marks(now);
            self.handle_clear_seq(&tail[..4]);
            rest = &tail[4..];
        }
        let pending = trailing_clear_prefix(rest).len();
        self.parser.process(&rest[..rest.len() - pending]);
        // Drain in-stream terminal replies, OSC 52 clipboard writes, and OSC 8 hyperlinks.
        {
            let cb = self.parser.callbacks_mut();
            if !cb.replies.is_empty() {
                self.replies.append(&mut cb.replies);
            }
            if let Some(clip) = cb.pending_clipboard.take() {
                self.pending_clipboard = Some(clip);
            }
            if !cb.links.is_empty() {
                self.osc8_links.append(&mut cb.links);
            }
        }
        self.apply_marks(now);
        let keep = incomplete_tail(&data);
        self.text_carry = data.split_off(data.len() - keep);
        self.transcript.push_str(&strip_ansi(&data));
        if self.transcript.len() > TRANSCRIPT_CAP {
            let mut cut = self.transcript.len() - TRANSCRIPT_CAP / 2;
            while !self.transcript.is_char_boundary(cut) {
                cut += 1;
            }
            self.transcript.drain(..cut);
            self.drained += cut;
        }
        // Reading back in the history, the view stays on the same (absolute) lines
        // while output arrives; full-screen programs have no history to read.
        if self.parser.screen().alternate_screen() {
            self.to_live();
        }
        self.update_ink();
        // Forget blocks and links whose rows are gone.
        let first = self.parser.callbacks().evicted;
        let cursor = self.end_abs();
        let before_blocks = self.blocks.len();
        self.blocks.retain(|b| b.own_last(cursor) >= first);
        if self.blocks.len() > BLOCKS_CAP {
            let n = self.blocks.len() - BLOCKS_CAP;
            self.blocks.drain(..n);
        }
        if self.blocks.len() != before_blocks {
            if let Ok(mut cache) = self.table_cache.lock() {
                cache.retain(|id, _| self.blocks.iter().any(|b| b.id == *id));
            }
        }
        self.osc8_links.retain(|l| l.end_abs >= first);
        if self.osc8_links.len() > OSC8_LINKS_CAP {
            let drop_n = self.osc8_links.len() - OSC8_LINKS_CAP;
            self.osc8_links.drain(..drop_n);
        }
        if self.search_open && !bytes.is_empty() {
            self.search_dirty = true;
        }
        self.last_output = now;
    }

    /// Turns the markers the parser saw into blocks.
    fn apply_marks(&mut self, now: f64) {
        let marks = std::mem::take(&mut self.parser.callbacks_mut().marks);
        for m in marks {
            if m.alt && !matches!(m.kind, MarkKind::AgentExit(_)) {
                continue;
            }
            match m.kind {
                MarkKind::PromptStart => {
                    self.integration = true;
                    self.hide_from = None;
                    self.last_mark_at = now;
                    self.submitted = None;
                    if let Some(b) = self.blocks.last_mut() {
                        if b.running() {
                            // No 133;D (a nested shell or a shell without the D hook).
                            b.finished = true;
                            b.end = Some((m.abs, m.col));
                            b.finished_at = Some(now);
                            let id = b.id;
                            self.save_output(id);
                        }
                    }
                    // The prompt drawn again (readline redraws it on a resize): still the
                    // same block, so what already points at it (the AI's command card,
                    // start_step) keeps finding it.
                    let id = match self.blocks.pop_if(|b| b.output.is_none()) {
                        Some(b) => b.id,
                        None => {
                            self.next_block += 1;
                            self.next_block - 1
                        }
                    };
                    self.blocks.push(Block::new(id, m.abs, self.cwd.clone()));
                }
                MarkKind::InputStart => {
                    self.integration = true;
                    self.last_mark_at = now;
                    if let Some(b) = self.blocks.last_mut().filter(|b| b.output.is_none()) {
                        b.input = Some((m.abs, m.col));
                    }
                }
                MarkKind::OutputStart => {
                    self.last_mark_at = now;
                    self.submitted = None;
                    let Some(input) = self.blocks.last().filter(|b| b.output.is_none()).and_then(|b| b.input) else { continue };
                    let command = self.text_between(input, (m.abs, m.col));
                    let ai = std::mem::take(&mut self.next_is_ai) || HIDDEN.iter().any(|h| command.contains(h.trim_start_matches("; ")));
                    let b = self.blocks.last_mut().unwrap();
                    b.command = without_markers(&command).trim().to_string();
                    b.output = Some((m.abs, m.col));
                    b.started_at = Some(now);
                    b.wall_start = Some(std::time::SystemTime::now());
                    b.ai = ai;
                }
                MarkKind::Finished(code) => {
                    self.last_mark_at = now;
                    self.exits += 1;
                    self.last_exit = code;
                    let Some(b) = self.blocks.last() else { continue };
                    if b.finished {
                        continue;
                    }
                    if b.output.is_none() {
                        // D without C (e.g. PowerShell without PSReadLine): the command is the input row.
                        let Some(input) = b.input else { continue };
                        let cmd = self.text_between(input, (input.0 + 1, 0));
                        let ai = std::mem::take(&mut self.next_is_ai) || HIDDEN.iter().any(|h| cmd.contains(h.trim_start_matches("; ")));
                        let b = self.blocks.last_mut().unwrap();
                        b.command = without_markers(&cmd).trim().to_string();
                        b.output = Some((input.0 + 1, 0));
                        // Still the AI's when it came without a C (older hooks, other shells).
                        b.ai = ai;
                    }
                    let b = self.blocks.last_mut().unwrap();
                    if b.command.is_empty() {
                        // Empty Enter / Ctrl+C at the prompt: not a block.
                        self.blocks.pop();
                        continue;
                    }
                    b.finished = true;
                    b.exit = code;
                    b.end = Some((m.abs, m.col));
                    b.finished_at = Some(now);
                    let id = b.id;
                    self.save_output(id);
                }
                MarkKind::Cwd(p) => {
                    if let Some(b) = self.blocks.last_mut().filter(|b| b.output.is_none()) {
                        b.cwd = Some(p.clone());
                    }
                    self.cwd = Some(p);
                }
                MarkKind::AgentExit(code) => {
                    self.exits += 1;
                    self.last_exit = code;
                }
                MarkKind::Shell(name) => self.shell = Some(name),
            }
        }
    }

    /// Keeps a finished block's output as plain text (rows can scroll away later).
    fn save_output(&mut self, id: u64) {
        let Some(b) = self.blocks.iter().find(|b| b.id == id) else { return };
        let (Some((from, oc)), Some((er, ec))) = (b.output, b.end) else { return };
        let command = b.command.clone();
        let to = if ec == 0 { er - 1 } else { er };
        // Table commands (docker ps, …): their own text from the first full output row.
        let first = if oc == 0 { from } else { from + 1 };
        let from = from.max(to - BLOCK_TEXT_ROWS);
        let text = if to >= from { self.abs_text(from, to) } else { String::new() };
        let table = (to >= first && to - first < 600 && crate::blockfmt::is_table_command(&command))
            .then(|| self.abs_text(first, to))
            .and_then(|t| crate::blockfmt::parse(&command, &without_markers(&t)))
            .map(std::sync::Arc::new);
        if let Some(b) = self.blocks.iter_mut().find(|b| b.id == id) {
            let t = without_markers(text.trim_end());
            b.output_text_lines = if t.trim().is_empty() { 0 } else { t.lines().count() };
            b.output_text = Some(t);
            b.table = table;
            b.table_first = first;
        }
    }

    /// Block `i`'s output laid out as its table for this width: the row the table
    /// starts on, its lines and the block's last row. None when the block shows its
    /// own text (no table, raw, folded, drawn by an AI card, or too few rows).
    fn table_layout(&self, i: usize, end_abs: i64) -> Option<(i64, std::sync::Arc<Vec<crate::blockfmt::TLine>>, i64)> {
        let b = &self.blocks[i];
        let t = b.table.as_ref().filter(|_| !b.raw && b.finished && !b.is_collapsed() && !self.owned.contains(&b.id))?;
        let first = b.table_first + t.lead as i64;
        let mut last = b.own_last(end_abs);
        if let Some(n) = self.blocks.get(i + 1) {
            last = last.min(n.prompt_abs - 1);
        }
        if last < first {
            return None;
        }
        let budget = (last - first + 1) as usize;
        if let Ok(cache) = self.table_cache.lock() {
            if let Some((c, bg, lines)) = cache.get(&b.id) {
                if *c == self.cols && *bg == budget {
                    return (!lines.is_empty()).then(|| (first, std::sync::Arc::clone(lines), last));
                }
            }
        }
        let lines = std::sync::Arc::new(t.layout(self.cols as usize, budget));
        if let Ok(mut cache) = self.table_cache.lock() {
            cache.insert(b.id, (self.cols, budget, std::sync::Arc::clone(&lines)));
        }
        (!lines.is_empty()).then_some((first, lines, last))
    }

    /// Plain text of absolute rows `from..=to` (wrapped rows joined).
    pub fn abs_text(&mut self, from: i64, to: i64) -> String {
        let rows = self.abs_rows(from, to);
        let mut out = String::new();
        for (line, wrapped) in rows {
            out.push_str(line.trim_end_matches(|c| c == ' ' && !wrapped));
            if !wrapped {
                out.push('\n');
            }
        }
        out
    }

    /// (text, wrapped) for absolute rows `from..=to`.
    fn abs_rows(&mut self, from: i64, to: i64) -> Vec<(String, bool)> {
        if self.parser.screen().alternate_screen() {
            return vec![];
        }
        let ev = self.parser.callbacks().evicted;
        let len = self.parser.screen().scrollback_len() as i64;
        let rows = self.rows as i64;
        let cols = self.cols;
        let first = from.max(ev);
        let last = to.min(ev + len + rows - 1);
        let keep = self.parser.screen().scrollback();
        let mut out = vec![];
        let mut a = first;
        while a <= last {
            let idx = a - ev;
            let offset = if idx < len { (len - idx) as usize } else { 0 };
            self.parser.screen_mut().set_scrollback(offset);
            let top_idx = len - self.parser.screen().scrollback() as i64;
            let screen = self.parser.screen();
            let mut progressed = false;
            for (r, line) in screen.rows(0, cols).enumerate() {
                let ai = ev + top_idx + r as i64;
                if ai < a {
                    continue;
                }
                if ai > last {
                    break;
                }
                out.push((line, screen.row_wrapped(r as u16)));
                a = ai + 1;
                progressed = true;
            }
            if !progressed {
                break;
            }
        }
        self.parser.screen_mut().set_scrollback(keep);
        out
    }

    /// Text from (row, col) up to (row, col), both absolute.
    fn text_between(&mut self, a: (i64, u16), b: (i64, u16)) -> String {
        let last = if b.1 == 0 { b.0 - 1 } else { b.0 };
        if last < a.0 {
            return String::new();
        }
        let rows = self.abs_rows(a.0, last);
        let mut out = String::new();
        let n = rows.len();
        for (i, (line, wrapped)) in rows.into_iter().enumerate() {
            let chars: Vec<char> = line.chars().collect();
            let start = if i == 0 { (a.1 as usize).min(chars.len()) } else { 0 };
            let end = if i + 1 == n && b.0 == a.0 + i as i64 && b.1 > 0 { (b.1 as usize).min(chars.len()) } else { chars.len() };
            let piece: String = chars[start..end.max(start)].iter().collect();
            out.push_str(&piece);
            if !wrapped && i + 1 < n {
                out.push('\n');
            }
        }
        out.trim_end().to_string()
    }

    /// The block's output (saved text when finished, read from the screen while running).
    pub fn block_output(&mut self, id: u64) -> String {
        let Some(b) = self.blocks.iter().find(|b| b.id == id).cloned() else { return String::new() };
        if let Some(t) = b.output_text {
            return t;
        }
        let Some((from, _)) = b.output else { return String::new() };
        let to = b.own_last(self.end_abs());
        without_markers(self.abs_text(from.max(to - BLOCK_TEXT_ROWS), to).trim_end())
    }

    /// A block as the AI should see it: command, exit code, folder and (trimmed) output.
    pub fn block_context(&mut self, id: u64, max_chars: usize) -> String {
        let Some(b) = self.blocks.iter().find(|b| b.id == id).cloned() else { return String::new() };
        let out = self.block_output(id);
        let status = match (b.finished, b.exit) {
            (false, _) => "still running".to_string(),
            (true, Some(c)) => format!("exit code {c}"),
            (true, None) => "finished".to_string(),
        };
        let cwd = b.cwd.as_deref().map(|c| format!(", in {c}")).unwrap_or_default();
        let body = tail_chars(&out, max_chars.saturating_sub(b.command.len() + 60));
        format!("$ {}\n({status}{cwd})\n{body}", b.command)
    }

    /// Whether the shell is at its prompt waiting for a command (needs shell integration).
    pub fn at_prompt(&self) -> bool {
        if !self.integration || self.parser.screen().alternate_screen() {
            return false;
        }
        if self.submitted.is_some() {
            return false;
        }
        match self.blocks.last() {
            Some(b) => b.output.is_none() && b.input.map(|(r, _)| self.cursor_abs() >= r).unwrap_or(false),
            None => false,
        }
    }

    /// The block that is currently running, if any.
    pub fn running_block(&self) -> Option<&Block> {
        self.blocks.last().filter(|b| b.running())
    }

    /// Position in the whole transcript (survives trimming).
    pub fn mark(&self) -> usize {
        self.drained + self.transcript.len()
    }

    /// Everything printed since `mark`.
    pub fn since(&self, mark: usize) -> &str {
        let mut i = mark.saturating_sub(self.drained).min(self.transcript.len());
        while !self.transcript.is_char_boundary(i) {
            i += 1;
        }
        &self.transcript[i..]
    }

    /// The last `n` lines the person can see (or saw), as plain text.
    /// Scans backwards from the end of `transcript` to avoid allocating a Vec over all lines.
    pub fn recent_text(&self, n: usize) -> String {
        if n == 0 || self.transcript.is_empty() {
            return String::new();
        }
        let s = self.transcript.strip_suffix('\n').unwrap_or(&self.transcript);
        let s = s.strip_suffix('\r').unwrap_or(s);
        let bytes = s.as_bytes();
        let mut seen = 0usize;
        let mut start = 0usize;
        let mut i = bytes.len();
        while i > 0 {
            i -= 1;
            if bytes[i] == b'\n' {
                seen += 1;
                if seen == n {
                    start = i + 1;
                    break;
                }
            }
        }
        let slice = &s[start..];
        if slice.contains('\r') {
            without_markers(&slice.replace("\r\n", "\n"))
        } else {
            without_markers(slice)
        }
    }

    /// What the AI gets of the session. With shell integration it is the last
    /// commands as blocks (command, exit code, folder, trimmed output) plus the
    /// bottom of the screen; otherwise the last `lines` lines of output. The newest
    /// `max_chars` characters are kept.
    pub fn context_text(&self, lines: usize, max_chars: usize) -> String {
        if lines == 0 {
            return String::new();
        }
        let done: Vec<&Block> = self.blocks.iter().filter(|b| b.finished && b.output_text.is_some()).collect();
        if self.integration && !self.parser.screen().alternate_screen() && !done.is_empty() {
            let mut parts = vec![];
            let per = (max_chars / 6).max(600);
            for b in done.iter().rev().take(8).rev() {
                let status = b.exit.map(|c| format!("exit code {c}")).unwrap_or_else(|| "finished".into());
                let cwd = b.cwd.as_deref().map(|c| format!(", in {c}")).unwrap_or_default();
                parts.push(format!("$ {}\n({status}{cwd})\n{}", b.command, tail_chars(b.output_text.as_deref().unwrap_or(""), per)));
            }
            let screen = self.recent_text(lines.min(15));
            let text = format!("Recent commands (oldest first):\n\n{}\n\nThe terminal now shows:\n{}", parts.join("\n\n"), screen);
            return tail_chars(&text, max_chars);
        }
        let text = self.recent_text(lines);
        tail_chars(&text, max_chars)
    }

    /// Everything printed since `mark`, without TermAI's markers, newest `max_chars` kept.
    pub fn context_since(&self, mark: usize, max_chars: usize) -> String {
        tail_chars(&without_markers(self.since(mark)), max_chars)
    }

    /// The selected text (TermAI's markers removed); None when nothing is selected.
    pub fn selection_text(&self) -> Option<String> {
        self.sel_text.clone()
    }

    /// Selects everything drawn last frame.
    pub fn select_all(&mut self) {
        let (a, b) = self.view_span.unwrap_or_else(|| {
            let top = self.base_abs() - self.parser.screen().scrollback() as i64;
            (top, top + self.rows as i64 - 1)
        });
        self.sel_start = Some((a, 0));
        self.sel_end = Some((b, self.cols.saturating_sub(1)));
        self.update_selection_text();
    }

    pub fn clear_selection(&mut self) {
        self.sel_start = None;
        self.sel_end = None;
        self.sel_text = None;
    }

    /// Works out the selected text: rows as the shell printed them, a folded
    /// block as its command line (its hidden output is left out).
    fn update_selection_text(&mut self) {
        self.sel_text = self.read_selection().filter(|t| !t.trim().is_empty());
    }

    fn read_selection(&mut self) -> Option<String> {
        let ((sa, sc), (ea, ec)) = self.selection_range()?;
        if self.parser.screen().alternate_screen() {
            // Full-screen programs: no history, the rows are the screen's.
            let top = self.base_abs() - self.parser.screen().scrollback() as i64;
            let max = self.rows as i64 - 1;
            let r0 = (sa - top).clamp(0, max) as u16;
            let r1 = (ea - top).clamp(0, max) as u16;
            return Some(without_markers(&self.parser.screen().contents_between(r0, sc, r1, ec + 1)));
        }
        let folds = self.folds(self.end_abs());
        let mut parts: Vec<String> = vec![];
        let mut a = sa;
        while a <= ea {
            if let Some(f) = fold_at(&folds, a) {
                parts.push(self.blocks[folds[f].block].command.clone());
                a = folds[f].to + 1;
                continue;
            }
            // A run of plain rows up to the next folded block or the end.
            let mut z = a;
            while z < ea && fold_at(&folds, z + 1).is_none() {
                z += 1;
            }
            let from = (a, if a == sa { sc } else { 0 });
            let to = if z == ea { (ea, ec.saturating_add(1)) } else { (z + 1, 0) };
            parts.push(self.text_between(from, to));
            a = z + 1;
        }
        Some(without_markers(&parts.join("\n")))
    }

    /// Selection as (start, end) ordered, in (absolute row, column).
    fn selection_range(&self) -> Option<((i64, u16), (i64, u16))> {
        let (a, b) = (self.sel_start?, self.sel_end?);
        if a == b {
            return None;
        }
        Some(if a <= b { (a, b) } else { (b, a) })
    }

    // ---- Folded (collapsed) blocks.

    /// Folds or unfolds a block (it stays as the person left it).
    pub fn set_block_collapsed(&mut self, id: u64, collapsed: bool) {
        if let Some(b) = self.blocks.iter_mut().find(|b| b.id == id) {
            b.collapsed = Some(collapsed);
        }
    }

    /// Unfolds a block, selects it and scrolls it into view (the AI panel's
    /// steps jump to the block their command ran in).
    pub fn reveal_block(&mut self, id: u64) {
        let Some(i) = self.blocks.iter().position(|b| b.id == id) else { return };
        self.blocks[i].collapsed = Some(false);
        self.selected_block = Some(id);
        if self.parser.screen().alternate_screen() {
            return;
        }
        let ev = self.parser.callbacks().evicted;
        let page = self.page_rows() as i64;
        let cursor = self.end_abs();
        let folds = self.folds(cursor);
        let placed = self.placed(&folds, cursor);
        // The block's first row (and the one above it) a third of the way down the view.
        let start = (self.blocks[i].prompt_abs - 1).max(ev);
        let bottom = step_pos(&folds, &placed, (start, Some(0)), -((page * 2 / 3).max(1) as i32));
        self.set_pos(bottom, &folds, &placed);
    }

    /// Scrolls the timeline by `n` lines (towards older ones when positive).
    pub fn scroll_lines(&mut self, n: i32) {
        if self.parser.screen().alternate_screen() || n == 0 {
            return;
        }
        let cursor = self.end_abs();
        let folds = self.folds(cursor);
        let placed = self.placed(&folds, cursor);
        let from = self.bottom_pos(&placed, cursor);
        self.set_pos(step_pos(&folds, &placed, from, n), &folds, &placed);
    }

    /// Back to the live end of the timeline.
    fn to_live(&mut self) {
        self.at = None;
        self.parser.screen_mut().set_scrollback(0);
    }

    /// Whether the view is scrolled back from the live end.
    pub fn scrolled(&self) -> bool {
        self.at.is_some()
    }

    /// The row the live view ends on: the cursor's, or the last row a card follows
    /// (the screen's last row when there are no cards, as before cards existed).
    fn live_row(&self, placed: &[Placed], cursor_abs: i64) -> i64 {
        let ceil = self.base_abs() + self.rows as i64 - 1;
        match placed.last() {
            None => ceil,
            Some(p) => cursor_abs.max(p.after).min(ceil),
        }
    }

    /// The timeline position of the view's bottom line.
    fn bottom_pos(&self, placed: &[Placed], cursor_abs: i64) -> Pos {
        self.at.unwrap_or_else(|| (self.live_row(placed, cursor_abs), None))
    }

    /// Whole rows visible above the bottom dock (`reserve_bottom`).
    fn page_rows(&self) -> usize {
        (self.vis_rows as usize).clamp(1, (self.rows as usize).max(1))
    }

    /// Scrolls so the view ends at `pos` (clamped to the history; at its very top
    /// the view shows the first lines).
    fn set_pos(&mut self, pos: Pos, folds: &[Fold], placed: &[Placed]) {
        let ev = self.parser.callbacks().evicted;
        let len = self.parser.screen().scrollback_len() as i64;
        let rows = self.rows as i64;
        let page = self.page_rows();
        let ceil = ev + len + rows - 1;
        let cursor = self.end_abs();
        let live = (self.live_row(placed, cursor), None);
        // The view at the very top ends with the last of the first `page` visible lines.
        let top_last = lines_from_top(folds, placed, ev, ceil, page).last().map(|l| line_pos(folds, placed, l)).unwrap_or((ceil, None));
        let pos = if pos_key(placed, pos) <= pos_key(placed, top_last) { top_last } else { pos };
        if pos_key(placed, live) <= pos_key(placed, pos) {
            // At (or past) the live end, or the whole timeline fits in the view.
            self.to_live();
            return;
        }
        let sub = pos.1.filter(|k| *k < card_lines_after(placed, pos.0));
        self.at = Some((pos.0, sub));
        self.parser.screen_mut().set_scrollback(0);
    }

    /// How many lines of the timeline (rows, folded headers, card rows) are below the
    /// view, up to the live end.
    fn lines_below(&self, folds: &[Fold], placed: &[Placed], cursor_abs: i64) -> usize {
        let Some((a, sub)) = self.at else { return 0 };
        let live = self.live_row(placed, cursor_abs);
        let a = fold_at(folds, a).map(|f| folds[f].to).unwrap_or(a);
        let after = card_lines_after(placed, a);
        (after - sub.map(|k| k.min(after)).unwrap_or(after)) as usize + count_lines_before(folds, placed, a + 1, live, i64::MAX)
    }

    /// Where an AI card that appears now belongs: after the newest block that has
    /// started (so after a running block's current end), else above the prompt line.
    pub fn anchor_now(&self) -> Anchor {
        if self.integration {
            if let Some(b) = self.blocks.iter().rev().find(|b| b.output.is_some()) {
                return Anchor::Block(b.id);
            }
        }
        let row = match self.blocks.last().filter(|b| b.output.is_none()) {
            Some(b) => b.prompt_abs - 1,
            None => self.cursor_abs() - 1,
        };
        Anchor::Row(row, self.clears, self.rewrapped)
    }

    /// Where a card about the running program's prompt belongs: right after the cursor's
    /// row (after the running block, which ends at the cursor, or after the cursor row
    /// itself without shell integration).
    pub fn anchor_at_cursor(&self) -> Anchor {
        if self.integration {
            if let Some(b) = self.running_block() {
                return Anchor::Block(b.id);
            }
        }
        Anchor::Row(self.cursor_abs(), self.clears, self.rewrapped)
    }

    /// Back to the live end of the timeline (the credential card's "Password needed").
    pub fn jump_to_live(&mut self) {
        if !self.parser.screen().alternate_screen() {
            self.to_live();
        }
    }

    /// The row the cursor is on (as printed, trailing blanks dropped), up to `above`
    /// rows before it (oldest first), and the cursor's column. None on the alternate screen.
    pub fn cursor_lines(&mut self, above: usize) -> Option<(String, Vec<String>, u16)> {
        if self.parser.screen().alternate_screen() {
            return None;
        }
        let cur = self.cursor_abs();
        let col = self.parser.screen().cursor_position().1;
        let mut rows = self.abs_rows(cur - above as i64, cur);
        let line = rows.pop()?.0.trim_end().to_string();
        Some((without_markers(&line), rows.into_iter().map(|(t, _)| t.trim_end().to_string()).collect(), col))
    }

    /// Whether an anchor still points at something in the history (its block or row
    /// was not cleared or dropped off the top).
    pub fn anchor_alive(&self, a: Anchor) -> bool {
        self.anchor_row(a, self.end_abs()).is_some()
    }

    fn anchor_row(&self, a: Anchor, cursor_abs: i64) -> Option<i64> {
        let ev = self.parser.callbacks().evicted;
        match a {
            Anchor::Block(id) => {
                let bi = self.blocks.iter().position(|b| b.id == id)?;
                let b = &self.blocks[bi];
                let mut last = b.own_last(cursor_abs);
                if let Some(n) = self.blocks.get(bi + 1) {
                    last = last.min(n.prompt_abs - 1);
                }
                Some(last.max(b.prompt_abs).max(ev))
            }
            Anchor::Row(r, k, w) => {
                // Follow the row's text through the rewraps since the anchor was taken.
                let r = self.rewrapped_row(r, w)?;
                if (k != self.clears && r >= self.clear_floor) || r < ev - 1 {
                    return None;
                }
                // `ev - 1` (or the row above a cleared screen) is "before the first row":
                // a prompt on the history's first row has nothing above it, and moving
                // the card after that row put it under the prompt, where the blocks view
                // (which hides the live prompt) dropped it.
                Some(r)
            }
        }
    }

    /// The cards that show this frame, in timeline order (none on the alternate screen).
    fn placed(&self, folds: &[Fold], cursor_abs: i64) -> Vec<Placed> {
        if self.cards.is_empty() || self.parser.screen().alternate_screen() {
            return vec![];
        }
        let mut out: Vec<Placed> = self
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| c.rows > 0)
            .filter_map(|(i, c)| {
                let after = self.anchor_row(c.anchor, cursor_abs)?;
                let after = fold_at(folds, after).map(|f| folds[f].to).unwrap_or(after);
                Some(Placed { card: i, after, rows: c.rows })
            })
            .collect();
        out.sort_by_key(|p| p.after);
        out
    }

    /// Folds or unfolds block `bi` from a click, keeping its first line where it
    /// was on screen (`below` lines of the view were under it) and scrolling the
    /// rest of it into view as far as that allows.
    fn toggle_fold(&mut self, bi: usize, below: i32, cursor_abs: i64) {
        let fold = !self.blocks[bi].is_collapsed();
        self.blocks[bi].collapsed = Some(fold);
        if self.parser.screen().alternate_screen() {
            return;
        }
        let folds = self.folds(cursor_abs);
        let placed = self.placed(&folds, cursor_abs);
        let start = self.blocks[bi].prompt_abs;
        let keep = step_pos(&folds, &placed, (start, Some(0)), -below);
        let mut end = self.blocks[bi].own_last(cursor_abs);
        if let Some(n) = self.blocks.get(bi + 1) {
            end = end.min(n.prompt_abs - 1);
        }
        // The block's end and the next prompt row (the latest block: down to the cursor).
        let end: Pos = if end + 2 >= cursor_abs { (i64::MAX, None) } else { (end + 1, Some(0)) };
        let most = step_pos(&folds, &placed, (start, Some(0)), -(self.page_rows() as i32 - 3).max(1));
        let lo = if pos_key(&placed, end) <= pos_key(&placed, most) { end } else { most };
        let target = if pos_key(&placed, keep) >= pos_key(&placed, lo) { keep } else { lo };
        if target.0 == i64::MAX {
            self.to_live();
        } else {
            self.set_pos(target, &folds, &placed);
        }
    }

    /// Row ranges drawn as one header row, oldest first. Only blocks with output
    /// fold, never on the alternate screen, and a running block keeps its live
    /// tail (the cursor row and the rows just above it) in view.
    fn folds(&self, cursor_abs: i64) -> Vec<Fold> {
        if !self.integration || self.parser.screen().alternate_screen() {
            return vec![];
        }
        let cur_c = self.parser.screen().cursor_position().1;
        let below_cursor = cursor_abs > self.cursor_abs();
        let mut out = vec![];
        for (i, b) in self.blocks.iter().enumerate() {
            if b.finished && b.output.is_some() && self.owned.contains(&b.id) {
                // Drawn inside an AI card: no lines of its own.
                let mut last = b.own_last(cursor_abs);
                if let Some(n) = self.blocks.get(i + 1) {
                    last = last.min(n.prompt_abs - 1);
                }
                out.push(Fold { block: i, from: b.prompt_abs, to: last.max(b.prompt_abs), hidden: true });
                continue;
            }
            if !b.is_collapsed() {
                // A table takes fewer rows than the program's wrapped text: the rest take no lines.
                if let Some((first, lines, last)) = self.table_layout(i, cursor_abs) {
                    let from = first + lines.len() as i64;
                    if from <= last {
                        out.push(Fold { block: i, from, to: last, hidden: true });
                    }
                }
                continue;
            }
            let Some((or_, oc)) = b.output else { continue };
            let mut last = b.own_last(cursor_abs);
            if let Some(n) = self.blocks.get(i + 1) {
                last = last.min(n.prompt_abs - 1);
            }
            let to = if b.finished {
                last
            } else {
                let cmd_last = if oc == 0 { or_ - 1 } else { or_ };
                let live_last = if cur_c == 0 && !below_cursor { cursor_abs - 1 } else { cursor_abs };
                cmd_last.max(live_last - TAIL_ROWS).min(last)
            };
            if to < b.prompt_abs {
                continue;
            }
            out.push(Fold { block: i, from: b.prompt_abs, to, hidden: false });
        }
        out
    }

    /// How many output lines a block has (for its folded header).
    fn output_lines(&self, b: &Block, cursor_abs: i64) -> usize {
        if b.output_text.is_some() {
            return b.output_text_lines;
        }
        let Some((or_, oc)) = b.output else { return 0 };
        let first = if oc == 0 { or_ } else { or_ + 1 };
        let cur_c = self.parser.screen().cursor_position().1;
        let last = if cur_c == 0 && cursor_abs <= self.cursor_abs() { cursor_abs - 1 } else { cursor_abs };
        (last - first + 1).max(0) as usize
    }

    /// Cells and the wrapped flag of absolute rows `from..=to` (rows that are gone are left out).
    fn abs_cells(&mut self, from: i64, to: i64) -> Vec<(i64, Vec<vt100::Cell>, bool)> {
        if self.parser.screen().alternate_screen() {
            return vec![];
        }
        let ev = self.parser.callbacks().evicted;
        let len = self.parser.screen().scrollback_len() as i64;
        let rows = self.rows as i64;
        let cols = self.cols;
        let first = from.max(ev);
        let last = to.min(ev + len + rows - 1);
        let keep = self.parser.screen().scrollback();
        let mut out = vec![];
        let mut a = first;
        while a <= last {
            let idx = a - ev;
            let offset = if idx < len { (len - idx) as usize } else { 0 };
            self.parser.screen_mut().set_scrollback(offset);
            let top_idx = len - self.parser.screen().scrollback() as i64;
            let screen = self.parser.screen();
            let mut progressed = false;
            for r in 0..rows {
                let ai = ev + top_idx + r;
                if ai < a {
                    continue;
                }
                if ai > last {
                    break;
                }
                out.push((ai, row_cells(screen, r as u16, cols), screen.row_wrapped(r as u16)));
                a = ai + 1;
                progressed = true;
            }
            if !progressed {
                break;
            }
        }
        self.parser.screen_mut().set_scrollback(keep);
        out
    }

    /// The cells of each line of the view (None for folded-block headers). Rows on
    /// the screen window come straight from it, the others from the history.
    fn line_cells(&mut self, lines: &[Line], top_abs: i64) -> Vec<Option<(Vec<vt100::Cell>, bool)>> {
        let rows = self.rows as i64;
        let cols = self.cols;
        let mut out: Vec<Option<(Vec<vt100::Cell>, bool)>> = vec![None; lines.len()];
        let outside: Vec<(usize, i64)> = lines
            .iter()
            .enumerate()
            .filter_map(|(d, l)| match l {
                Line::Row(a) if *a < top_abs || *a >= top_abs + rows => Some((d, *a)),
                _ => None,
            })
            .collect();
        let mut k = 0;
        while k < outside.len() {
            let mut j = k;
            while j + 1 < outside.len() && outside[j + 1].1 == outside[j].1 + 1 && outside[j + 1].0 == outside[j].0 + 1 {
                j += 1;
            }
            let (d0, a0) = outside[k];
            for (a, cells, wrapped) in self.abs_cells(a0, outside[j].1) {
                out[d0 + (a - a0) as usize] = Some((cells, wrapped));
            }
            k = j + 1;
        }
        let screen = self.parser.screen();
        for (d, l) in lines.iter().enumerate() {
            if let Line::Row(a) = l {
                if *a >= top_abs && *a < top_abs + rows {
                    let r = (*a - top_abs) as u16;
                    out[d] = Some((row_cells(screen, r, cols), screen.row_wrapped(r)));
                }
            }
        }
        // Rows that could not be read draw blank.
        for (d, l) in lines.iter().enumerate() {
            if matches!(l, Line::Row(_)) && out[d].is_none() {
                out[d] = Some((vec![], false));
            }
        }
        out
    }

    /// Where row `r` of an anchor taken at rewrap epoch `w` is now (None when it was
    /// taken before the oldest rewrap still known).
    fn rewrapped_row(&self, r: i64, w: u32) -> Option<i64> {
        if w == self.rewrapped {
            return Some(r);
        }
        let skip = (w as usize).checked_sub((self.rewrapped as usize).saturating_sub(self.rewraps.len()))?;
        Some(self.rewraps.iter().skip(skip).fold(r, |r, m| m.row_last(r)))
    }

    /// Resizes the grid to `cols` x `rows`, rewrapping the history to the new width
    /// (vt100 only cuts rows short when they get narrower, and never joins them
    /// again when they get wider): every row is written again into a fresh parser of
    /// the new size, wrapped rows joined into their lines, and the blocks, the view's
    /// position and the selection follow their text.
    fn rewrap(&mut self, cols: u16, rows: u16) {
        let nz = |v: u16| std::num::NonZeroU16::new(v.max(2)).unwrap();
        if self.parser.screen().alternate_screen() || cols == self.cols {
            // A full-screen program redraws itself; rows alone lose nothing.
            self.parser.set_size(nz(rows), nz(cols));
            self.cols = cols;
            self.rows = rows;
            self.update_ink();
            return;
        }
        let old_cols = self.cols;
        let ev = self.parser.callbacks().evicted;
        let cursor = self.cursor_abs();
        let cur_c = self.parser.screen().cursor_position().1;
        let end = self.end_abs();
        let src = self.abs_cells(ev, end);
        let old = self.parser.screen();
        let modes = old.input_mode_formatted();
        let attrs = old.attributes_formatted();
        let hide = old.hide_cursor();
        let style = old.cursor_style();
        let cap = old.scrollback_capacity();
        let (theme_fg, theme_bg) = (self.parser.callbacks().theme_fg, self.parser.callbacks().theme_bg);
        let mut p = vt100::Parser::new_with_callbacks(
            nz(rows),
            nz(cols),
            cap,
            Hooks { evicted: ev, theme_fg, theme_bg, ..Default::default() },
        );
        let new_abs = |p: &vt100::Parser<Hooks>| p.callbacks().evicted + p.screen().scrollback_len() as i64 + p.screen().cursor_position().0 as i64;
        let first = src.first().map(|r| r.0).unwrap_or(end + 1);
        let mut starts = Vec::with_capacity(src.len());
        let mut line: Option<i64> = None;
        let mut off = 0u32;
        let mut pen = None;
        let mut buf = Vec::new();
        let mut expect = first;
        for (i, (a, cells, wrapped)) in src.iter().enumerate() {
            // Rows that could not be read (none should be missing) start a new line.
            while expect < *a {
                starts.push((new_abs(&p), 0));
                p.process(b"\r\n");
                expect += 1;
            }
            expect = a + 1;
            let start = *line.get_or_insert_with(|| new_abs(&p));
            starts.push((start, off));
            buf.clear();
            encode_row(&mut buf, cells, *wrapped, &mut pen);
            p.process(&buf);
            if *wrapped {
                off += old_cols as u32;
            } else {
                line = None;
                off = 0;
                if i + 1 < src.len() {
                    p.process(b"\r\n");
                }
            }
        }
        // Rows past the rewritten ones (blank screen rows) keep their distance to its end.
        let last_new = if src.is_empty() { end } else { new_abs(&p) };
        let map = Rewrap { first, starts, cols: cols as i64, old_cols, shift: last_new - end };
        // The cursor goes back to where its text went.
        let (tr, tc) = map.cell(cursor, cur_c);
        let mut tail = Vec::new();
        let here = new_abs(&p);
        if !src.is_empty() && tr > here {
            for _ in here..tr {
                tail.extend_from_slice(b"\r\n");
            }
        }
        p.process(&tail);
        let base = p.callbacks().evicted + p.screen().scrollback_len() as i64;
        let r = (tr - base).clamp(0, rows as i64 - 1);
        let c = (tc as i64).clamp(0, cols as i64 - 1);
        tail.clear();
        tail.extend_from_slice(format!("\x1b[{};{}H", r + 1, c + 1).as_bytes());
        tail.extend_from_slice(attrs.as_bytes());
        tail.extend_from_slice(modes.as_bytes());
        use vt100::CursorStyle as Cs;
        let shape = match style {
            Cs::Default => 0,
            Cs::BlinkBlock => 1,
            Cs::SteadyBlock => 2,
            Cs::BlinkUnderline => 3,
            Cs::SteadyUnderline => 4,
            Cs::BlinkVerticalBar => 5,
            Cs::SteadyVerticalBar => 6,
        };
        tail.extend_from_slice(format!("\x1b[{shape} q").as_bytes());
        if hide {
            tail.extend_from_slice(b"\x1b[?25l");
        }
        p.process(&tail);
        let old_rows = self.rows;
        self.parser = p;
        self.cols = cols;
        self.rows = rows;
        if self.vis_rows == old_rows || self.vis_rows > rows {
            self.vis_rows = rows.max(1);
        }
        // Everything that points at rows follows its text.
        for b in &mut self.blocks {
            b.prompt_abs = map.row(b.prompt_abs);
            for x in [&mut b.input, &mut b.output, &mut b.end].into_iter().flatten() {
                *x = map.cell(x.0, x.1);
            }
            b.table_first = map.row(b.table_first);
        }
        for l in &mut self.osc8_links {
            (l.start_abs, l.start_col) = map.cell(l.start_abs, l.start_col);
            (l.end_abs, l.end_col) = map.cell(l.end_abs, l.end_col);
        }
        if let Ok(mut cache) = self.table_cache.lock() {
            cache.clear();
        }
        if self.search_open {
            self.search_dirty = true;
        }
        self.search_scanned_until = None;
        if self.clear_floor > 0 {
            self.clear_floor = map.row(self.clear_floor);
        }
        if let Some((r, t)) = self.hide_from {
            self.hide_from = Some((map.row(r), t));
        }
        if let Some((a, sub)) = self.at {
            self.at = Some((map.row_last(a), sub));
        }
        self.sel_start = None;
        self.sel_end = None;
        self.sel_text = None;
        self.rewraps.push_back(map);
        if self.rewraps.len() > 16 {
            self.rewraps.pop_front();
        }
        self.rewrapped += 1;
        self.update_ink();
    }

    /// Clears the screen and the scrollback on our side (and forgets the blocks).
    pub fn clear_view(&mut self) {
        let ev = self.parser.callbacks().evicted;
        let len = self.parser.screen().scrollback_len() as i64;
        self.parser.screen_mut().clear_scrollback();
        self.parser.callbacks_mut().evicted = ev + len;
        let cursor = self.cursor_abs();
        let keep_live = self.blocks.last().filter(|b| !b.finished).cloned();
        self.blocks.clear();
        if let Some(mut b) = keep_live {
            b.prompt_abs = b.prompt_abs.max(cursor);
            self.blocks.push(b);
        }
        self.to_live();
        self.clears += 1;
        self.osc8_links.clear();
        if let Ok(mut cache) = self.table_cache.lock() {
            cache.clear();
        }
        if self.search_open {
            self.search_dirty = true;
        }
        self.search_scanned_until = None;
        self.selected_block = None;
        self.clear_selection();
        self.update_ink();
    }

    /// Draws the terminal into `rect`; returns bytes to send, actions and whether the size changed.
    pub fn show(&mut self, ui: &mut egui::Ui, id: egui::Id, rect: Rect, o: &ViewOpts) -> TermOutput {
        use crate::style as st;
        let mut out = TermOutput::default();
        let theme = o.theme;
        self.set_theme_colors(theme.fg, theme.bg);
        if let Some(text) = self.pending_clipboard.take() {
            if o.osc52_clipboard && o.active {
                ui.ctx().copy_text(text);
                out.osc52_copied = true;
            }
        }
        let font = st::term_font(o.font_size, false, false);
        let (cw, glyph_h) = ui.ctx().fonts_mut(|f| (f.glyph_width(&font, 'M'), f.row_height(&font)));
        // Extra space between lines, with the text centred in each row.
        let rh = (glyph_h * o.line_height.clamp(1.0, 2.0)).round();
        let text_dy = ((rh - glyph_h) / 2.0).round();
        let inner = Rect::from_min_max(rect.min + Vec2::new(PAD_L, PAD_T), rect.max - Vec2::new(PAD_R, PAD_B));
        // The grid follows the rect, except a rect that can't be meant (a minimised
        // window on Windows reports a tiny one; a pane squeezed to nothing): the shell
        // then keeps its last good size instead of reflowing its output to a sliver.
        let fit = ((inner.width() / cw).floor(), (inner.height() / rh).floor());
        let minimized = ui.ctx().input(|i| i.viewport().minimized).unwrap_or(false);
        let usable = !minimized && fit.0 >= MIN_COLS as f32 && fit.1 >= MIN_ROWS as f32;
        let (cols, rows) = if usable { (fit.0.min(u16::MAX as f32) as u16, fit.1.min(u16::MAX as f32) as u16) } else { (self.cols, self.rows) };
        if cols != self.cols || rows != self.rows {
            // A new width rewraps the whole history: wait for the size to settle (a window
            // being dragged) so it is done once and the shell gets one resize. The first
            // size, a change of rows only and full-screen programs go at once.
            let at_once = !self.sized || cols == self.cols || self.parser.screen().alternate_screen();
            let settled = match self.pending_size {
                Some((c, r, t)) if (c, r) == (cols, rows) => o.now - t >= RESIZE_SETTLE,
                _ => {
                    self.pending_size = Some((cols, rows, o.now));
                    false
                }
            };
            if at_once || settled {
                self.pending_size = None;
                self.rewrap(cols, rows);
                out.resized = Some((cols, rows));
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(RESIZE_SETTLE));
            }
        } else {
            self.pending_size = None;
        }
        if usable {
            self.sized = true;
        }
        if self.search_open && self.search_dirty {
            let query_changed = self.search_query.to_lowercase() != self.search_scanned_query;
            let alt_changed = self.parser.screen().alternate_screen() != self.search_scanned_alt;
            let elapsed = o.now - self.search_last_scan;
            if query_changed
                || alt_changed
                || self.search_scanned_until.is_none()
                || elapsed >= SEARCH_RESCAN_INTERVAL
                || elapsed < 0.0
            {
                self.update_search_at(o.now);
            } else {
                let wait = (SEARCH_RESCAN_INTERVAL - elapsed).max(0.01);
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(wait));
            }
        }
        let (cols, rows) = (self.cols, self.rows);
        let alt = self.parser.screen().alternate_screen();
        // Default theme uses the design tokens; other themes get tints of their own colours.
        let default_theme = theme.tokens();
        let base_fill = theme.fill();
        // Block background: the terminal's own, a faint red for failures, a small lift on hover.
        let block_bg = |failed: bool, hov: bool| {
            let mut c = base_fill;
            if failed {
                c = st::mix(c, st::DANGER_FG, st::DANGER_TINT);
            }
            if hov {
                c = st::mix(c, if default_theme { st::TEXT_PRIMARY } else { theme.fg }, st::BLOCK_HOVER_LIFT);
            }
            c
        };
        let card_stroke = if default_theme { st::stroke_subtle() } else { egui::Stroke::new(1.0, st::mix(theme.bg, theme.fg, 0.10)) };
        let sel_fill = if default_theme { st::SELECTION } else { theme.selection };

        // ---- Layout: which row goes where (blocks add padding around each command).
        let view_bottom = if o.reserve_bottom > 0.0 { rect.bottom() - o.reserve_bottom - 4.0 } else { inner.bottom() };
        let vis_avail = (view_bottom - inner.top()).max(rh);
        self.vis_rows = (vis_avail / rh).floor().clamp(1.0, (rows as f32).max(1.0)) as u16;
        let page = self.page_rows();
        let ev = self.parser.callbacks().evicted;
        let len = self.parser.screen().scrollback_len() as i64;
        // The view's position is `self.at`; the parser's own window stays at the live screen.
        if self.parser.screen().scrollback() != 0 {
            self.parser.screen_mut().set_scrollback(0);
        }
        let top_abs = ev + len;
        let scrolled = self.at.is_some() && !alt;
        if alt {
            self.at = None;
        }
        let (cur_r, cur_c) = self.parser.screen().cursor_position();
        let cursor_abs = ev + len + cur_r as i64;
        // Where the live output ends (the cursor, or rows below it a program is redrawing):
        // blocks and the view's bottom follow this, the cursor is drawn where it is.
        let end_abs = self.end_abs();
        let blocks_on = self.integration && !alt && !self.blocks.is_empty() && !self.view.classic;
        let live_prompt = if o.hide_live_prompt && !alt { self.blocks.last().filter(|b| b.output.is_none()).map(|b| b.prompt_abs) } else { None };
        // The lines of the view. Without folded blocks they are the screen's rows; a
        // folded block draws as one header row, and rows from the history above (or
        // below, at the very top) fill the room it leaves.
        let folds = if blocks_on { self.folds(end_abs) } else { vec![] };
        // AI cards between the rows (never on the alternate screen).
        let placed = if alt { vec![] } else { self.placed(&folds, end_abs) };
        let ceil = ev + len + rows as i64 - 1;
        let mut lines: Vec<Line> = vec![];
        let mut top_mode = false;
        if scrolled || !folds.is_empty() || !placed.is_empty() {
            let floor = if scrolled { ev } else { ev.max(self.clear_floor) };
            let bottom = self.bottom_pos(&placed, end_abs);
            lines = lines_up(&folds, &placed, bottom, floor, rows as usize);
            // At the very top, lines_up runs out of history before the visible viewport is
            // full (or the rows it stood on dropped off the history): show the first lines.
            // (Not "the first line is at the top row": a card after that row can be taller
            // than the view, and its rows must stay reachable one by one.)
            if scrolled {
                let top_last = lines_from_top(&folds, &placed, ev, ceil, page).last().map(|l| line_pos(&folds, &placed, l)).unwrap_or((ceil, None));
                if lines.len() < page || pos_key(&placed, bottom) <= pos_key(&placed, top_last) {
                    lines = lines_from_top(&folds, &placed, ev, ceil, page);
                    top_mode = true;
                    // The view now ends on its last line (the rows it stood on may be gone).
                    if let Some(l) = lines.last() {
                        let end = line_pos(&folds, &placed, l);
                        let live = (self.live_row(&placed, end_abs), None);
                        self.at = (pos_key(&placed, end) < pos_key(&placed, live)).then_some(end);
                    }
                }
            }
        }
        if lines.is_empty() {
            lines = (0..rows as i64).map(|r| Line::Row(top_abs + r)).collect();
        }
        let nl = lines.len();
        let lf = |d: usize| line_first(&folds, &placed, &lines[d]);
        let ll = |d: usize| line_last(&folds, &placed, &lines[d]);
        let is_card = |d: usize| matches!(lines[d], Line::Card { .. });
        let span = (lf(0), ll(nl - 1));
        self.view_span = Some(span);
        let cells = self.line_cells(&lines, top_abs);
        // Visible blocks: (index, first row, last row).
        let mut vis: Vec<(usize, i64, i64)> = vec![];
        if blocks_on {
            for (i, b) in self.blocks.iter().enumerate() {
                if Some(b.prompt_abs) == live_prompt || b.output.is_none() {
                    continue;
                }
                let mut last = b.own_last(end_abs);
                if let Some(n) = self.blocks.get(i + 1) {
                    last = last.min(n.prompt_abs - 1);
                }
                if last < span.0 || b.prompt_abs > span.1 {
                    continue;
                }
                // Rows a table leaves empty take no lines: the block ends with the table.
                if let Some(f) = fold_at(&folds, last).filter(|&f| folds[f].hidden && folds[f].block == i && folds[f].from > b.prompt_abs) {
                    last = folds[f].from - 1;
                }
                vis.push((i, b.prompt_abs, last.max(b.prompt_abs)));
            }
        }
        // Blocks that are nothing but their header row are compact cards.
        let whole: Vec<usize> = folds.iter().filter(|f| !f.hidden && self.blocks[f.block].finished).map(|f| f.block).collect();
        // Blocks drawn as tables (blockfmt.rs): (first row, lines).
        let tables: Vec<(i64, std::sync::Arc<Vec<crate::blockfmt::TLine>>)> = vis.iter().filter_map(|v| self.table_layout(v.0, end_abs).map(|(f, l, _)| (f, l))).collect();
        let pads = |bi: usize| if whole.contains(&bi) { (FOLD_PAD, FOLD_PAD) } else { (BLOCK_PAD_T, BLOCK_PAD_B) };
        // The newest failed block gets a footer with Explain / Fix it (EW-1).
        let footer_block = if blocks_on && o.ai {
            self.blocks
                .iter()
                .rev()
                .find(|b| b.finished)
                .filter(|b| !b.dismissed && (b.failed() || o.error_hint.is_some()))
                .map(|b| b.id)
        } else {
            None
        };
        let mut ys: Vec<Option<f32>> = vec![None; nl];
        let mut y_after: Vec<f32> = vec![0.0; nl];
        let mut y = 0.0f32;
        for d in 0..nl {
            let (a, a1) = (lf(d), ll(d));
            // The hidden live prompt (and the hooks being typed in) take their rows out,
            // never an AI card: a reply must not vanish with the row it follows.
            if !is_card(d) && (live_prompt.map(|p| a >= p).unwrap_or(false) || self.hide_from.map(|h| a >= h.0).unwrap_or(false)) {
                y_after[d] = y;
                continue;
            }
            let blk = if is_card(d) { None } else { vis.iter().find(|v| a >= v.1 && a <= v.2) };
            if let Some(v) = blk {
                if a == v.1 {
                    y += BLOCK_GAP / 2.0 + pads(v.0).0;
                }
            }
            ys[d] = Some(y);
            y += rh;
            if let Some(v) = blk {
                if a1 >= v.2 {
                    y += pads(v.0).1 + BLOCK_GAP / 2.0;
                    if Some(self.blocks[v.0].id) == footer_block {
                        y += FOOTER_H;
                    }
                }
            }
            y_after[d] = y;
        }
        let cursor_d = lines.iter().position(|l| *l == Line::Row(cursor_abs));
        // The last line that must be visible: the cursor and the cards after it (or the
        // line before the hidden prompt).
        let last_d = if self.scrolled() {
            nl - 1
        } else {
            let end_d = lines.iter().position(|l| *l == Line::Row(end_abs)).or(cursor_d);
            let mut lr = if placed.is_empty() { end_d.unwrap_or(nl - 1) } else { nl - 1 };
            while lr > 0 && ys[lr].is_none() {
                lr -= 1;
            }
            lr
        };
        let content_h = y_after[last_d];
        let avail = view_bottom - inner.top();
        let at_top = top_mode;
        let shift = if content_h > avail && !at_top { avail - content_h } else { 0.0 };
        let row_y = |d: usize| -> Option<f32> { ys.get(d).copied().flatten().map(|y| inner.top() + y + shift) };
        let clip = Rect::from_min_max(rect.min, egui::pos2(rect.right(), (view_bottom + 4.0).min(rect.bottom())));
        // The AI cards in view: full-width rects (a card cut by the view's edge keeps its
        // whole rect; the caller clips to `out.clip`).
        for (c, p) in placed.iter().enumerate() {
            let Some(d) = (0..nl).find(|d| matches!(lines[*d], Line::Card { card, .. } if card == c) && ys[*d].is_some()) else { continue };
            let Line::Card { row, .. } = lines[d] else { continue };
            let top = row_y(d).unwrap() - row as f32 * rh;
            let r = Rect::from_min_max(egui::pos2(rect.left(), top), egui::pos2(rect.right(), top + p.rows as f32 * rh));
            if r.intersects(clip) {
                out.cards.push((self.cards[p.card].key, r));
            }
        }
        out.clip = Some(clip);
        out.row_h = rh;

        // ---- Interaction.
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let search_bar_rect = self.search_open.then(|| {
            let w = 310.0f32.min((clip.width() - 24.0).max(180.0));
            Rect::from_min_size(Pos2::new(clip.right() - w - 18.0, clip.top() + 8.0), Vec2::new(w, 34.0))
        });
        let over_search = pointer.is_some_and(|p| search_bar_rect.is_some_and(|sr| sr.contains(p)));
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        if o.active && !over_search && (resp.clicked() || resp.drag_started()) {
            resp.request_focus();
        }
        // Keys only when this is the active pane (focus.rs) and egui focus is here.
        self.has_focus = o.active && resp.has_focus();
        if self.has_focus {
            // Keep Tab, arrows and Escape for the shell instead of egui's focus moves.
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true },
                )
            });
        }
        // Pointer → (line of the view, column).
        let to_cell = |p: Pos2| -> (usize, u16) {
            let col = ((p.x - inner.left()) / cw).floor().clamp(0.0, (cols - 1) as f32) as u16;
            let mut line = 0usize;
            for d in 0..nl {
                if let Some(y) = row_y(d) {
                    line = d;
                    if p.y < y + rh {
                        break;
                    }
                }
            }
            (line, col)
        };
        // Card rectangles of the visible blocks.
        let mut cards: Vec<(usize, Rect, bool, bool)> = vec![]; // (block index, rect, top visible, bottom visible)
        for v in &vis {
            let ds: Vec<usize> = (0..nl).filter(|d| {
                let a = lf(*d);
                a >= v.1 && a <= v.2 && ys[*d].is_some() && !is_card(*d)
            }).collect();
            let (Some(&d0), Some(&d1)) = (ds.first(), ds.last()) else { continue };
            let top_vis = lf(d0) == v.1;
            let bot_vis = ll(d1) >= v.2;
            let (pad_t, pad_b) = pads(v.0);
            let y0 = row_y(d0).unwrap() - if top_vis { pad_t } else { pad_t + 40.0 };
            let mut y1 = row_y(d1).unwrap() + rh + if bot_vis { pad_b } else { pad_b + 40.0 };
            if bot_vis && Some(self.blocks[v.0].id) == footer_block {
                y1 += FOOTER_H;
            }
            let card = Rect::from_min_max(egui::pos2(rect.left(), y0), egui::pos2(rect.right(), y1));
            cards.push((v.0, card, top_vis, bot_vis));
        }
        let forced = o.force_hover.and_then(|h| cards.iter().find(|c| self.blocks[c.0].id == h).map(|c| c.0));
        let hovered = if forced.is_some() {
            forced
        } else if !over_search && (resp.hovered() || cards.iter().any(|c| pointer.map(|p| c.1.contains(p)).unwrap_or(false))) {
            pointer.and_then(|p| cards.iter().find(|c| c.1.contains(p) && clip.contains(p)).map(|c| c.0))
        } else {
            None
        };
        // A block's header line (its folded header, or else its command row) and whether
        // it is drawn as a sticky bar at the top because that line scrolled out of view (§4.6).
        let inputs: Vec<Option<i64>> = self.blocks.iter().map(|b| b.input.map(|x| x.0)).collect();
        let head_of = |bi: usize| {
            lines.iter().position(|l| match *l {
                Line::Fold(f) => folds[f].block == bi,
                Line::Row(a) => Some(a) == inputs[bi],
                Line::Card { .. } => false,
            })
        };
        let sticky = |head: Option<usize>, card: &Rect| {
            head.and_then(row_y).map(|y| y < clip.top()).unwrap_or(true) && card.top() < clip.top() && card.bottom() > clip.top() + rh * 2.0
        };
        // Fold / unfold targets: (rect, block index, line, chevron centre y). A folded
        // block's header (the whole card when the header is all of it), and the chevron
        // left of an unfolded AI block's command line (of any block on hover).
        let mut toggles: Vec<(Rect, usize, usize, f32)> = vec![];
        for (bi, card, _, _) in &cards {
            let b = &self.blocks[*bi];
            let head = head_of(*bi);
            let gutter = |y0: f32, y1: f32| Rect::from_min_max(egui::pos2(rect.left() + 2.0, y0), egui::pos2(inner.left() - 2.0, y1));
            if sticky(head, card) {
                if b.ai || b.is_collapsed() || hovered == Some(*bi) {
                    let first = (0..nl).find(|d| ys[*d].is_some() && !is_card(*d) && lf(*d) >= b.prompt_abs).unwrap_or(0);
                    let bar = Rect::from_min_max(egui::pos2(card.left(), clip.top()), egui::pos2(card.right(), clip.top() + rh + 8.0));
                    toggles.push((bar, *bi, first, clip.top() + 4.0 + rh / 2.0));
                }
                continue;
            }
            let Some(d) = head else { continue };
            let Some(y) = row_y(d) else { continue };
            if matches!(lines[d], Line::Fold(_)) {
                let r = if whole.contains(bi) { *card } else { Rect::from_min_max(egui::pos2(card.left(), y - 4.0), egui::pos2(card.right(), y + rh + 4.0)) };
                toggles.push((r, *bi, d, y + rh / 2.0));
            } else if b.ai || hovered == Some(*bi) {
                toggles.push((gutter(y - 2.0, y + rh + 2.0), *bi, d, y + rh / 2.0));
            }
        }
        let toggle_hov = pointer.filter(|p| clip.contains(*p) && !over_search).and_then(|p| toggles.iter().position(|t| t.0.contains(p)));
        if toggle_hov.is_some() && (resp.hovered() || hovered.is_some()) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        // ---- Mouse protocol forwarding (X10 & SGR 1006).
        // CRITICAL: holding Shift ALWAYS bypasses mouse forwarding so local text selection works.
        let mouse_mode = self.parser.screen().mouse_protocol_mode();
        let mouse_enc = self.parser.screen().mouse_protocol_encoding();
        let mods_now = ui.input(|i| i.modifiers);
        let primary_down = ui.input(|i| i.pointer.primary_down());
        let shift_press = ui.input(|i| {
            i.events.iter().any(|e| {
                matches!(e, egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers } if (modifiers.shift || mods_now.shift) && clip.contains(*pos))
            })
        });
        if shift_press {
            self.shift_selecting = true;
        }
        let suppress_mouse = mods_now.shift || self.shift_selecting;
        if !primary_down && !shift_press {
            self.shift_selecting = false;
        }
        let mouse_forward = mouse_mode != vt100::MouseProtocolMode::None && !suppress_mouse && !self.scrolled() && !over_search;
        let to_screen_cell = |p: Pos2| -> (u16, u16) {
            let (d, c) = to_cell(p);
            let r = match lines[d] {
                Line::Row(a) => (a - top_abs).clamp(0, rows as i64 - 1) as u16,
                _ => (d as u16).min(rows.saturating_sub(1)),
            };
            (c, r)
        };

        // ---- Hyperlinks (OSC 8 & auto-detected http/https URLs) on Ctrl+hover / Ctrl+click.
        let link_mod = mods_now.ctrl || mods_now.mac_cmd;
        let hovered_link: Option<(usize, u16, u16, String)> = if link_mod && !over_search {
            pointer.filter(|p| clip.contains(*p)).and_then(|p| {
                let (d, c) = to_cell(p);
                let Line::Row(a) = lines[d] else { return None };
                let (row, _) = cells[d].as_ref()?;
                let (c0, c1, url) = self.link_at_cell(a, c, row)?;
                Some((d, c0, c1, url))
            })
        } else {
            None
        };
        if hovered_link.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        if mouse_forward {
            let events = ui.input(|i| i.events.clone());
            for ev in events {
                if let egui::Event::PointerButton { pos, button, pressed, modifiers } = ev {
                    if search_bar_rect.is_some_and(|sr| sr.contains(pos)) {
                        continue;
                    }
                    let btn = match button {
                        egui::PointerButton::Primary => 0u8,
                        egui::PointerButton::Middle => 1u8,
                        egui::PointerButton::Secondary => 2u8,
                        _ => continue,
                    };
                    if pressed && clip.contains(pos) {
                        if o.active {
                            resp.request_focus();
                        }
                        self.clear_selection();
                        let (c, r) = to_screen_cell(pos);
                        self.mouse_down = Some((btn, c, r));
                        if let Some(seq) = encode_mouse(mouse_enc, btn, c, r, true, modifiers) {
                            out.send.extend_from_slice(&seq);
                        }
                    } else if !pressed && (self.mouse_down.is_some() || clip.contains(pos)) {
                        let held = self.mouse_down.take();
                        if mouse_mode != vt100::MouseProtocolMode::Press {
                            let (c, r) = to_screen_cell(pos);
                            let b = held.map(|h| h.0).unwrap_or(btn);
                            if let Some(seq) = encode_mouse(mouse_enc, b, c, r, false, modifiers) {
                                out.send.extend_from_slice(&seq);
                            }
                        }
                    }
                }
            }
            if let Some(p) = pointer.filter(|p| clip.contains(*p)) {
                let (c, r) = to_screen_cell(p);
                match mouse_mode {
                    vt100::MouseProtocolMode::ButtonMotion => {
                        if let Some((btn, lc, lr)) = self.mouse_down {
                            if (c, r) != (lc, lr) {
                                self.mouse_down = Some((btn, c, r));
                                if let Some(seq) = encode_mouse(mouse_enc, btn + 32, c, r, true, mods_now) {
                                    out.send.extend_from_slice(&seq);
                                }
                            }
                        }
                    }
                    vt100::MouseProtocolMode::AnyMotion => {
                        if self.last_mouse_cell != Some((c, r)) {
                            self.last_mouse_cell = Some((c, r));
                            let btn = match self.mouse_down {
                                Some((b, _, _)) => {
                                    self.mouse_down = Some((b, c, r));
                                    b
                                }
                                None => 3,
                            };
                            if let Some(seq) = encode_mouse(mouse_enc, btn + 32, c, r, true, mods_now) {
                                out.send.extend_from_slice(&seq);
                            }
                        }
                    }
                    _ => {}
                }
            }
        } else {
            self.mouse_down = None;
            self.last_mouse_cell = None;
            if !over_search {
                if resp.drag_started() {
                    if let Some(p) = resp.interact_pointer_pos() {
                        let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
                        let (d0, c0) = to_cell(origin);
                        let (d1, c1) = to_cell(p);
                        self.sel_start = Some((lf(d0), c0));
                        self.sel_end = Some((lf(d1), c1));
                        if self.sel_start != self.sel_end {
                            self.update_selection_text();
                        } else {
                            self.sel_text = None;
                        }
                    }
                } else if resp.dragged() {
                    if let Some(p) = resp.interact_pointer_pos() {
                        let (d, c) = to_cell(p);
                        let end = Some((lf(d), c));
                        if end != self.sel_end {
                            self.sel_end = end;
                            self.update_selection_text();
                        }
                    }
                } else if resp.double_clicked() {
                    if let Some(p) = resp.interact_pointer_pos() {
                        let (d, c) = to_cell(p);
                        if let (Line::Row(a), Some((row, _))) = (lines[d], &cells[d]) {
                            let is_word = |col: u16| row.get(col as usize).map(|x| { let t = x.contents(); !t.is_empty() && !t.chars().all(char::is_whitespace) }).unwrap_or(false);
                            if is_word(c) {
                                let mut s = c;
                                while s > 0 && is_word(s - 1) {
                                    s -= 1;
                                }
                                let mut e = c;
                                while e + 1 < cols && is_word(e + 1) {
                                    e += 1;
                                }
                                self.sel_start = Some((a, s));
                                self.sel_end = Some((a, e));
                                self.update_selection_text();
                                if let Some(t) = self.selection_text() {
                                    out.selection_finished = Some(t);
                                }
                            }
                        }
                    }
                } else if resp.clicked() {
                    if let Some((_, _, _, ref url)) = hovered_link {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url.clone()));
                    } else {
                        self.clear_selection();
                        let hit = resp.interact_pointer_pos().and_then(|p| toggles.iter().find(|t| t.0.contains(p)).copied());
                        if let Some((_, bi, d, _)) = hit {
                            // A folded block's header or the chevron: fold / unfold it.
                            self.toggle_fold(bi, last_d.saturating_sub(d) as i32, end_abs);
                            ui.ctx().request_repaint();
                        } else {
                            // Clicking a block selects it (Warp-style); clicking elsewhere clears it.
                            let clicked = hovered.map(|i| self.blocks[i].id);
                            self.selected_block = if clicked.is_some() && clicked == self.selected_block { None } else { clicked };
                        }
                    }
                }
                if resp.drag_stopped() {
                    if let Some(t) = self.selection_text() {
                        out.selection_finished = Some(t);
                    }
                }
            }
        }
        // Middle click over the terminal pastes the PRIMARY selection (X11 / Wayland; the
        // event never arrives elsewhere), whether or not the terminal has the keyboard.
        let middle: Vec<String> = if mouse_forward || over_search {
            vec![]
        } else {
            ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::MiddleClickPaste { pos, text } if clip.contains(*pos) => Some(text.clone()),
                        _ => None,
                    })
                    .collect()
            })
        };
        for text in middle {
            if o.keys_to_editor {
                out.typed.push_str(&text);
                out.focus_editor = true;
            } else {
                paste_bytes(&mut out.send, &text, self.parser.screen().bracketed_paste());
            }
        }

        // Mouse wheel: mouse protocol wheel events, scrollback (a folded block is one line,
        // a card its rows), or arrow keys inside full-screen programs. Also over the AI
        // cards drawn on top (their widgets cover the terminal's response, not its layer).
        if (ui.rect_contains_pointer(clip) || hovered.is_some()) && !over_search {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.01 {
                if self.wheel.signum() != dy.signum() {
                    self.wheel = 0.0;
                }
                self.wheel += dy;
                let n = (self.wheel / rh).trunc() as i32;
                self.wheel -= n as f32 * rh;
                if mouse_forward && n != 0 {
                    let (c, r) = pointer.map(to_screen_cell).unwrap_or((0, 0));
                    let btn = if n > 0 { 64u8 } else { 65u8 };
                    for _ in 0..n.unsigned_abs().min(5) {
                        if let Some(seq) = encode_mouse(mouse_enc, btn, c, r, true, mods_now) {
                            out.send.extend_from_slice(&seq);
                        }
                    }
                } else if alt {
                    let key: &[u8] = if n > 0 { b"\x1b[A" } else { b"\x1b[B" };
                    for _ in 0..n.unsigned_abs().min(5) {
                        out.send.extend_from_slice(key);
                    }
                } else if n != 0 {
                    // At the very top the view shows more than the screen's rows: scroll down from its last line.
                    let from = if top_mode && n < 0 { line_pos(&folds, &placed, &lines[nl - 1]) } else { self.bottom_pos(&placed, end_abs) };
                    self.set_pos(step_pos(&folds, &placed, from, n), &folds, &placed);
                }
            }
        }

        if self.has_focus {
            if o.keys_to_editor {
                // The pinned editor takes the keyboard; hand over what was typed this frame.
                out.focus_editor = true;
                ui.input(|i| {
                    for ev in &i.events {
                        match ev {
                            egui::Event::Text(t) => out.typed.push_str(t),
                            egui::Event::Ime(egui::ImeEvent::Commit(t)) if !t.is_empty() => out.typed.push_str(t),
                            _ => {}
                        }
                    }
                });
            } else {
                self.handle_input(ui, &mut out);
            }
        } else {
            self.ime_preedit.clear();
        }

        // ---- Paint.
        let painter = ui.painter_at(clip);
        painter.rect_filled(rect, 0.0, base_fill);
        let selected = self.selected_block;
        for (bi, card, _, _) in &cards {
            let b = &self.blocks[*bi];
            let fill = block_bg(b.failed(), hovered == Some(*bi));
            if fill != base_fill {
                painter.rect_filled(*card, 0.0, fill);
            }
            if b.running() {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(if b.is_collapsed() { 50 } else { 250 }));
            }
        }
        // One hairline between sections (neighbours share theirs), over all fills.
        for (_, card, _, _) in &cards {
            painter.hline(card.x_range(), card.top(), card_stroke);
            painter.hline(card.x_range(), card.bottom(), card_stroke);
        }
        // The selected block: a 1 px accent outline (drawn after the hairlines).
        if let Some(card) = cards.iter().find(|c| selected == Some(self.blocks[c.0].id)).map(|c| c.1) {
            painter.rect_stroke(card, 0.0, egui::Stroke::new(1.0, st::ACCENT_FG), egui::StrokeKind::Inside);
        }
        // What another thread's agent runs here: marching dots around its block.
        if let Some(card) = cards.iter().find(|c| o.remote_block.is_some() && o.remote_block == Some(self.blocks[c.0].id)).map(|c| c.1) {
            crate::chrome::ants(&painter, card.shrink2(Vec2::new(5.0, 2.5)), 8.0, st::AI_FG, Some(o.now));
        }

        let screen = self.parser.screen();
        let hidden = hidden_cells(&cells);
        let sel_range = self.selection_range();
        // Which cells of a row are prompt (dimmed) or command (bold).
        let row_style = |a: i64| -> (u16, u16, u16) {
            // (dim cols < x, bold from, bold to)
            if !blocks_on {
                return (0, 0, 0);
            }
            for b in self.blocks.iter().rev() {
                if b.prompt_abs > a || b.output.is_none() {
                    continue;
                }
                let Some((ir, ic)) = b.input else { return (0, 0, 0) };
                let (or_, oc) = b.output.unwrap_or((ir + 1, 0));
                if a < ir {
                    return (cols, 0, 0);
                }
                if a > or_ || (a == or_ && oc == 0) {
                    return (0, 0, 0);
                }
                let from = if a == ir { ic } else { 0 };
                let to = if a == or_ { oc } else { cols };
                return (if a == ir { ic } else { 0 }, from, to);
            }
            (0, 0, 0)
        };
        for d in 0..nl {
            let Some(y) = row_y(d) else { continue };
            if y > clip.bottom() || y + rh < clip.top() {
                continue;
            }
            let a = lf(d);
            // Selection: one rounded span per row (TE-5); a folded block's header is one row.
            let sel_span = sel_range.filter(|(s, e)| a >= s.0 && a <= e.0).and_then(|(s, e)| {
                let c0 = if a == s.0 { s.1 } else { 0 };
                let c1 = if a == e.0 { e.1 } else { cols - 1 };
                (c1 >= c0).then(|| Rect::from_min_max(egui::pos2(inner.left() + c0 as f32 * cw - 1.0, y), egui::pos2(inner.left() + (c1 + 1) as f32 * cw + 1.0, y + rh)))
            });
            if let (Line::Fold(_), Some(span)) = (lines[d], sel_span) {
                painter.rect_filled(span, 3.0, sel_fill);
            }
            // A table's line instead of the program's text.
            if let (Line::Row(_), Some((first, tl))) = (lines[d], tables.iter().find(|t| a >= t.0 && a < t.0 + t.1.len() as i64)) {
                if let Some(span) = sel_span {
                    painter.rect_filled(span, 3.0, sel_fill);
                }
                let l = &tl[(a - first) as usize];
                let tone = |t: crate::blockfmt::Tone| {
                    use crate::blockfmt::Tone as T;
                    match t {
                        T::Fg => theme.fg,
                        T::Head => if default_theme { st::TEXT_TERTIARY } else { theme.fg.gamma_multiply(0.5) },
                        T::Dim => theme.fg.gamma_multiply(0.6),
                        T::Ok => theme.ansi[2],
                        T::Warn => theme.ansi[3],
                        T::Bad => theme.ansi[1],
                    }
                };
                if let Some(t) = l.dot {
                    painter.circle_filled(egui::pos2(inner.left() + cw * 0.6, y + rh / 2.0), (cw * 0.28).clamp(2.5, 4.0), tone(t));
                }
                for sg in &l.segs {
                    let font = st::term_font(o.font_size, sg.bold, false);
                    painter.text(egui::pos2(inner.left() + sg.col as f32 * cw, y + text_dy), egui::Align2::LEFT_TOP, &sg.text, font, tone(sg.tone));
                }
                if l.head {
                    let w = tl.iter().flat_map(|l| &l.segs).map(|s| s.col + crate::blockfmt::display_width(&s.text)).max().unwrap_or(0) as f32 * cw;
                    painter.hline(inner.left()..=(inner.left() + w).min(inner.right()), (y + rh - 1.0).round() + 0.5, card_stroke);
                }
                continue;
            }
            // Folded blocks' headers are drawn with the block chrome below.
            let (Line::Row(_), Some((row, _))) = (lines[d], &cells[d]) else { continue };
            let cell = |col: u16| row.get(col as usize);
            let (dim_to, bold_from, bold_to) = row_style(a);
            let ty = y + text_dy;
            // Pass 1: cell backgrounds, snapped to whole pixels so neighbours don't show seams (TE-10).
            let ppp = ui.pixels_per_point();
            let snap = |v: f32| (v * ppp).round() / ppp;
            // Neighbouring cells of one colour are one rect (a full-screen program on a
            // coloured background was a rect per cell, thousands a frame).
            let mut span: Option<(u16, u16, Color32)> = None; // first col, col after, colour
            let paint_span = |span: Option<(u16, u16, Color32)>| {
                if let Some((from, to, bg)) = span {
                    let (x0, x1) = (inner.left() + from as f32 * cw, inner.left() + to as f32 * cw);
                    painter.rect_filled(Rect::from_min_max(egui::pos2(snap(x0), snap(y)), egui::pos2(snap(x1), snap(y + rh))), 0.0, bg);
                }
            };
            for col in 0..cols {
                let Some(cell) = cell(col) else {
                    paint_span(span.take());
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                if hidden.contains(&(d, col)) {
                    paint_span(span.take());
                    continue;
                }
                let mut bg = resolve(cell.bgcolor(), theme.bg, theme, false);
                if cell.inverse() {
                    bg = resolve(cell.fgcolor(), theme.fg, theme, cell.bold());
                }
                let end = col + if cell.is_wide() { 2 } else { 1 };
                match &mut span {
                    Some((_, to, c)) if *c == bg && *to == col => *to = end,
                    _ => {
                        paint_span(span.take());
                        if bg != theme.bg {
                            span = Some((col, end, bg));
                        }
                    }
                }
            }
            paint_span(span);
            // Search match highlights on this row.
            if self.search_open && !self.search_spans.is_empty() {
                let first_m = self.search_spans.partition_point(|m| m.0 < a);
                for &(mr, c0, c1, mi) in self.search_spans.iter().skip(first_m) {
                    if mr != a {
                        break;
                    }
                    let mrect = Rect::from_min_max(
                        egui::pos2(inner.left() + c0 as f32 * cw, y),
                        egui::pos2(inner.left() + c1 as f32 * cw, y + rh),
                    );
                    if mi == self.search_current {
                        painter.rect_filled(mrect, 2.0, Color32::from_rgba_unmultiplied(0xf0, 0xb4, 0x29, 0x8c));
                        painter.rect_stroke(mrect, 2.0, egui::Stroke::new(1.0, Color32::from_rgb(0xf0, 0xb4, 0x29)), egui::StrokeKind::Inside);
                    } else {
                        painter.rect_filled(mrect, 2.0, Color32::from_rgba_unmultiplied(0xf0, 0xb4, 0x29, 0x38));
                    }
                }
            }
            if let Some(span) = sel_span {
                painter.rect_filled(span, 3.0, sel_fill);
            }
            // Pass 2: text runs in the real bold / italic face of the mono font.
            let mut run = String::new();
            let mut run_col = 0u16;
            let mut run_color = theme.fg;
            let mut run_face = (false, false);
            let flush = |run: &mut String, col: u16, color: Color32, face: (bool, bool)| {
                if !run.trim().is_empty() {
                    let pos = Pos2::new(inner.left() + col as f32 * cw, ty);
                    painter.text(pos, egui::Align2::LEFT_TOP, run.as_str(), st::term_font(o.font_size, face.0, face.1), color);
                }
                run.clear();
            };
            for col in 0..cols {
                let Some(cell) = cell(col) else { continue };
                if cell.is_wide_continuation() {
                    continue;
                }
                let mut fg = resolve(cell.fgcolor(), theme.fg, theme, cell.bold());
                if cell.inverse() {
                    fg = resolve(cell.bgcolor(), theme.bg, theme, false);
                }
                if cell.dim() {
                    fg = fg.gamma_multiply(0.6);
                }
                let mut face = (cell.bold(), cell.italic());
                if col < dim_to {
                    fg = fg.gamma_multiply(0.55);
                } else if col >= bold_from && col < bold_to {
                    face.0 = true;
                }
                let x = inner.left() + col as f32 * cw;
                let w = if cell.is_wide() { cw * 2.0 } else { cw };
                let is_hidden = hidden.contains(&(d, col));
                if cell.underline() && !is_hidden {
                    painter.hline(x..=x + w, ty + glyph_h - 1.0, egui::Stroke::new(1.0, fg));
                }
                let text = if is_hidden { " " } else { cell.contents() };
                let text = if text.is_empty() { " " } else { text };
                // Box drawing and block elements are drawn, not set in a font: they join
                // across the line spacing and don't depend on the font having them.
                let mut chars = text.chars();
                if let (Some(ch), None) = (chars.next(), chars.next()) {
                    let cell_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, rh));
                    if paint_box_char(&painter, cell_rect, ch, fg, cell.bold(), ui.pixels_per_point()) {
                        flush(&mut run, run_col, run_color, run_face);
                        run_col = col + if cell.is_wide() { 2 } else { 1 };
                        continue;
                    }
                }
                // Non-ASCII glyphs may come from a fallback font with another width,
                // so each one is placed on its own cell.
                let lone = cell.is_wide() || !text.is_ascii() || text.chars().count() != 1;
                if fg != run_color || face != run_face || lone {
                    flush(&mut run, run_col, run_color, run_face);
                    run_col = col;
                    run_color = fg;
                    run_face = face;
                }
                if run.is_empty() {
                    run_col = col;
                }
                run.push_str(text);
                if lone {
                    flush(&mut run, run_col, run_color, run_face);
                    run_col = col + if cell.is_wide() { 2 } else { 1 };
                }
            }
            flush(&mut run, run_col, run_color, run_face);
            if let Some((ld, c0, c1, _)) = hovered_link.as_ref() {
                if *ld == d && c1 > c0 {
                    let x0 = inner.left() + *c0 as f32 * cw;
                    let x1 = inner.left() + *c1 as f32 * cw;
                    painter.hline(x0..=x1, ty + glyph_h - 1.0, egui::Stroke::new(1.2, st::ACCENT_FG));
                }
            }
        }

        // ---- Cursor: glyph-height block (or the bar/underline the program asks for),
        // fading in and out; it stops blinking after 10 s without typing (TE-3, TE-4).
        let cursor_y = cursor_d.and_then(row_y);
        let cursor_row_shown = cursor_y.is_some() && live_prompt.map(|p| cursor_abs < p).unwrap_or(true);
        // A program redrawing the lines above its output (progress bars): the cursor
        // would jump between them on every frame, so it waits until the output settles.
        let redrawing = !alt && cursor_abs < end_abs && o.now - self.last_output < 0.4 && self.last_input <= self.last_output;
        if redrawing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(400));
        }
        if !screen.hide_cursor() && cursor_row_shown && !redrawing {
            let y = cursor_y.unwrap();
            let x = inner.left() + cur_c as f32 * cw;
            let idle = o.now - self.last_input.max(self.last_output);
            let blinking = o.blink && self.has_focus && idle < 10.0;
            let alpha = if blinking {
                let phase = (idle * std::f64::consts::TAU / 1.1).cos() as f32;
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
                0.3 + 0.7 * (0.5 + 0.5 * phase)
            } else {
                1.0
            };
            let col = theme.cursor;
            let gy = y + text_dy;
            use vt100::CursorStyle as Cs;
            let shape = screen.cursor_style();
            if !self.has_focus {
                let r = Rect::from_min_size(Pos2::new(x, gy), Vec2::new(cw, glyph_h));
                painter.rect_stroke(r, 2.0, egui::Stroke::new(1.0, col.gamma_multiply(0.7)), egui::StrokeKind::Inside);
            } else if matches!(shape, Cs::BlinkVerticalBar | Cs::SteadyVerticalBar) {
                painter.rect_filled(Rect::from_min_size(Pos2::new(x, gy), Vec2::new(2.0, glyph_h)), 1.0, col.gamma_multiply(alpha));
            } else if matches!(shape, Cs::BlinkUnderline | Cs::SteadyUnderline) {
                painter.rect_filled(Rect::from_min_size(Pos2::new(x, gy + glyph_h - 2.0), Vec2::new(cw, 2.0)), 1.0, col.gamma_multiply(alpha));
            } else {
                let r = Rect::from_min_size(Pos2::new(x, gy), Vec2::new(cw, glyph_h));
                painter.rect_filled(r, 2.0, col.gamma_multiply(alpha));
                if alpha > 0.6 {
                    if let Some(cell) = screen.cell(cur_r, cur_c) {
                        let t = cell.contents();
                        if !t.is_empty() {
                            painter.text(Pos2::new(x, gy), egui::Align2::LEFT_TOP, t, font.clone(), theme.bg);
                        }
                    }
                }
            }
        }

        if self.has_focus && !o.keys_to_editor {
            if let Some(y) = cursor_y {
                let to_global = ui.ctx().layer_transform_to_global(ui.layer_id()).unwrap_or_default();
                let cursor_rect = Rect::from_min_size(Pos2::new(inner.left() + cur_c as f32 * cw, y + text_dy), Vec2::new(cw.max(2.0), glyph_h));
                ui.output_mut(|po| {
                    po.ime = Some(egui::output::IMEOutput {
                        purpose: egui::IMEPurpose::Normal,
                        rect: to_global * inner,
                        cursor_rect: to_global * cursor_rect,
                        should_interrupt_composition: false,
                    });
                });
                if !self.ime_preedit.is_empty() {
                    let g = painter.layout_no_wrap(self.ime_preedit.clone(), font.clone(), theme.fg);
                    let pre_rect = Rect::from_min_size(Pos2::new(inner.left() + cur_c as f32 * cw, y), Vec2::new(g.size().x.max(cw), rh));
                    painter.rect_filled(pre_rect, 2.0, st::mix(theme.bg, theme.fg, 0.16));
                    painter.galley(Pos2::new(pre_rect.left(), y + text_dy), g, theme.fg);
                    painter.hline(pre_rect.x_range(), y + text_dy + glyph_h - 1.0, egui::Stroke::new(1.0, theme.cursor));
                }
            }
        }

        // ---- Block chrome: metadata, sticky header, hover toolbar, failure footer.
        for &(bi, card, _, bot_vis) in &cards {
            let b = &self.blocks[bi];
            let is_hov = hovered == Some(bi);
            let fill = block_bg(b.failed(), is_hov);
            let head_d = head_of(bi);
            let folded = head_d.map(|d| matches!(lines[d], Line::Fold(_))).unwrap_or(false);
            // Sticky header when the command row scrolled out of view (§4.6).
            let cmd_row_y = head_d.and_then(row_y);
            let header_y = match cmd_row_y {
                Some(y) if y >= clip.top() => y,
                _ if sticky(head_d, &card) => {
                    let bar = Rect::from_min_max(egui::pos2(card.left(), clip.top()), egui::pos2(card.right(), clip.top() + rh + 8.0));
                    // On glass the block's fill is see-through: cover the rows under the bar first.
                    if theme.glass_on() {
                        painter.rect_filled(bar, 0.0, st::bg_cover());
                    }
                    painter.rect_filled(bar, 0.0, fill);
                    painter.hline(bar.x_range(), bar.bottom(), card_stroke);
                    let g = painter.layout_no_wrap(b.command.clone(), st::term_font(o.font_size, true, false), theme.fg);
                    painter.galley(egui::pos2(inner.left(), bar.top() + 4.0 + text_dy), g, theme.fg);
                    bar.top() + 4.0
                }
                _ => card.top() + BLOCK_PAD_T,
            };
            // A folded header cut off at the top shows no status beside the missing text.
            let cut = folded && cmd_row_y.is_some_and(|y| y < clip.top() - 0.5);
            if !cut && (header_y >= clip.top() - 1.0 || is_hov) {
                // Right of the command row: quiet status text, and the block's actions on hover.
                let hy = header_y.max(clip.top() + 2.0);
                let cy = hy + rh / 2.0;
                let small = st::ui_font(st::TS_SMALL);
                // Right to left: duration · exit code · output lines (folded) · risk · AI (unfolded;
                // a folded header has its badge on the left).
                let mut items: Vec<(String, Color32)> = vec![];
                if let Some(d) = b.duration(o.now) {
                    let label = if d < 1.0 { format!("{} ms", (d * 1000.0).round().max(1.0)) } else { crate::app::secs_label(d) };
                    items.push((label, st::TEXT_TERTIARY));
                }
                if b.running() {
                    items.push(("running".into(), st::TEXT_SECONDARY));
                } else if b.failed() {
                    items.push((format!("exit {}", b.exit.unwrap_or(1)), st::DANGER_FG));
                }
                if folded {
                    let n = self.output_lines(b, end_abs);
                    let label = match n {
                        0 => "no output".to_string(),
                        1 => "1 line".to_string(),
                        n => format!("{n} lines"),
                    };
                    items.push((label, st::TEXT_TERTIARY));
                }
                // Only destructive commands are flagged on their block (every `sudo` is
                // "caution", and the editor already said so before it ran).
                if let Some(d) = crate::danger::assess(&b.command).filter(|d| d.severity.needs_confirm()) {
                    items.push((d.severity.label().to_lowercase(), st::DANGER_FG));
                }
                if b.ai && !folded {
                    items.push(("AI".into(), st::TEXT_TERTIARY));
                }
                let laid: Vec<_> = items.into_iter().map(|(t, c)| (painter.layout_no_wrap(t, small.clone(), c), c)).collect();
                let gap = 12.0;
                let meta_w: f32 = laid.iter().map(|(g, _)| g.size().x + gap).sum();
                // Hover actions: icons, plus Explain / Fix on a failed block without its footer.
                let failed_extra = o.ai && is_hov && b.failed() && footer_block != Some(b.id);
                let mut icons: Vec<(Icon, &str, BlockAction)> = vec![
                    (Icon::Copy, "Copy command", BlockAction::CopyCommand),
                    (Icon::File, "Copy output", BlockAction::CopyOutput),
                    (Icon::Chat, "Ask AI about this block", BlockAction::AskAi),
                    (Icon::Refresh, "Run again", BlockAction::Rerun),
                ];
                if !o.ai {
                    icons.retain(|i| i.2 != BlockAction::AskAi);
                }
                if b.table.is_some() && !folded {
                    icons.insert(0, if b.raw { (Icon::Grid, "Show as a table", BlockAction::ToggleRaw) } else { (Icon::Terminal, "Show the raw output", BlockAction::ToggleRaw) });
                }
                let texts: Vec<(&str, &str, BlockAction)> = if failed_extra { vec![("Explain", "Explain this error with AI", BlockAction::Explain), ("Fix", "Let the agent find the cause and fix it", BlockAction::Fix)] } else { vec![] };
                let text_gs: Vec<_> = texts.iter().map(|t| painter.layout_no_wrap(t.0.to_string(), st::sb(st::TS_SMALL), st::TEXT_SECONDARY)).collect();
                let bw = 24.0;
                let act_w = if is_hov { bw * icons.len() as f32 + text_gs.iter().map(|g| g.size().x + 16.0).sum::<f32>() + 8.0 } else { 0.0 };
                let right = card.right() - 16.0;
                let total = meta_w + act_w;
                if total > 0.0 {
                    // Backdrop so long commands don't run under the status and actions.
                    let back = Rect::from_min_max(egui::pos2(right - total - 8.0, hy - 2.0), egui::pos2(right + 4.0, hy + rh + 2.0));
                    painter.rect_filled(back, 0.0, fill);
                }
                if folded && cmd_row_y.is_some_and(|y| y >= clip.top()) {
                    // Folded header: status · AI badge · first command (+N more).
                    let gc = egui::pos2(inner.left() + 6.0, cy);
                    if b.running() {
                        crate::chrome::spinner(&painter, gc, 5.0, st::AI_FG, o.now);
                    } else if b.failed() {
                        st::paint_icon(&painter, Rect::from_center_size(gc, Vec2::splat(13.0)), Icon::Close, st::DANGER_FG);
                    } else {
                        st::paint_icon(&painter, Rect::from_center_size(gc, Vec2::splat(14.0)), Icon::Check, st::SUCCESS);
                    }
                    let mut x = inner.left() + 20.0;
                    if b.ai {
                        let g = painter.layout_no_wrap("AI".into(), st::sb(st::TS_MICRO), st::AI_FG);
                        let badge = Rect::from_min_size(egui::pos2(x, cy - 8.0), Vec2::new(g.size().x + 10.0, 16.0));
                        painter.rect_filled(badge, st::R_XS, st::ai_soft_bg());
                        painter.galley(egui::pos2(badge.left() + 5.0, cy - g.size().y / 2.0), g, st::AI_FG);
                        x = badge.right() + 8.0;
                    }
                    let (first, n_more) = chain_head(&b.command);
                    let more = (n_more > 0).then(|| painter.layout_no_wrap(format!("+{n_more} more"), small.clone(), st::TEXT_TERTIARY));
                    let limit = right - total - 12.0 - more.as_ref().map(|g| g.size().x + 10.0).unwrap_or(0.0);
                    let max_chars = ((limit - x) / cw).floor().max(1.0) as usize;
                    let text = if first.chars().count() > max_chars { first.chars().take(max_chars.saturating_sub(1)).collect::<String>() + "…" } else { first };
                    let g = painter.layout_no_wrap(text, st::term_font(o.font_size, true, false), theme.fg);
                    let w = g.size().x;
                    painter.galley(egui::pos2(x, hy + text_dy), g, theme.fg);
                    if let Some(mg) = more {
                        painter.galley(egui::pos2(x + w + 10.0, cy - mg.size().y / 2.0), mg, st::TEXT_TERTIARY);
                    }
                }
                let mut x = right;
                for (g, c) in laid {
                    let w = g.size().x;
                    painter.galley(egui::pos2(x - w, cy - g.size().y / 2.0), g, c);
                    x -= w + gap;
                }
                if is_hov {
                    x -= 4.0;
                    let mut k = 0;
                    for (icon, tip, act) in icons.into_iter().rev() {
                        let r = Rect::from_min_size(egui::pos2(x - bw, cy - bw / 2.0), Vec2::splat(bw));
                        let br = ui.interact(r, id.with(("blk", b.id, k)), Sense::click());
                        let h = br.hovered();
                        if h {
                            painter.rect_filled(r, st::R_SM, st::BG_HOVER);
                        }
                        st::paint_icon(&painter, Rect::from_center_size(r.center(), Vec2::splat(14.0)), icon, if h { st::TEXT_PRIMARY } else { st::TEXT_TERTIARY });
                        if br.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            out.block_action = Some((b.id, act));
                        }
                        x -= bw;
                        k += 1;
                    }
                    for ((_, tip, act), g) in texts.into_iter().zip(text_gs).rev() {
                        let w = g.size().x + 16.0;
                        let r = Rect::from_min_size(egui::pos2(x - w, cy - bw / 2.0), Vec2::new(w, bw));
                        let br = ui.interact(r, id.with(("blk", b.id, k)), Sense::click());
                        let h = br.hovered();
                        if h {
                            painter.rect_filled(r, st::R_SM, st::BG_HOVER);
                        }
                        painter.galley_with_override_text_color(egui::pos2(r.left() + 8.0, cy - g.size().y / 2.0), g, if h { st::TEXT_PRIMARY } else { st::TEXT_SECONDARY });
                        if br.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            out.block_action = Some((b.id, act));
                        }
                        x -= w;
                        k += 1;
                    }
                }
            }
            // Failure footer of the newest failed block: Explain · Fix · ×, as plain text
            // buttons under the output (the exit code is already in the header).
            if bot_vis && Some(b.id) == footer_block {
                let fy = card.bottom() - BLOCK_PAD_B - FOOTER_H + 2.0;
                let fr = Rect::from_min_max(egui::pos2(inner.left() - 8.0, fy), egui::pos2(card.right() - 16.0, fy + FOOTER_H - 4.0));
                if fr.bottom() <= clip.bottom() + 1.0 {
                    let mut acts = None;
                    ui.scope_builder(egui::UiBuilder::new().max_rect(fr).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if st::btn(st::Kind::Ghost, "Explain").small().tip("Explain this error with AI").ui(ui).clicked() {
                            acts = Some(BlockAction::Explain);
                        }
                        if st::btn(st::Kind::Ghost, "Fix").small().tip("Let the agent find the cause and fix it").ui(ui).clicked() {
                            acts = Some(BlockAction::Fix);
                        }
                        if st::btn(st::Kind::Ghost, "").icon(Icon::Close).small().tip("Dismiss").ui(ui).clicked() {
                            acts = Some(BlockAction::Dismiss);
                        }
                    });
                    if let Some(a) = acts {
                        out.block_action = Some((b.id, a));
                    }
                }
            }
        }

        // Fold chevrons in the left gutter: ▸ on a folded header, ▾ on an unfolded block's command line.
        for (k, (_, bi, _, cy)) in toggles.iter().enumerate() {
            // Only for a whole row: one cut off at the top has no text beside it.
            if *cy - rh / 2.0 < clip.top() - 0.5 || *cy > clip.bottom() {
                continue;
            }
            let is_fold = self.blocks[*bi].is_collapsed();
            let hot = toggle_hov == Some(k);
            let col = if hot { st::TEXT_PRIMARY } else if is_fold || hovered == Some(*bi) { st::TEXT_TERTIARY } else { st::TEXT_DISABLED };
            let c = egui::pos2(inner.left() - 11.0, *cy);
            st::paint_icon(&painter, Rect::from_center_size(c, Vec2::splat(12.0)), if is_fold { Icon::ChevronRight } else { Icon::ChevronDown }, col);
        }

        // ---- Overlay scroll bar (TE-6) with red ticks for failed blocks.
        // Its range is the whole timeline in lines: rows, folded headers and card rows.
        let track = Rect::from_min_max(Pos2::new(rect.right() - 14.0, rect.top() + 6.0), Pos2::new(rect.right() - 4.0, view_bottom));
        let bar_resp = ui.interact(track, id.with("sb"), Sense::click_and_drag());
        let wide = bar_resp.hovered() || bar_resp.dragged();
        if !alt && (scrolled || ui.rect_contains_pointer(clip) || wide) {
            let live = self.live_row(&placed, end_abs);
            let (total, below) = (count_from_top(&folds, &placed, ev, live, i64::MAX), self.lines_below(&folds, &placed, end_abs));
            let range = total.saturating_sub(page);
            if range > 0 {
                let tw = if wide { 10.0 } else { 6.0 };
                let tr = Rect::from_min_max(Pos2::new(track.right() - tw, track.top()), track.max);
                let h = (tr.height() * page as f32 / total as f32).max(28.0).min(tr.height());
                let frac_from_bottom = (below.min(range)) as f32 / range as f32;
                let bottom = tr.bottom() - (tr.height() - h) * frac_from_bottom;
                let thumb = Rect::from_min_max(Pos2::new(tr.left(), bottom - h), Pos2::new(tr.right(), bottom));
                if wide {
                    painter.rect_filled(tr, tw / 2.0, Color32::from_white_alpha(10));
                }
                // Failed blocks as ticks (a block mini-map), at their line in the timeline.
                for b in self.blocks.iter().filter(|b| b.failed() && b.prompt_abs >= ev) {
                    let above = count_from_top(&folds, &placed, ev, live, b.prompt_abs);
                    let f = (above as f32 / total as f32).clamp(0.0, 1.0);
                    let yy = tr.top() + f * tr.height();
                    painter.rect_filled(Rect::from_min_max(Pos2::new(tr.left() - 1.0, yy - 1.0), Pos2::new(tr.right() + 1.0, yy + 1.0)), 1.0, st::DANGER_FG.gamma_multiply(0.8));
                }
                painter.rect_filled(thumb, tw / 2.0, Color32::from_white_alpha(if wide { 70 } else { 46 }));
                if bar_resp.dragged() || bar_resp.clicked() {
                    if let Some(p) = bar_resp.interact_pointer_pos() {
                        let f = ((tr.bottom() - p.y - h / 2.0) / (tr.height() - h).max(1.0)).clamp(0.0, 1.0);
                        let wanted = (f * range as f32).round() as i32;
                        let live = (self.live_row(&placed, end_abs), None);
                        self.set_pos(step_pos(&folds, &placed, live, wanted), &folds, &placed);
                        ui.ctx().request_repaint();
                    }
                }
            }
        }
        // "Jump to latest" floating pill above the editor (§4.6); "AI needs you" when an
        // approval waits below the view.
        if self.scrolled() && !alt {
            // Lines below the view, a folded block counting as one, a card as its rows.
            let below = self.lines_below(&folds, &placed, end_abs);
            let (label, icon, tone) = match o.attention {
                Some(t) => (t.to_string(), Icon::Shield, st::WARNING),
                None => (format!("Jump to latest  ·  {below} lines"), Icon::Download, st::TEXT_SECONDARY),
            };
            let g = painter.layout_no_wrap(label, st::ui_font(st::TS_SMALL), st::TEXT_PRIMARY);
            let w = g.size().x + 40.0;
            let pill = Rect::from_min_size(Pos2::new(rect.center().x - w / 2.0, view_bottom - 38.0), Vec2::new(w, 28.0));
            let jr = ui.interact(pill, id.with("jump"), Sense::click());
            let fill = if jr.hovered() { st::mix(st::bg_popup(), Color32::WHITE, 0.04) } else { st::bg_popup() };
            painter.add(st::SHADOW_POPUP.as_shape(pill, egui::CornerRadius::same(14)));
            painter.rect_filled(pill, 14.0, fill);
            let stroke = if o.attention.is_some() { egui::Stroke::new(1.0, st::WARNING.gamma_multiply(0.5)) } else { st::stroke_default() };
            painter.rect_stroke(pill, 14.0, stroke, egui::StrokeKind::Inside);
            st::paint_icon(&painter, Rect::from_min_size(Pos2::new(pill.left() + 12.0, pill.center().y - 7.0), Vec2::splat(14.0)), icon, tone);
            painter.galley(Pos2::new(pill.left() + 30.0, pill.center().y - g.size().y / 2.0), g, st::TEXT_PRIMARY);
            if jr.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.to_live();
            }
        }
        // ---- Floating search bar (Ctrl+Shift+F / Cmd+F) in top-right of the terminal view.
        if let Some(sr) = search_bar_rect {
            self.paint_search_bar(ui, id, sr, o.now);
        }
        out.hovered_block = hovered.map(|i| self.blocks[i].id);
        out.response = Some(resp);
        out
    }

    fn paint_search_bar(&mut self, ui: &mut egui::Ui, term_id: egui::Id, bar_rect: Rect, now: f64) {
        use crate::style as st;
        let search_id = term_id.with("search_input");
        let p = ui.painter();
        p.add(st::SHADOW_POPUP.as_shape(bar_rect, egui::CornerRadius::same(st::R_MD)));
        p.rect_filled(bar_rect, st::R_MD, st::bg_popup());
        p.rect_stroke(bar_rect, st::R_MD, st::stroke_default(), egui::StrokeKind::Inside);

        let mut close_now = false;
        let mut go_next = false;
        let mut go_prev = false;
        let mut query_changed = false;

        let focused = ui.ctx().memory(|m| m.has_focus(search_id));
        if focused {
            ui.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                    close_now = true;
                } else if i.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter) {
                    go_prev = true;
                } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                    go_next = true;
                }
            });
        }

        let inner_bar = bar_rect.shrink2(Vec2::new(8.0, 4.0));
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(inner_bar).layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                st::icon(ui, Icon::Search, 13.0, st::TEXT_TERTIARY);
                let te_w = (ui.available_width() - 122.0).max(60.0);
                let te = egui::TextEdit::singleline(&mut self.search_query)
                    .id(search_id)
                    .frame(egui::Frame::NONE)
                    .font(st::ui_font(st::TS_SMALL))
                    .hint_text(egui::RichText::new("Find in output…").size(st::TS_SMALL).color(st::TEXT_DISABLED))
                    .desired_width(te_w);
                let r = ui.add(te);
                if self.search_focus {
                    self.search_focus = false;
                    r.request_focus();
                }
                if r.changed() {
                    query_changed = true;
                }
                let count_text = if self.search_query.is_empty() {
                    String::new()
                } else if self.search_matches.is_empty() {
                    "0/0".to_string()
                } else {
                    format!("{}/{}", self.search_current + 1, self.search_matches.len())
                };
                let count_col = if !self.search_query.is_empty() && self.search_matches.is_empty() {
                    st::DANGER_FG
                } else {
                    st::TEXT_TERTIARY
                };
                ui.label(egui::RichText::new(count_text).size(st::TS_MICRO).color(count_col));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if st::btn(st::Kind::Ghost, "").icon(Icon::Close).small().tip("Close (Esc)").ui(ui).clicked() {
                        close_now = true;
                    }
                    if st::btn(st::Kind::Ghost, "").icon(Icon::ChevronDown).small().tip("Next match (Enter)").ui(ui).clicked() {
                        go_next = true;
                    }
                    if st::btn(st::Kind::Ghost, "").icon(Icon::Up).small().tip("Previous match (Shift+Enter)").ui(ui).clicked() {
                        go_prev = true;
                    }
                });
            },
        );

        if query_changed {
            self.search_anchor = None;
            self.search_scanned_until = None;
            self.search_dirty = true;
            self.update_search_at(now);
            if !self.search_matches.is_empty() {
                self.scroll_to_match(self.search_current);
            }
        }
        if go_prev {
            self.search_prev();
        } else if go_next {
            self.search_next();
        }
        if close_now {
            self.close_search();
            ui.ctx().memory_mut(|m| m.request_focus(term_id));
        }
    }

    fn link_at_cell(&self, abs_row: i64, col: u16, row: &[vt100::Cell]) -> Option<(u16, u16, String)> {
        // 1. Explicit OSC 8 hyperlinks take precedence.
        for l in self.osc8_links.iter().rev() {
            let after_start = abs_row > l.start_abs || (abs_row == l.start_abs && col >= l.start_col);
            let before_end = abs_row < l.end_abs || (abs_row == l.end_abs && col < l.end_col);
            if after_start && before_end {
                let c0 = if abs_row == l.start_abs { l.start_col } else { 0 };
                let c1 = if abs_row == l.end_abs { l.end_col } else { self.cols };
                return Some((c0, c1, l.url.clone()));
            }
        }
        // 2. Auto-detect http:// / https:// URLs on this row.
        let mut text = String::with_capacity(row.len());
        let mut col_of_char: Vec<u16> = Vec::with_capacity(row.len());
        for (c_idx, cell) in row.iter().enumerate() {
            if cell.is_wide_continuation() {
                continue;
            }
            let t = cell.contents();
            if t.is_empty() {
                text.push(' ');
                col_of_char.push(c_idx as u16);
            } else {
                for ch in t.chars() {
                    text.push(ch);
                    col_of_char.push(c_idx as u16);
                }
            }
        }
        for (start_ch, end_ch, url) in find_urls_in_line(&text) {
            let c0 = *col_of_char.get(start_ch)?;
            let c1 = col_of_char.get(end_ch).copied().unwrap_or_else(|| col_of_char.last().map(|c| c + 1).unwrap_or(c0 + 1));
            if col >= c0 && col < c1 {
                return Some((c0, c1, url));
            }
        }
        None
    }

    fn handle_input(&mut self, ui: &mut egui::Ui, out: &mut TermOutput) {
        let app_cursor = self.parser.screen().application_cursor();
        let bracketed = self.parser.screen().bracketed_paste();
        let events = ui.input(|i| i.events.clone());
        let now = ui.input(|i| i.time);
        // Text selected in an AI card: Ctrl+C copies that (egui does), never ^C.
        let card_text = label_selected(ui.ctx());
        for ev in events {
            match ev {
                egui::Event::Text(t) => {
                    self.ime_preedit.clear();
                    out.send.extend_from_slice(t.as_bytes());
                }
                egui::Event::Ime(ime) => match ime {
                    egui::ImeEvent::Preedit { text, .. } => {
                        self.ime_preedit = text;
                    }
                    egui::ImeEvent::Commit(text) => {
                        self.ime_preedit.clear();
                        if !text.is_empty() {
                            out.send.extend_from_slice(text.as_bytes());
                        }
                    }
                    _ => {}
                },
                egui::Event::Paste(t) => paste_bytes(&mut out.send, &t, bracketed),
                egui::Event::Copy if card_text => {}
                egui::Event::Copy => {
                    if let Some(t) = self.selection_text() {
                        ui.ctx().copy_text(t);
                        self.clear_selection();
                        out.copied = true;
                    } else if let Some(b) = self.selected_block {
                        // A selected block: Ctrl+C copies it (Warp-style).
                        out.block_action = Some((b, BlockAction::CopyOutput));
                    } else {
                        out.send.push(0x03);
                    }
                }
                egui::Event::Cut => out.send.push(0x18),
                egui::Event::Key { key: egui::Key::Escape, pressed: true, .. } if self.selected_block.is_some() => {
                    self.selected_block = None;
                }
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    if let Some(b) = key_bytes(key, modifiers, app_cursor) {
                        out.send.extend_from_slice(&b);
                    }
                }
                _ => {}
            }
        }
        if !out.send.is_empty() {
            self.last_input = now;
            self.selected_block = None;
            self.to_live();
        }
    }
}

/// Text is selected in a label (an AI card's text): Ctrl+C belongs to it.
pub fn label_selected(ctx: &egui::Context) -> bool {
    ctx.plugin_opt::<egui::text_selection::LabelSelectionState>().is_some_and(|p| p.lock().has_selection())
}

/// Height of one view line for these settings (as `Terminal::show` lays it out).
pub fn row_height(ctx: &egui::Context, font_size: f32, line_height: f32) -> f32 {
    let font = crate::style::term_font(font_size, false, false);
    let glyph_h = ctx.fonts_mut(|f| f.row_height(&font));
    (glyph_h * line_height.clamp(1.0, 2.0)).round()
}

/// Left edge of the terminal's text inside its rect (AI cards line up with it).
pub const TEXT_LEFT: f32 = PAD_L;

/// Where the next CSI 2 J or CSI 3 J starts in `b`.
fn find_clear(b: &[u8]) -> Option<usize> {
    b.windows(4).position(|w| w == b"\x1b[3J" || w == b"\x1b[2J")
}

fn is_clear_prefix(b: &[u8]) -> bool {
    matches!(b, b"\x1b" | b"\x1b[" | b"\x1b[2" | b"\x1b[3")
}

fn trailing_clear_prefix(b: &[u8]) -> &[u8] {
    for len in (1..=3.min(b.len())).rev() {
        let tail = &b[b.len() - len..];
        if is_clear_prefix(tail) {
            return tail;
        }
    }
    &[]
}

/// Encodes a mouse event for xterm mouse protocols (Default/X10, UTF-8, and SGR 1006).
pub(crate) fn encode_mouse(
    encoding: vt100::MouseProtocolEncoding,
    button: u8,
    col: u16,
    row: u16,
    press: bool,
    modifiers: egui::Modifiers,
) -> Option<Vec<u8>> {
    let mut cb = button;
    if modifiers.shift {
        cb |= 4;
    }
    if modifiers.alt {
        cb |= 8;
    }
    if modifiers.ctrl {
        cb |= 16;
    }
    let cx = col as usize + 1;
    let cy = row as usize + 1;
    match encoding {
        vt100::MouseProtocolEncoding::Sgr => {
            let end = if press { 'M' } else { 'm' };
            Some(format!("\x1b[<{cb};{cx};{cy}{end}").into_bytes())
        }
        vt100::MouseProtocolEncoding::Default => {
            let b = if press { cb } else { (cb & !3) | 3 };
            let x = cx.min(223) as u8;
            let y = cy.min(223) as u8;
            Some(vec![0x1b, b'[', b'M', 32u8.saturating_add(b), 32 + x, 32 + y])
        }
        vt100::MouseProtocolEncoding::Utf8 => {
            let b = if press { cb } else { (cb & !3) | 3 };
            let mut out = vec![0x1b, b'[', b'M', 32u8.saturating_add(b)];
            let mut buf = [0u8; 4];
            for v in [cx.min(2015), cy.min(2015)] {
                let ch = char::from_u32((32 + v) as u32)?;
                out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
            }
            Some(out)
        }
    }
}

/// Finds auto-detected `http://` and `https://` URLs in `line`, returning
/// `(start_char_index, end_char_index_exclusive, url)`.
pub(crate) fn find_urls_in_line(line: &str) -> Vec<(usize, usize, String)> {
    if !line.contains("http://") && !line.contains("https://") {
        return vec![];
    }
    let mut out = Vec::new();
    let mut scan = 0usize;
    while scan < line.len() {
        let next_https = line[scan..].find("https://");
        let next_http = line[scan..].find("http://");
        let rel = match (next_https, next_http) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => break,
        };
        let byte_start = scan + rel;
        let rest = &line[byte_start..];
        let mut byte_len = rest
            .find(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '\'' | '`' | '{' | '}' | '|' | '^' | '\\'))
            .unwrap_or(rest.len());
        // Trim trailing sentence punctuation and unmatched closing brackets.
        loop {
            let candidate = &rest[..byte_len];
            let Some(last) = candidate.chars().last() else { break };
            let trim = match last {
                '.' | ',' | ';' | ':' | '!' | '?' => true,
                ')' => candidate.matches(')').count() > candidate.matches('(').count(),
                ']' => candidate.matches(']').count() > candidate.matches('[').count(),
                _ => false,
            };
            if trim {
                byte_len -= last.len_utf8();
            } else {
                break;
            }
        }
        let url = &rest[..byte_len];
        let min_len = if url.starts_with("https://") { 9 } else { 8 };
        if url.len() >= min_len && is_safe_url(url) {
            let start_ch = line[..byte_start].chars().count();
            let end_ch = start_ch + url.chars().count();
            out.push((start_ch, end_ch, url.to_string()));
        }
        scan = byte_start + byte_len.max(7);
    }
    out
}

/// How the terminal should be drawn this frame.
pub struct ViewOpts<'a> {
    pub theme: &'a Theme,
    pub font_size: f32,
    pub line_height: f32,
    pub blink: bool,
    pub now: f64,
    /// Height at the bottom covered by the pinned editor (the grid scrolls above it).
    pub reserve_bottom: f32,
    /// Don't draw the live prompt rows (the pinned editor stands in for them).
    pub hide_live_prompt: bool,
    /// Keys go to the pinned editor instead of the shell.
    pub keys_to_editor: bool,
    /// The error line the error watch found (shown in the failed block).
    pub error_hint: Option<&'a str>,
    /// Draw this block as hovered (screenshots can't move the pointer).
    pub force_hover: Option<u64>,
    /// The terminal is the active pane (it may take focus and read keys).
    pub active: bool,
    /// Allow OSC 52 clipboard writes when this terminal is active.
    pub osc52_clipboard: bool,
    /// Something below the view waits for the person (the "Jump to latest" pill says this instead).
    pub attention: Option<&'a str>,
    /// AI mode: blocks offer Explain / Fix / Ask AI. Off in Shell mode (no AI there).
    pub ai: bool,
    /// The block another thread's agent is running (dotted border; crosstalk.rs).
    pub remote_block: Option<u64>,
}

/// What a block's buttons asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockAction {
    CopyCommand,
    CopyOutput,
    AskAi,
    Rerun,
    Explain,
    Fix,
    Dismiss,
    /// Table ⇄ the program's own output (blockfmt.rs).
    ToggleRaw,
}

/// Case-insensitive substring check for ASCII bytes (`needle` must already be lowercase ASCII).
fn contains_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle))
}

/// Appends logical matches (each a non-empty list of per-row spans) to `matches` and `spans`.
fn push_search_matches(
    matches: &mut Vec<(i64, u16, u16)>,
    spans: &mut Vec<(i64, u16, u16, usize)>,
    collected: Vec<Vec<(i64, u16, u16)>>,
) {
    for row_spans in collected {
        let Some(&first) = row_spans.first() else { continue };
        let mi = matches.len();
        matches.push(first);
        for (abs, c0, c1) in row_spans {
            spans.push((abs, c0, c1, mi));
        }
    }
}

/// Splits `rows` into logical soft-wrapped runs, scans them newest-first, and appends
/// matches (in newest-first order) to `collected` up to `cap`.
fn collect_runs_newest_first(
    rows: &[(i64, String, bool)],
    needle: &str,
    cols: u16,
    cap: usize,
    collected: &mut Vec<Vec<(i64, u16, u16)>>,
) {
    if rows.is_empty() || needle.is_empty() || collected.len() >= cap {
        return;
    }
    let mut runs: Vec<std::ops::Range<usize>> = Vec::new();
    let mut i = 0usize;
    while i < rows.len() {
        let start = i;
        while i < rows.len() {
            let wrapped = rows[i].2;
            i += 1;
            if !wrapped {
                break;
            }
        }
        runs.push(start..i);
    }
    let needle_ascii = needle.is_ascii();
    let mut scratch = String::new();
    for range in runs.into_iter().rev() {
        if collected.len() >= cap {
            break;
        }
        let run = &rows[range];
        if run.iter().all(|(_, l, _)| l.trim().is_empty()) {
            continue;
        }
        let maybe_hit = if run.len() == 1 {
            let line = &run[0].1;
            if line.contains("7717") {
                true
            } else if needle_ascii && line.is_ascii() {
                contains_ascii_ci(line.as_bytes(), needle.as_bytes())
            } else {
                line.to_lowercase().contains(needle)
            }
        } else {
            scratch.clear();
            for (_, l, _) in run {
                scratch.push_str(l);
            }
            if scratch.contains("7717") {
                true
            } else if needle_ascii && scratch.is_ascii() {
                contains_ascii_ci(scratch.as_bytes(), needle.as_bytes())
            } else {
                scratch.to_lowercase().contains(needle)
            }
        };
        if !maybe_hit {
            continue;
        }
        let run_matches = match_wrapped_run(run, needle, cols);
        for row_spans in run_matches.into_iter().rev() {
            collected.push(row_spans);
            if collected.len() >= cap {
                break;
            }
        }
    }
}

/// Finds all case-insensitive occurrences of `needle` (already lowercased) in a single
/// soft-wrapped logical run of rows, stripping hidden shell-integration marker text
/// (`HIDDEN`) and mapping every match back to per-row `(abs_row, col_start, col_end)` spans
/// using `unicode-width` display widths matching `vt100`.
fn match_wrapped_run(run: &[(i64, String, bool)], needle: &str, cols: u16) -> Vec<Vec<(i64, u16, u16)>> {
    let mut raw = String::new();
    let mut raw_char_cells: Vec<(i64, u16, u16)> = Vec::new();
    for &(abs, ref line, _) in run {
        let mut col = 0u16;
        let mut last_cell: Option<(u16, u16)> = None;
        for ch in line.chars() {
            raw.push(ch);
            let w = crate::blockfmt::char_width(ch) as u16;
            if w == 0 {
                let (c0, c1) = last_cell.unwrap_or((col.min(cols), col.min(cols)));
                raw_char_cells.push((abs, c0, c1));
            } else {
                let c0 = col.min(cols);
                let c1 = col.saturating_add(w).min(cols);
                last_cell = Some((c0, c1));
                raw_char_cells.push((abs, c0, c1));
                col = col.saturating_add(w);
            }
        }
    }
    let mut hidden_char: Vec<bool> = vec![false; raw_char_cells.len()];
    if raw.contains("7717") {
        for pat in HIDDEN {
            let mut from = 0usize;
            while let Some(pos) = raw[from..].find(pat) {
                let b_start = from + pos;
                let c_start = raw[..b_start].chars().count();
                let c_len = pat.chars().count();
                for h in hidden_char.iter_mut().skip(c_start).take(c_len) {
                    *h = true;
                }
                from = b_start + pat.len();
            }
        }
    }
    let mut lower = String::with_capacity(raw.len());
    let mut lower_entries: Vec<(usize, (i64, u16, u16))> = Vec::with_capacity(raw_char_cells.len());
    let mut in_hidden = false;
    for ((ch, cell), is_hidden) in raw.chars().zip(raw_char_cells).zip(hidden_char) {
        if is_hidden {
            if !in_hidden {
                // Separate text around stripped markers so adjacent pieces never merge into a fake hit.
                lower_entries.push((lower.len(), (0, 0, 0)));
                lower.push('\0');
                in_hidden = true;
            }
            continue;
        }
        in_hidden = false;
        for lc in ch.to_lowercase() {
            lower_entries.push((lower.len(), cell));
            lower.push(lc);
        }
    }
    let mut out: Vec<Vec<(i64, u16, u16)>> = Vec::new();
    let mut from = 0usize;
    while let Some(pos) = lower[from..].find(needle) {
        let b_start = from + pos;
        let b_end = b_start + needle.len();
        let i_start = lower_entries.partition_point(|&(b, _)| b < b_start);
        let i_end = lower_entries.partition_point(|&(b, _)| b < b_end);
        let mut spans: Vec<(i64, u16, u16)> = Vec::new();
        for &(_, (abs, c0, c1)) in &lower_entries[i_start..i_end] {
            if c1 <= c0 {
                continue;
            }
            if let Some(last) = spans.last_mut().filter(|s| s.0 == abs) {
                last.1 = last.1.min(c0);
                last.2 = last.2.max(c1);
            } else {
                spans.push((abs, c0, c1));
            }
        }
        if !spans.is_empty() {
            out.push(spans);
        }
        from = b_end;
    }
    out
}

/// The last `max` characters of `text`, starting at a line break when it was cut.
fn tail_chars(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut cut = text.len() - max;
    while !text.is_char_boundary(cut) {
        cut += 1;
    }
    let rest = &text[cut..];
    let rest = rest.find('\n').map(|i| &rest[i + 1..]).unwrap_or(rest);
    format!("…(earlier output left out)\n{rest}")
}

/// Returns true if the wrapped logical run `lines[start..end]` contains `"7717"`,
/// without allocating anything.
fn run_has_marker(lines: &[Option<(Vec<vt100::Cell>, bool)>], start: usize, end: usize) -> bool {
    let mut state = 0u8; // 0: none, 1: "7", 2: "77", 3: "771"
    for item in &lines[start..end] {
        let Some((cells, _)) = item else { continue };
        for cell in cells {
            if cell.is_wide_continuation() {
                continue;
            }
            let t = cell.contents();
            if t.is_empty() {
                state = 0;
                continue;
            }
            for ch in t.chars() {
                state = match (state, ch) {
                    (0, '7') => 1,
                    (1, '7') => 2,
                    (2, '7') => 2,
                    (2, '1') => 3,
                    (3, '7') => return true,
                    (_, '7') => 1,
                    _ => 0,
                };
            }
        }
    }
    false
}

/// Cells of the view's lines showing TermAI's marker text (also across wrapped
/// rows), as (line, column), so they can be left blank.
/// Fast-paths with zero allocations when no AI marker (`7717`) appears on screen.
fn hidden_cells(lines: &[Option<(Vec<vt100::Cell>, bool)>]) -> std::collections::HashSet<(usize, u16)> {
    let mut hidden = std::collections::HashSet::new();
    let mut d = 0usize;
    while d < lines.len() {
        let run_start = d;
        loop {
            let Some((_, wrapped)) = &lines[d] else {
                d += 1;
                break;
            };
            d += 1;
            if !*wrapped || d >= lines.len() {
                break;
            }
        }
        if !run_has_marker(lines, run_start, d) {
            continue;
        }
        let mut text = String::new();
        let mut map: Vec<(usize, u16)> = vec![];
        for (row_d, item) in lines[run_start..d].iter().enumerate() {
            let Some((cells, _)) = item else { continue };
            let abs_d = run_start + row_d;
            for (col, cell) in cells.iter().enumerate() {
                if cell.is_wide_continuation() {
                    continue;
                }
                let t = cell.contents();
                if t.is_empty() {
                    text.push(' ');
                    map.push((abs_d, col as u16));
                } else {
                    for ch in t.chars() {
                        text.push(ch);
                        map.push((abs_d, col as u16));
                    }
                }
            }
        }
        for pat in HIDDEN {
            let mut from = 0;
            while let Some(p) = text[from..].find(pat) {
                let start = text[..from + p].chars().count();
                let len = pat.chars().count();
                hidden.extend(map.iter().skip(start).take(len).copied());
                from += p + pat.len();
            }
        }
    }
    hidden
}

/// Arms of a box-drawing character: up, right, down, left (0 none, 1 light, 2 heavy,
/// 3 double), and whether its corner is rounded.
fn box_arms(ch: char) -> Option<([u8; 4], bool)> {
    let a = |u, r, d, l| Some(([u, r, d, l], false));
    match ch {
        '─' => a(0, 1, 0, 1),
        '━' => a(0, 2, 0, 2),
        '│' => a(1, 0, 1, 0),
        '┃' => a(2, 0, 2, 0),
        '┌' => a(0, 1, 1, 0),
        '┏' => a(0, 2, 2, 0),
        '┐' => a(0, 0, 1, 1),
        '┓' => a(0, 0, 2, 2),
        '└' => a(1, 1, 0, 0),
        '┗' => a(2, 2, 0, 0),
        '┘' => a(1, 0, 0, 1),
        '┛' => a(2, 0, 0, 2),
        '├' => a(1, 1, 1, 0),
        '┣' => a(2, 2, 2, 0),
        '┤' => a(1, 0, 1, 1),
        '┫' => a(2, 0, 2, 2),
        '┬' => a(0, 1, 1, 1),
        '┳' => a(0, 2, 2, 2),
        '┴' => a(1, 1, 0, 1),
        '┻' => a(2, 2, 0, 2),
        '┼' => a(1, 1, 1, 1),
        '╋' => a(2, 2, 2, 2),
        '═' => a(0, 3, 0, 3),
        '║' => a(3, 0, 3, 0),
        '╔' => a(0, 3, 3, 0),
        '╗' => a(0, 0, 3, 3),
        '╚' => a(3, 3, 0, 0),
        '╝' => a(3, 0, 0, 3),
        '╠' => a(3, 3, 3, 0),
        '╣' => a(3, 0, 3, 3),
        '╦' => a(0, 3, 3, 3),
        '╩' => a(3, 3, 0, 3),
        '╬' => a(3, 3, 3, 3),
        '╴' => a(0, 0, 0, 1),
        '╵' => a(1, 0, 0, 0),
        '╶' => a(0, 1, 0, 0),
        '╷' => a(0, 0, 1, 0),
        '╸' => a(0, 0, 0, 2),
        '╹' => a(2, 0, 0, 0),
        '╺' => a(0, 2, 0, 0),
        '╻' => a(0, 0, 2, 0),
        '╭' => Some(([0, 1, 1, 0], true)),
        '╮' => Some(([0, 0, 1, 1], true)),
        '╯' => Some(([1, 0, 0, 1], true)),
        '╰' => Some(([1, 1, 0, 0], true)),
        _ => None,
    }
}

/// Draws a box-drawing or block-element character over its whole cell (`r`: the
/// cell at full row height). False when `ch` isn't one of them.
fn paint_box_char(p: &egui::Painter, r: Rect, ch: char, col: Color32, bold: bool, ppp: f32) -> bool {
    let fill = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let snap = |v: f32| (v * ppp).round() / ppp;
        let rr = Rect::from_min_max(Pos2::new(snap(r.left() + x0 * r.width()), snap(r.top() + y0 * r.height())), Pos2::new(snap(r.left() + x1 * r.width()), snap(r.top() + y1 * r.height())));
        p.rect_filled(rr, 0.0, col);
    };
    match ch {
        // Block elements.
        '█' => fill(0.0, 0.0, 1.0, 1.0),
        '▀' => fill(0.0, 0.0, 1.0, 0.5),
        '▔' => fill(0.0, 0.0, 1.0, 0.125),
        '▁'..='▇' => fill(0.0, 1.0 - (ch as u32 - 0x2580) as f32 / 8.0, 1.0, 1.0),
        '▉'..='▏' => fill(0.0, 0.0, (0x2590 - ch as u32) as f32 / 8.0, 1.0),
        '▐' => fill(0.5, 0.0, 1.0, 1.0),
        '▕' => fill(0.875, 0.0, 1.0, 1.0),
        '░' | '▒' | '▓' => {
            let a = match ch {
                '░' => 0.25,
                '▒' => 0.5,
                _ => 0.75,
            };
            p.rect_filled(r, 0.0, col.gamma_multiply(a));
        }
        '▖'..='▟' => {
            // Quadrants: upper left, upper right, lower left, lower right.
            let q: [bool; 4] = match ch {
                '▖' => [false, false, true, false],
                '▗' => [false, false, false, true],
                '▘' => [true, false, false, false],
                '▙' => [true, false, true, true],
                '▚' => [true, false, false, true],
                '▛' => [true, true, true, false],
                '▜' => [true, true, false, true],
                '▝' => [false, true, false, false],
                '▞' => [false, true, true, false],
                _ => [false, true, true, true],
            };
            for (i, on) in q.into_iter().enumerate() {
                if on {
                    let (x, y) = ((i % 2) as f32 * 0.5, (i / 2) as f32 * 0.5);
                    fill(x, y, x + 0.5, y + 0.5);
                }
            }
        }
        _ => {
            let Some((arms, round)) = box_arms(ch) else { return false };
            // Line widths in whole pixels, centred on pixel centres so they stay crisp.
            let light_px = (r.width() * ppp * 0.09).round().max(1.0) + if bold { 1.0 } else { 0.0 };
            let px = |w: u8| if w == 2 { light_px * 2.0 } else { light_px };
            let centre = |v: f32, w_px: f32| ((v * ppp).floor() + if w_px as i32 % 2 == 1 { 0.5 } else { 0.0 }) / ppp;
            let c = r.center();
            let gap = (light_px * 2.0).max(2.0) / ppp;
            if round {
                let w_px = light_px;
                let (cx, cy) = (centre(c.x, w_px), centre(c.y, w_px));
                let rad = (r.width() / 2.0).min(r.height() / 2.0);
                let (sx, sy) = (if arms[1] > 0 { 1.0 } else { -1.0 }, if arms[2] > 0 { 1.0 } else { -1.0 });
                let ex = if sx > 0.0 { r.right() } else { r.left() };
                let ey = if sy > 0.0 { r.bottom() } else { r.top() };
                let mut pts = vec![Pos2::new(ex, cy), Pos2::new(cx + sx * rad, cy)];
                for k in 1..8 {
                    let t = k as f32 / 8.0 * std::f32::consts::FRAC_PI_2;
                    pts.push(Pos2::new(cx + sx * rad * (1.0 - t.sin()), cy + sy * rad * (1.0 - t.cos())));
                }
                pts.push(Pos2::new(cx, cy + sy * rad));
                pts.push(Pos2::new(cx, ey));
                p.add(egui::Shape::line(pts, egui::Stroke::new(w_px / ppp, col)));
                return true;
            }
            let hw = arms[1].max(arms[3]);
            let vw = arms[0].max(arms[2]);
            // Horizontal arms run to the vertical line's far edge (and back), so corners close.
            let reach_v = if vw == 3 { gap / 2.0 } else { px(vw) / ppp / 2.0 } * if vw > 0 { 1.0 } else { 0.0 };
            let reach_h = if hw == 3 { gap / 2.0 } else { px(hw) / ppp / 2.0 } * if hw > 0 { 1.0 } else { 0.0 };
            let hline = |y: f32, x0: f32, x1: f32, w: u8| p.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], egui::Stroke::new(px(w) / ppp, col));
            let vline = |x: f32, y0: f32, y1: f32, w: u8| p.line_segment([Pos2::new(x, y0), Pos2::new(x, y1)], egui::Stroke::new(px(w) / ppp, col));
            for (i, &w) in arms.iter().enumerate() {
                if w == 0 {
                    continue;
                }
                let offs: &[f32] = if w == 3 { &[-1.0, 1.0] } else { &[0.0] };
                for o in offs {
                    match i {
                        0 | 2 => {
                            let x = centre(c.x + o * gap / 2.0, px(w));
                            let (y0, y1) = if i == 0 { (r.top(), c.y + reach_h) } else { (c.y - reach_h, r.bottom()) };
                            vline(x, y0, y1, w.min(2));
                        }
                        _ => {
                            let y = centre(c.y + o * gap / 2.0, px(w));
                            let (x0, x1) = if i == 3 { (r.left(), c.x + reach_v) } else { (c.x - reach_v, r.right()) };
                            hline(y, x0, x1, w.min(2));
                        }
                    }
                }
            }
        }
    }
    true
}

/// The cells of screen row `r`.
fn row_cells(screen: &vt100::Screen, r: u16, cols: u16) -> Vec<vt100::Cell> {
    (0..cols).map_while(|c| screen.cell(r, c).cloned()).collect()
}

/// Rows `from..=to` of block `block` (an index into `Terminal::blocks`), drawn as one
/// header row, or as no line at all when `hidden` (an AI card draws the block).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fold {
    block: usize,
    from: i64,
    to: i64,
    hidden: bool,
}

/// Whether row `a` is inside a block that takes no lines.
fn hidden_at(folds: &[Fold], a: i64) -> bool {
    fold_at(folds, a).is_some_and(|f| folds[f].hidden)
}

/// One line of the view: a terminal row (absolute), the header of a folded block
/// (index into the folds), or one row of an AI card (index into the placed cards).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Line {
    Row(i64),
    Fold(usize),
    Card { card: usize, row: u16 },
}

/// The fold covering absolute row `a` (folds are sorted and don't overlap).
fn fold_at(folds: &[Fold], a: i64) -> Option<usize> {
    let i = folds.partition_point(|f| f.from <= a);
    (i > 0 && folds[i - 1].to >= a).then(|| i - 1)
}

/// The placed cards that follow row `a`, in order (they are sorted by row).
fn cards_after(placed: &[Placed], a: i64) -> std::ops::Range<usize> {
    placed.partition_point(|p| p.after < a)..placed.partition_point(|p| p.after <= a)
}

/// How many card lines follow row `a`.
fn card_lines_after(placed: &[Placed], a: i64) -> u32 {
    placed[cards_after(placed, a)].iter().map(|p| p.rows as u32).sum()
}

/// The `k`-th card line after row `a` (0-based).
fn card_line(placed: &[Placed], a: i64, mut k: u32) -> Line {
    for c in cards_after(placed, a) {
        let n = placed[c].rows as u32;
        if k < n {
            return Line::Card { card: c, row: k as u16 };
        }
        k -= n;
    }
    // Past the end: the last card line (callers stay in range).
    let c = cards_after(placed, a).end.saturating_sub(1);
    Line::Card { card: c, row: placed.get(c).map(|p| p.rows.saturating_sub(1)).unwrap_or(0) }
}

/// First and last absolute row a line stands for (a card line: the row it follows).
fn line_first(folds: &[Fold], placed: &[Placed], l: &Line) -> i64 {
    match *l {
        Line::Row(a) => a,
        Line::Fold(f) => folds[f].from,
        Line::Card { card, .. } => placed[card].after,
    }
}

fn line_last(folds: &[Fold], placed: &[Placed], l: &Line) -> i64 {
    match *l {
        Line::Row(a) => a,
        Line::Fold(f) => folds[f].to,
        Line::Card { card, .. } => placed[card].after,
    }
}

/// The timeline position that ends with line `l`.
fn line_pos(folds: &[Fold], placed: &[Placed], l: &Line) -> Pos {
    match *l {
        Line::Row(a) => (a, Some(0)),
        Line::Fold(f) => (folds[f].to, Some(0)),
        Line::Card { card, row } => {
            let a = placed[card].after;
            let before: u32 = placed[cards_after(placed, a).start..card].iter().map(|p| p.rows as u32).sum();
            (a, Some(before + row as u32 + 1))
        }
    }
}

/// A position as a sortable key (None: all the card lines after the row).
fn pos_key(placed: &[Placed], p: Pos) -> (i64, u32) {
    (p.0, p.1.unwrap_or_else(|| card_lines_after(placed, p.0)))
}

/// Up to `n` lines ending at position `bottom`, oldest first, none starting above `floor`
/// (a fold that reaches below `floor` still shows its header). Cards follow their row.
fn lines_up(folds: &[Fold], placed: &[Placed], bottom: Pos, floor: i64, n: usize) -> Vec<Line> {
    let mut out = vec![];
    let mut a = bottom.0;
    if let Some(f) = fold_at(folds, a) {
        a = folds[f].to;
    }
    let total = card_lines_after(placed, a);
    let mut k = bottom.1.map(|s| s.min(total)).unwrap_or(total);
    // Cards can follow `floor - 1`: they come before the first row.
    if a < floor - 1 {
        k = 0;
    }
    while out.len() < n {
        if k > 0 {
            k -= 1;
            out.push(card_line(placed, a, k));
            continue;
        }
        if a < floor {
            break;
        }
        if let Some(f) = fold_at(folds, a) {
            if !folds[f].hidden {
                out.push(Line::Fold(f));
            }
            a = folds[f].from - 1;
        } else {
            out.push(Line::Row(a));
            a -= 1;
        }
        if let Some(f) = fold_at(folds, a) {
            a = folds[f].to;
        }
        k = if a >= floor - 1 { card_lines_after(placed, a) } else { 0 };
    }
    out.reverse();
    out
}

/// How many of the lines `lines_down(folds, placed, top, ceil, usize::MAX)` gives start
/// above row `p` (all of them for `i64::MAX`), counted from the folds and cards alone: the
/// scroll bar asks every frame the pointer is over the terminal, and walking the whole
/// history for it cost a pass over every row of the scrollback.
fn count_lines_before(folds: &[Fold], placed: &[Placed], top: i64, ceil: i64, p: i64) -> usize {
    if top > ceil {
        return 0;
    }
    // Rows count one line each, except those inside a fold.
    let hi = ceil.min(p.saturating_sub(1));
    let mut n = (hi - top + 1).max(0);
    // A fold reaching past `ceil` is walked whole: the cards after its end follow it.
    let mut end = ceil;
    let first = fold_at(folds, top).unwrap_or_else(|| folds.partition_point(|f| f.from < top));
    for f in &folds[first..folds.partition_point(|f| f.from <= ceil)] {
        let (a, b) = (f.from.max(top), f.to.min(hi));
        if b >= a {
            n -= b - a + 1;
        }
        if !f.hidden && f.from < p {
            n += 1;
        }
        end = end.max(f.to);
    }
    // Cards follow a row or a fold's last row (placed() moves those inside a fold to its end).
    let last = end.min(p.saturating_sub(1));
    let cards: i64 = if last >= top { placed[placed.partition_point(|c| c.after < top)..placed.partition_point(|c| c.after <= last)].iter().map(|c| c.rows as i64).sum() } else { 0 };
    (n + cards) as usize
}

/// Up to `n` lines starting with the one at row `top` (and the cards after it), not past row `ceil`.
fn lines_down(folds: &[Fold], placed: &[Placed], top: i64, ceil: i64, n: usize) -> Vec<Line> {
    let mut out = vec![];
    let mut a = top;
    while a <= ceil && out.len() < n {
        let last = if let Some(f) = fold_at(folds, a) {
            if !folds[f].hidden {
                out.push(Line::Fold(f));
            }
            folds[f].to
        } else {
            out.push(Line::Row(a));
            a
        };
        for k in 0..card_lines_after(placed, last) {
            if out.len() >= n {
                break;
            }
            out.push(card_line(placed, last, k));
        }
        a = last + 1;
    }
    out
}

/// `lines_down` from the history's first row `ev`, led by the cards before it (after row `ev - 1`).
fn lines_from_top(folds: &[Fold], placed: &[Placed], ev: i64, ceil: i64, n: usize) -> Vec<Line> {
    let mut out: Vec<Line> = (0..card_lines_after(placed, ev - 1)).take(n).map(|k| card_line(placed, ev - 1, k)).collect();
    let rest = n - out.len();
    out.extend(lines_down(folds, placed, ev, ceil, rest));
    out
}

/// `count_lines_before` from the history's first row `ev`, with the cards before it.
fn count_from_top(folds: &[Fold], placed: &[Placed], ev: i64, ceil: i64, p: i64) -> usize {
    let head = if p > ev - 1 { card_lines_after(placed, ev - 1) as usize } else { 0 };
    head + count_lines_before(folds, placed, ev, ceil, p)
}

/// Moves the view's bottom by `n` lines (towards older rows when positive); a folded
/// block counts as one line and is stood on at its last row, a card as its rows.
fn step_pos(folds: &[Fold], placed: &[Placed], pos: Pos, n: i32) -> Pos {
    let to_end = |a: i64| fold_at(folds, a).map(|f| folds[f].to).unwrap_or(a);
    let before = |a: i64| to_end(fold_at(folds, a).map(|f| folds[f].from).unwrap_or(a) - 1);
    // A hidden block with none of its cards in view is no line: stand on the line before it.
    let settle = |mut a: i64, mut sub: Option<u32>| {
        while hidden_at(folds, a) && sub.map(|s| s.min(card_lines_after(placed, a))).unwrap_or_else(|| card_lines_after(placed, a)) == 0 {
            a = before(a);
            sub = None;
        }
        (a, sub)
    };
    let (mut a, mut sub) = settle(to_end(pos.0), pos.1);
    for _ in 0..n.unsigned_abs() {
        let total = card_lines_after(placed, a);
        let k = sub.map(|s| s.min(total)).unwrap_or(total);
        if n > 0 {
            if k > 0 {
                sub = Some(k - 1);
            } else {
                a = before(a);
                sub = None;
            }
            (a, sub) = settle(a, sub);
        } else if k < total {
            sub = if k + 1 >= total { None } else { Some(k + 1) };
        } else {
            a = to_end(a + 1);
            // Past hidden blocks to the next line: their first card line, or a row.
            while hidden_at(folds, a) && card_lines_after(placed, a) == 0 {
                a = to_end(a + 1);
            }
            let total = card_lines_after(placed, a);
            sub = match (hidden_at(folds, a), total) {
                (_, 0) => None,
                (true, 1) => None,
                (true, _) => Some(1),
                (false, _) => Some(0),
            };
        }
    }
    if sub.is_some_and(|k| k >= card_lines_after(placed, a)) {
        sub = None;
    }
    (a, sub)
}

/// `step_pos` without cards: the new bottom row.
#[cfg(test)]
fn step_bottom(folds: &[Fold], b: i64, n: i32) -> i64 {
    step_pos(folds, &[], (b, None), n).0
}

/// A command line's first command and how many more it chains (`a; b && c` → a, 2).
/// A loop or `if` counts as one command (`for …; do …; done; ip r` → for …, 1).
pub fn chain_head(cmd: &str) -> (String, usize) {
    let parts = split_chain(cmd);
    let word = |p: &str| p.split_whitespace().next().unwrap_or("").to_string();
    let (mut n, mut depth) = (0usize, 0i32);
    for p in &parts {
        let w = word(p);
        if depth == 0 {
            n += 1;
        }
        match w.as_str() {
            "for" | "while" | "until" | "if" | "case" => depth += 1,
            "done" | "fi" | "esac" => depth = (depth - 1).max(0),
            _ => {}
        }
    }
    let head = parts.into_iter().next().unwrap_or_else(|| cmd.trim().to_string());
    // Headers are one row: a quoted argument spanning lines (`python3 -c '...'`)
    // would otherwise lay out as several rows and spill over the output below.
    let mut lines = head.lines().map(str::trim_end).filter(|l| !l.trim().is_empty());
    let first = lines.next().unwrap_or("").to_string();
    let head = if lines.next().is_some() { format!("{first} …") } else { first };
    (head, n.saturating_sub(1))
}

/// The commands of a command line split at top-level `;`, `&&`, `||` and line
/// breaks (quotes respected; pipes stay together), for a folded block's header.
fn split_chain(cmd: &str) -> Vec<String> {
    let mut parts = vec![];
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut it = cmd.chars().peekable();
    while let Some(ch) = it.next() {
        match (quote, ch) {
            (Some(q), c) if c == q => {
                quote = None;
                cur.push(c);
            }
            (Some('"'), '\\') | (None, '\\') => {
                cur.push(ch);
                if let Some(n) = it.next() {
                    cur.push(n);
                }
            }
            (Some(_), c) => cur.push(c),
            (None, '\'' | '"') => {
                quote = Some(ch);
                cur.push(ch);
            }
            (None, ';' | '\n') => parts.push(std::mem::take(&mut cur)),
            (None, '&' | '|') if it.peek() == Some(&ch) => {
                it.next();
                parts.push(std::mem::take(&mut cur));
            }
            (None, c) => cur.push(c),
        }
    }
    parts.push(cur);
    parts.into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

#[derive(Default)]
pub struct TermOutput {
    pub send: Vec<u8>,
    pub resized: Option<(u16, u16)>,
    pub selection_finished: Option<String>,
    pub response: Option<egui::Response>,
    /// The selection went to the clipboard (Ctrl+C with text selected).
    pub copied: bool,
    /// An OSC 52 sequence wrote to the clipboard (when enabled and active).
    pub osc52_copied: bool,
    /// A block button was pressed.
    pub block_action: Option<(u64, BlockAction)>,
    pub hovered_block: Option<u64>,
    /// Keys belong to the pinned editor: focus it and append `typed`.
    pub focus_editor: bool,
    pub typed: String,
    /// The AI cards in view (key, full rect) for the caller to draw, clipped to `clip`.
    pub cards: Vec<(u64, Rect)>,
    pub clip: Option<Rect>,
    /// Height of one view line (cards are whole lines).
    pub row_h: f32,
}

/// Pasted text as the bytes the program gets: line ends become CR, wrapped in the
/// bracketed-paste markers when the program asked for them.
fn paste_bytes(send: &mut Vec<u8>, text: &str, bracketed: bool) {
    let t = text.replace("\r\n", "\n").replace('\n', "\r");
    if bracketed {
        send.extend_from_slice(b"\x1b[200~");
        send.extend_from_slice(t.as_bytes());
        send.extend_from_slice(b"\x1b[201~");
    } else {
        send.extend_from_slice(t.as_bytes());
    }
}

pub fn key_bytes(key: egui::Key, m: egui::Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    use egui::Key::*;
    // Standard xterm CSI modifier parameter: 1 + shift(1) + alt(2) + ctrl(4).
    let mod_param = || -> Option<u8> {
        let code = 1 + u8::from(m.shift) + u8::from(m.alt) * 2 + u8::from(m.ctrl) * 4;
        (code > 1).then_some(code)
    };
    let csi_letter = |c: u8, ss3: bool| -> Vec<u8> {
        if let Some(code) = mod_param() {
            format!("\x1b[1;{code}{}", c as char).into_bytes()
        } else if ss3 {
            vec![0x1b, b'O', c]
        } else {
            vec![0x1b, b'[', c]
        }
    };
    let csi_tilde = |num: u8| -> Vec<u8> {
        if let Some(code) = mod_param() {
            format!("\x1b[{num};{code}~").into_bytes()
        } else {
            format!("\x1b[{num}~").into_bytes()
        }
    };
    // Navigation & function keys support all Shift/Ctrl/Alt combinations in xterm CSI format.
    let nav = match key {
        ArrowUp => Some(csi_letter(b'A', app_cursor)),
        ArrowDown => Some(csi_letter(b'B', app_cursor)),
        ArrowRight => Some(csi_letter(b'C', app_cursor)),
        ArrowLeft => Some(csi_letter(b'D', app_cursor)),
        Home => Some(csi_letter(b'H', app_cursor)),
        End => Some(csi_letter(b'F', app_cursor)),
        PageUp => Some(csi_tilde(5)),
        PageDown => Some(csi_tilde(6)),
        Insert => Some(csi_tilde(2)),
        Delete => Some(csi_tilde(3)),
        F1 => Some(csi_letter(b'P', true)),
        F2 => Some(csi_letter(b'Q', true)),
        F3 => Some(csi_letter(b'R', true)),
        F4 => Some(csi_letter(b'S', true)),
        F5 => Some(csi_tilde(15)),
        F6 => Some(csi_tilde(17)),
        F7 => Some(csi_tilde(18)),
        F8 => Some(csi_tilde(19)),
        F9 => Some(csi_tilde(20)),
        F10 => Some(csi_tilde(21)),
        F11 => Some(csi_tilde(23)),
        F12 => Some(csi_tilde(24)),
        _ => None,
    };
    if let Some(v) = nav {
        return Some(v);
    }
    // App shortcuts use Ctrl+Shift+letter/Tab; leave those alone.
    if m.ctrl && m.shift {
        return None;
    }
    let v: Vec<u8> = match key {
        Enter => b"\r".to_vec(),
        Backspace => {
            if m.alt {
                vec![0x1b, 0x7f]
            } else if m.ctrl {
                vec![0x17]
            } else {
                vec![0x7f]
            }
        }
        Tab => if m.shift { b"\x1b[Z".to_vec() } else { b"\t".to_vec() },
        Escape => vec![0x1b],
        _ => {
            if m.ctrl && !m.alt {
                let name = key.name();
                let ch = name.chars().next()?;
                if name.len() == 1 && ch.is_ascii_alphabetic() {
                    return Some(vec![(ch.to_ascii_lowercase() as u8) & 0x1f]);
                }
                return match key {
                    OpenBracket => Some(vec![0x1b]),
                    Backslash => Some(vec![0x1c]),
                    CloseBracket => Some(vec![0x1d]),
                    Space => Some(vec![0x00]),
                    _ => None,
                };
            }
            if m.alt && !m.ctrl {
                let name = key.name();
                if name.len() == 1 {
                    let ch = name.chars().next()?.to_ascii_lowercase();
                    return Some(vec![0x1b, ch as u8]);
                }
            }
            return None;
        }
    };
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paste_bytes_plain_and_bracketed() {
        let mut plain = vec![];
        paste_bytes(&mut plain, "a\r\nb\nc", false);
        assert_eq!(plain, b"a\rb\rc");
        let mut br = b"x".to_vec();
        paste_bytes(&mut br, "ls\n", true);
        assert_eq!(br, b"x\x1b[200~ls\r\x1b[201~");
    }

    #[test]
    fn finds_finished_marker_across_chunks() {
        let mut t = Terminal::new(80, 24, 100);
        t.feed(b"done\r\n\x1b]77", 0.0);
        assert_eq!(t.exits, 0);
        t.feed(b"17;2\x07$ ", 1.0);
        assert_eq!(t.exits, 1);
        assert_eq!(t.last_exit, Some(2));
        assert_eq!(t.since(0), "done\n$ ");
    }

    #[test]
    fn strips_colours() {
        assert_eq!(strip_ansi(b"\x1b[1;32mok\x1b[0m\r\n"), "ok\n");
        assert_eq!(strip_ansi(b"\x1b]0;title\x07hi"), "hi");
    }

    #[test]
    fn parses_osc_133_and_7() {
        let p = |s: &str| {
            let parts: Vec<&[u8]> = s.split(';').map(|x| x.as_bytes()).collect();
            parse_osc(&parts)
        };
        assert_eq!(p("133;A"), Some(MarkKind::PromptStart));
        assert_eq!(p("133;A;cl=m"), Some(MarkKind::PromptStart));
        assert_eq!(p("133;B"), Some(MarkKind::InputStart));
        assert_eq!(p("133;C"), Some(MarkKind::OutputStart));
        assert_eq!(p("133;D;127"), Some(MarkKind::Finished(Some(127))));
        assert_eq!(p("133;D"), Some(MarkKind::Finished(None)));
        assert_eq!(p("7;file://web-01/home/deploy/my%20app"), Some(MarkKind::Cwd("/home/deploy/my app".into())));
        assert_eq!(p("7;file://PC/C:/Users/me"), Some(MarkKind::Cwd("C:/Users/me".into())));
        assert_eq!(p("7717;1"), Some(MarkKind::AgentExit(Some(1))));
        assert_eq!(p("7719;fish"), Some(MarkKind::Shell("fish".into())));
        assert_eq!(p("0;title"), None);
        assert_eq!(p("133;Z"), None);
    }

    fn prompt(cmd: &str) -> String {
        format!("\x1b]133;A\x07\x1b[32mme@box\x1b[0m:~$ \x1b]133;B\x07{cmd}\r\n\x1b]133;C\x07")
    }

    #[test]
    fn builds_blocks_from_markers() {
        let mut t = Terminal::new(40, 6, 1000);
        t.feed(b"\x1b]7;file://box/home/me\x07", 0.0);
        t.feed(prompt("echo hi").as_bytes(), 1.0);
        t.feed(b"hi\r\n\x1b]133;D;0\x07", 1.5);
        t.feed(prompt("false").as_bytes(), 2.0);
        t.feed(b"\x1b]133;D;1\x07\x1b]133;A\x07$ \x1b]133;B\x07", 2.2);
        assert!(t.integration);
        assert_eq!(t.blocks.len(), 3);
        let b = &t.blocks[0];
        assert_eq!(b.command, "echo hi");
        assert_eq!(b.exit, Some(0));
        assert_eq!(b.cwd.as_deref(), Some("/home/me"));
        assert_eq!(b.output_text.as_deref(), Some("hi"));
        assert!(t.blocks[1].failed());
        assert_eq!(t.blocks[1].command, "false");
        assert!(t.at_prompt());
        // The prompt rows follow each other.
        assert_eq!(t.blocks[0].prompt_abs, 0);
        assert_eq!(t.blocks[1].prompt_abs, 2);
        assert_eq!(t.blocks[2].prompt_abs, 3);
        assert_eq!(t.exits, 2);
    }

    /// A program that moves the cursor up to redraw its progress lines (docker pull)
    /// doesn't shrink its running block: the view would jump at every redraw.
    #[test]
    fn a_redraw_above_the_output_keeps_the_block_end() {
        let mut t = Terminal::new(60, 20, 1000);
        t.feed(prompt("docker compose up -d").as_bytes(), 0.0);
        for i in 0..8 {
            t.feed(format!("layer {i} Downloading [====>    ]\r\n").as_bytes(), 0.1);
        }
        let end = t.end_abs();
        assert_eq!(end, t.cursor_abs());
        // Back up to the first line and rewrite two of them: the rows below still hold text.
        t.feed(b"\x1b[8A\rlayer 0 Pull complete\x1b[K\r\n", 0.2);
        assert!(t.cursor_abs() < end);
        assert_eq!(t.end_abs(), end, "the block still ends at the last line drawn");
        let b = t.running_block().unwrap().clone();
        assert_eq!(b.own_last(t.end_abs()), end);
        // Erasing below the cursor does shrink it.
        t.feed(b"\x1b[J", 0.3);
        assert_eq!(t.end_abs(), t.cursor_abs());
    }

    fn screen_lines(t: &Terminal) -> Vec<String> {
        t.parser.screen().rows(0, t.cols).map(|r| r.trim_end().to_string()).collect()
    }

    /// Narrowing the grid and widening it again keeps every character (vt100 alone
    /// cuts rows short), and wrapped lines join again.
    #[test]
    fn a_new_width_rewraps_the_history() {
        let mut t = Terminal::new(80, 10, 1000);
        let long = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-the-end";
        t.feed(format!("\x1b[31mred\x1b[0m {long}\r\nshort\r\n$ ").as_bytes(), 0.0);
        t.rewrap(30, 10);
        assert_eq!(t.cols, 30);
        let narrow = screen_lines(&t).join("|");
        assert!(narrow.contains("red 0123456789abcdefghijklmnop|qrstuvwxyzABCDEFGHIJKLMNOPQRST|UVWXYZ-the-end|short|$"), "{narrow}");
        assert_eq!(t.parser.screen().cursor_position(), (4, 2), "the cursor follows the prompt");
        t.rewrap(80, 10);
        let wide = screen_lines(&t);
        assert_eq!(wide[0], format!("red {long}"));
        assert_eq!(wide[1], "short");
        assert_eq!(t.parser.screen().cursor_position(), (2, 2));
        // Colours survive.
        assert_eq!(t.parser.screen().cell(0, 0).unwrap().fgcolor(), vt100::Color::Idx(1));
    }

    /// Blocks follow their text through a rewrap: commands, outputs and prompts stay put.
    #[test]
    fn blocks_follow_a_rewrap() {
        let mut t = Terminal::new(40, 8, 1000);
        let long = "x".repeat(70);
        t.feed(prompt("echo long").as_bytes(), 1.0);
        t.feed(format!("{long}\r\n\x1b]133;D;0\x07").as_bytes(), 1.5);
        t.feed(prompt("echo hi").as_bytes(), 2.0);
        t.feed(b"hi\r\n\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07", 2.2);
        let anchor = t.anchor_now();
        assert_eq!(t.blocks.len(), 3);
        // The 70 x's took two rows at 40 columns; at 80 they are one.
        t.rewrap(80, 8);
        let rows = screen_lines(&t);
        let p1 = t.blocks[1].prompt_abs - t.base_abs();
        assert!(rows[p1 as usize].contains("echo hi"), "{rows:?} (block 1 at {p1})");
        assert_eq!(t.block_output(t.blocks[0].id), long);
        assert!(t.at_prompt());
        let p2 = t.blocks[2].prompt_abs - t.base_abs();
        assert_eq!(rows[p2 as usize], "$");
        assert!(t.anchor_alive(anchor));
        // And back to 40: the long line wraps again, the next block moves down.
        t.rewrap(40, 8);
        let rows = screen_lines(&t);
        let p1 = (t.blocks[1].prompt_abs - t.base_abs()) as usize;
        assert!(rows[p1].contains("echo hi"), "{rows:?}");
        let (r, c) = t.blocks[1].input.unwrap();
        assert_eq!(r, t.blocks[1].prompt_abs);
        assert_eq!(c, 10, "the command starts after `me@box:~$ `");
    }

    /// A rewrap is quick enough to do on a resize, with a full history.
    #[test]
    fn rewrap_of_a_full_history_is_quick() {
        let mut t = Terminal::new(160, 50, 10_000);
        for i in 0..12_000 {
            t.feed(format!("\x1b[32mline {i}\x1b[0m {}\r\n", "word ".repeat(i % 40)).as_bytes(), 0.0);
        }
        let start = std::time::Instant::now();
        t.rewrap(100, 50);
        t.rewrap(160, 50);
        let took = start.elapsed();
        eprintln!("two rewraps of {} rows: {took:?}", t.parser.screen().scrollback_len());
        assert!(screen_lines(&t).iter().any(|l| l.starts_with("line 11999")));
    }

    #[test]
    fn rows_stay_absolute_when_scrollback_is_full() {
        // 5 rows of screen, 3 of scrollback: most rows get evicted.
        let mut t = Terminal::new(20, 5, 3);
        t.feed(prompt("seq 30").as_bytes(), 0.0);
        let mut out = String::new();
        for i in 1..=30 {
            out.push_str(&format!("{i}\r\n"));
        }
        t.feed(out.as_bytes(), 0.5);
        t.feed(b"\x1b]133;D;0\x07", 1.0);
        t.feed(prompt("pwd").as_bytes(), 1.5);
        assert!(t.parser.callbacks().evicted > 0);
        let b0 = t.blocks[0].clone();
        let b1 = t.blocks[1].clone();
        assert_eq!(b0.prompt_abs, 0);
        // Prompt row + 30 output rows → the next prompt is row 31.
        assert_eq!(b1.prompt_abs, 31);
        assert_eq!(t.cursor_abs(), 32);
        // Only the newest rows could be saved; the last one is "30".
        assert!(b0.output_text.as_deref().unwrap().ends_with("30"));
    }

    #[test]
    fn empty_enter_is_not_a_block() {
        let mut t = Terminal::new(40, 6, 100);
        t.feed(prompt("").as_bytes(), 0.0);
        t.feed(b"\x1b]133;D;0\x07", 0.1);
        t.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07", 0.2);
        assert_eq!(t.blocks.len(), 1);
        assert!(t.blocks[0].output.is_none());
    }

    #[test]
    fn block_context_for_ai() {
        let mut t = Terminal::new(60, 8, 100);
        t.feed(prompt("cat nope").as_bytes(), 0.0);
        t.feed(b"cat: nope: No such file or directory\r\n\x1b]133;D;1\x07", 0.1);
        let id = t.blocks[0].id;
        let c = t.block_context(id, 2000);
        assert!(c.starts_with("$ cat nope\n(exit code 1)"), "{c}");
        assert!(c.contains("No such file"));
        let ctx = t.context_text(50, 4000);
        assert!(ctx.contains("$ cat nope"), "{ctx}");
    }

    /// A human block (`echo hi`), an AI block printing `n` numbered lines, and the prompt.
    fn with_ai_block(n: usize) -> Terminal {
        let mut t = Terminal::new(40, 10, 1000);
        t.feed(prompt("echo hi").as_bytes(), 0.0);
        t.feed(b"hi\r\n\x1b]133;D;0\x07", 0.1);
        t.next_is_ai = true;
        t.feed(prompt("ip route; ufw status").as_bytes(), 1.0);
        let out: String = (1..=n).map(|i| format!("line {i}\r\n")).collect();
        t.feed(out.as_bytes(), 1.2);
        t.feed(b"\x1b]133;D;0\x07", 1.5);
        t.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07", 1.6);
        t
    }

    /// What bash with TermAI's hooks prints around a prompt (OSC 7, A, prompt, B).
    const BASH_PROMPT: &[u8] = b"\x1b]7;file://nexsite/home/matt\x07\x1b]133;A\x07\x1b[01;32mmatt@nexsite\x1b[00m:\x1b[01;34m~\x1b[00m$ \x1b]133;B\x07\x1b[K";

    #[test]
    fn the_agents_command_becomes_a_folded_ai_block() {
        // The live path: the shell sits at its prompt, the agent marks the next block
        // as its own, types the command (leading space), the shell echoes it, then
        // C · output · D, and the next prompt.
        let mut t = Terminal::new(120, 12, 1000);
        t.feed(BASH_PROMPT, 0.0);
        t.feed(b"ls\r\n\x1b]133;C\x07a  b\r\n\x1b]133;D;0\x07", 0.5);
        t.feed(BASH_PROMPT, 0.6);
        let live = t.blocks.last().filter(|b| b.output.is_none() && t.integration).map(|b| b.id);
        assert!(live.is_some(), "the prompt is a block waiting for its command");
        t.next_is_ai = true;
        let cmd = " for u in https://ifconfig.me https://api.ipify.org; do echo \"$u: $(curl -4 -s -m 5 $u)\"; done; ip -4 route show default; ip -4 -br addr";
        t.feed(format!("{cmd}\r\n").as_bytes(), 1.0);
        t.feed(b"\x1b]133;C\x07", 1.0);
        t.feed(b"https://ifconfig.me: 103.96.7.90\r\nhttps://api.ipify.org: 103.96.7.90\r\ndefault via 172.16.4.1 dev enX0 proto static\r\n", 2.0);
        assert!(t.blocks.last().unwrap().ai, "marked as the AI's while it runs");
        t.feed(b"\x1b]133;D;0\x07", 2.4);
        t.feed(BASH_PROMPT, 2.5);
        let b = t.blocks.iter().find(|b| Some(b.id) == live).expect("the step's block is the command's");
        assert!(b.ai && b.is_collapsed(), "a folded AI block");
        assert!(b.command.starts_with("for u in"), "{}", b.command);
        assert_eq!(b.exit, Some(0));
        assert!(b.duration(3.0).is_some());
        assert!(!t.blocks[0].ai, "the person's own command stays theirs");
        assert!(!t.next_is_ai, "the mark was used up");
        // The next thing typed at the prompt is the person's again.
        t.feed(b"pwd\r\n\x1b]133;C\x07/home/matt\r\n\x1b]133;D;0\x07", 3.0);
        assert!(!t.blocks.iter().rev().find(|b| b.command == "pwd").unwrap().ai);
    }

    #[test]
    fn a_redrawn_prompt_keeps_the_agents_block() {
        // The agent picks the live prompt's block, then the prompt is drawn again
        // (readline on a resize) before the command is typed: the card's block is
        // still the one the command runs in.
        let mut t = Terminal::new(120, 12, 1000);
        t.feed(BASH_PROMPT, 0.0);
        let live = t.blocks.last().filter(|b| b.output.is_none() && t.integration).map(|b| b.id);
        t.next_is_ai = true;
        t.feed(b"\r", 0.2);
        t.feed(BASH_PROMPT, 0.2);
        t.feed(b" uptime\r\n\x1b]133;C\x07 up 3 days\r\n\x1b]133;D;0\x07", 1.0);
        t.feed(BASH_PROMPT, 1.1);
        let b = t.blocks.iter().find(|b| Some(b.id) == live).expect("the step's block survived the redraw");
        assert_eq!(b.command, "uptime");
        assert!(b.ai && b.finished);
        assert_eq!(t.blocks.iter().filter(|b| b.output.is_some()).count(), 1);
        assert!(t.blocks.last().unwrap().id > b.id, "the next prompt gets a new block");
    }

    #[test]
    fn an_ai_command_without_a_c_marker_is_still_the_ais() {
        // Older bash hooks printed C from PROMPT_COMMAND (before A), never before the
        // command: the block only learns its command at D.
        let mut t = Terminal::new(80, 10, 1000);
        t.feed(b"\x1b]133;C\x07", 0.0);
        t.feed(BASH_PROMPT, 0.0);
        t.next_is_ai = true;
        t.feed(b" ip -4 -br addr\r\nlo  UNKNOWN  127.0.0.1/8\r\n\x1b]133;D;0\x07\x1b]133;C\x07", 1.0);
        t.feed(BASH_PROMPT, 1.1);
        let b = &t.blocks[0];
        assert_eq!(b.command, "ip -4 -br addr");
        assert!(b.ai && b.is_collapsed());
        assert!(!t.next_is_ai);
    }

    #[test]
    fn ai_blocks_fold_by_default() {
        let mut t = with_ai_block(3);
        assert!(!t.blocks[0].ai && !t.blocks[0].is_collapsed());
        assert!(t.blocks[1].ai && t.blocks[1].is_collapsed());
        // The live prompt (no output yet) never folds.
        t.blocks[2].collapsed = Some(true);
        assert!(!t.blocks[2].is_collapsed());
        let (h, a) = (t.blocks[0].id, t.blocks[1].id);
        t.set_block_collapsed(a, false);
        t.set_block_collapsed(h, true);
        assert!(!t.blocks[1].is_collapsed());
        assert!(t.blocks[0].is_collapsed());
    }

    #[test]
    fn folded_block_is_one_line() {
        let t = with_ai_block(30);
        let cursor = t.cursor_abs();
        let folds = t.folds(cursor);
        // Rows: 0-1 echo hi, 2 the AI prompt, 3-32 its output, 33 the next prompt.
        assert_eq!(folds, vec![Fold { block: 1, from: 2, to: 32, hidden: false }]);
        assert_eq!(cursor, 33);
        let lines = lines_up(&folds, &[], (cursor, None), 0, 10);
        assert_eq!(lines, vec![Line::Row(0), Line::Row(1), Line::Fold(0), Line::Row(33)]);
        // At the very top the view goes down past the fold to stay full.
        assert_eq!(lines_down(&folds, &[], 0, 40, 5), vec![Line::Row(0), Line::Row(1), Line::Fold(0), Line::Row(33), Line::Row(34)]);
        assert_eq!(fold_at(&folds, 1), None);
        assert_eq!(fold_at(&folds, 2), Some(0));
        assert_eq!(fold_at(&folds, 32), Some(0));
        assert_eq!(fold_at(&folds, 33), None);
    }

    #[test]
    fn scrolling_steps_over_a_fold() {
        let folds = vec![Fold { block: 0, from: 10, to: 50, hidden: false }];
        // Up from the row below the fold: onto the header (stood on at its last row), then above it.
        assert_eq!(step_bottom(&folds, 51, 1), 50);
        assert_eq!(step_bottom(&folds, 51, 2), 9);
        assert_eq!(step_bottom(&folds, 30, 1), 9);
        // Down: onto the header, then past it.
        assert_eq!(step_bottom(&folds, 9, -1), 50);
        assert_eq!(step_bottom(&folds, 9, -2), 51);
        assert_eq!(step_bottom(&folds, 60, 0), 60);
    }

    #[test]
    fn running_ai_block_keeps_a_live_tail() {
        let mut t = Terminal::new(40, 10, 1000);
        t.next_is_ai = true;
        t.feed(prompt("apt-get install nginx").as_bytes(), 0.0);
        let out: String = (1..=20).map(|i| format!("Get:{i}\r\n")).collect();
        t.feed(out.as_bytes(), 0.5);
        assert!(t.blocks[0].running() && t.blocks[0].is_collapsed());
        let cursor = t.cursor_abs();
        // Rows: 0 prompt, 1-20 output, 21 the cursor; the last four output rows stay.
        assert_eq!(cursor, 21);
        assert_eq!(t.folds(cursor), vec![Fold { block: 0, from: 0, to: 16, hidden: false }]);
        assert_eq!(t.output_lines(&t.blocks[0].clone(), cursor), 20);
        // Little output so far: only the prompt and command fold.
        let mut t = Terminal::new(40, 10, 1000);
        t.next_is_ai = true;
        t.feed(prompt("sleep 5").as_bytes(), 0.0);
        let cursor = t.cursor_abs();
        assert_eq!(t.folds(cursor), vec![Fold { block: 0, from: 0, to: 0, hidden: false }]);
    }

    #[test]
    fn nothing_folds_on_the_alternate_screen() {
        let mut t = with_ai_block(5);
        t.feed(b"\x1b[?1049h", 2.0);
        assert!(t.folds(t.cursor_abs()).is_empty());
        t.feed(b"\x1b[?1049l", 2.5);
        assert_eq!(t.folds(t.cursor_abs()).len(), 1);
    }

    #[test]
    fn selection_copies_a_folded_block_as_its_command() {
        let mut t = with_ai_block(30);
        t.sel_start = Some((0, 0));
        t.sel_end = Some((33, 39));
        t.update_selection_text();
        let text = t.selection_text().unwrap();
        assert_eq!(text, "me@box:~$ echo hi\nhi\nip route; ufw status\n$");
        // Unfolded, the output is copied too.
        let id = t.blocks[1].id;
        t.set_block_collapsed(id, false);
        t.update_selection_text();
        let text = t.selection_text().unwrap();
        assert!(text.contains("line 1\n") && text.contains("line 30"), "{text}");
        t.clear_selection();
        assert_eq!(t.selection_text(), None);
    }

    #[test]
    fn reveal_unfolds_and_scrolls_to_the_block() {
        let bottom_of = |t: &Terminal| t.bottom_pos(&[], t.cursor_abs()).0;
        // Near the top of the history the view stops at its first rows.
        let mut t = with_ai_block(60);
        let id = t.blocks[1].id;
        t.reveal_block(id);
        assert!(!t.blocks[1].is_collapsed());
        assert_eq!(t.selected_block, Some(id));
        assert_eq!(bottom_of(&t), t.rows as i64 - 1);
        // Further down: the block's first row (and the one above) two thirds of a screen above the bottom.
        let mut t = Terminal::new(40, 10, 1000);
        t.feed(prompt("seq 40").as_bytes(), 0.0);
        let out: String = (1..=40).map(|i| format!("{i}\r\n")).collect();
        t.feed(format!("{out}\x1b]133;D;0\x07").as_bytes(), 0.5);
        t.next_is_ai = true;
        t.feed(prompt("ip route").as_bytes(), 1.0);
        let out: String = (1..=40).map(|i| format!("route {i}\r\n")).collect();
        t.feed(format!("{out}\x1b]133;D;0\x07").as_bytes(), 1.5);
        t.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07", 1.6);
        let b = t.blocks[1].clone();
        assert!(b.is_collapsed());
        t.reveal_block(b.id);
        assert!(t.scrolled());
        assert_eq!(bottom_of(&t), b.prompt_abs - 1 + 6);
    }

    /// Cards of `rows` rows each, anchored where `anchor_now` says at the time.
    #[test]
    fn counted_lines_match_the_walk() {
        let mut seed = 0x9e3779b97f4a7c15u64;
        let mut rnd = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        for _ in 0..400 {
            // Sorted folds that don't overlap, then cards after rows or folds' last rows.
            let mut folds = vec![];
            let mut a = rnd(5) as i64;
            while a < 120 && folds.len() < 8 {
                let to = a + rnd(12) as i64;
                folds.push(Fold { block: folds.len(), from: a, to, hidden: rnd(3) == 0 });
                a = to + 1 + rnd(15) as i64;
            }
            let mut placed: Vec<Placed> = (0..rnd(6))
                .map(|c| {
                    let r = rnd(140) as i64;
                    Placed { card: c as usize, after: fold_at(&folds, r).map(|f| folds[f].to).unwrap_or(r), rows: 1 + rnd(4) as u16 }
                })
                .collect();
            placed.sort_by_key(|p| p.after);
            for _ in 0..20 {
                let top = rnd(130) as i64;
                let ceil = top - 2 + rnd(80) as i64;
                let all = lines_down(&folds, &placed, top, ceil, usize::MAX);
                assert_eq!(count_lines_before(&folds, &placed, top, ceil, i64::MAX), all.len(), "{top}..{ceil}");
                let p = rnd(150) as i64;
                assert_eq!(count_lines_before(&folds, &placed, top, ceil, p), all.partition_point(|l| line_first(&folds, &placed, l) < p), "{top}..{ceil} before {p}");
            }
        }
    }

    fn card(t: &Terminal, key: u64, rows: u16) -> Card {
        Card { key, anchor: t.anchor_now(), rows }
    }

    #[test]
    fn cards_follow_the_newest_started_block() {
        let mut t = with_ai_block(30);
        // Rows: 0-1 echo hi, 2-32 the folded AI block, 33 the live prompt.
        let ai = t.blocks[1].id;
        assert_eq!(t.anchor_now(), Anchor::Block(ai));
        t.cards = vec![card(&t, 1, 3), card(&t, 2, 2)];
        let cursor = t.cursor_abs();
        let folds = t.folds(cursor);
        let placed = t.placed(&folds, cursor);
        assert_eq!(placed, vec![Placed { card: 0, after: 32, rows: 3 }, Placed { card: 1, after: 32, rows: 2 }]);
        // The fold's header, then the two cards row by row (chat order), then the prompt.
        let lines = lines_up(&folds, &placed, (cursor, None), 0, 20);
        let c = |card, row| Line::Card { card, row };
        assert_eq!(lines, vec![Line::Row(0), Line::Row(1), Line::Fold(0), c(0, 0), c(0, 1), c(0, 2), c(1, 0), c(1, 1), Line::Row(33)]);
        // Only the newest lines fit: the view starts inside the first card.
        assert_eq!(lines_up(&folds, &placed, (cursor, None), 0, 4), vec![c(0, 2), c(1, 0), c(1, 1), Line::Row(33)]);
        // A card line maps back to its row and place.
        assert_eq!(line_pos(&folds, &placed, &c(1, 0)), (32, Some(4)));
        assert_eq!(card_lines_after(&placed, 32), 5);
    }

    #[test]
    fn a_chain_counts_loops_as_one_command() {
        assert_eq!(chain_head("ls -la"), ("ls -la".to_string(), 0));
        let (head, more) = chain_head("python3 -c '\nimport json\nprint(1)\n'");
        assert!(!head.contains('\n'), "{head:?}");
        assert_eq!((head.as_str(), more), ("python3 -c ' …", 0));
        assert_eq!(chain_head("ip -br addr; ip route && ufw status").1, 2);
        let (head, more) = chain_head("for u in a b; do echo \"$u\"; done; ip -4 route show default; ip -4 -br addr");
        assert_eq!((head.as_str(), more), ("for u in a b", 2));
    }

    #[test]
    fn a_block_drawn_by_its_card_takes_no_lines() {
        let mut t = with_ai_block(30);
        // Rows: 0-1 echo hi, 2-32 the AI block (owned by a card), 33 the live prompt.
        let ai = t.blocks[1].id;
        t.owned = vec![ai];
        t.cards = vec![card(&t, 1, 3)];
        let cursor = t.cursor_abs();
        let folds = t.folds(cursor);
        assert_eq!(folds, vec![Fold { block: 1, from: 2, to: 32, hidden: true }]);
        let placed = t.placed(&folds, cursor);
        let c = |row| Line::Card { card: 0, row };
        let lines = lines_up(&folds, &placed, (cursor, None), 0, 20);
        assert_eq!(lines, vec![Line::Row(0), Line::Row(1), c(0), c(1), c(2), Line::Row(33)]);
        assert_eq!(lines_down(&folds, &placed, 0, 33, 20), lines);
        // Scrolling steps from the card straight to the row above the block, and back.
        let p = step_pos(&folds, &placed, (32, Some(1)), 1);
        assert_eq!(p, (1, None));
        assert_eq!(lines_up(&folds, &placed, p, 0, 2), vec![Line::Row(0), Line::Row(1)]);
        let p = step_pos(&folds, &placed, (1, None), -1);
        assert_eq!(p, (32, Some(1)));
        assert_eq!(lines_up(&folds, &placed, p, 0, 1), vec![c(0)]);
        // Standing "on" the hidden block itself is standing on the line before it.
        assert_eq!(step_pos(&folds, &placed, (20, Some(0)), 0), (1, None));
        // Without its card (AI hidden, or the card gone) the block folds as before.
        t.owned.clear();
        assert!(!t.folds(cursor)[0].hidden);
        // A running block is never taken out of the grid.
        let mut t = Terminal::new(40, 10, 1000);
        t.next_is_ai = true;
        t.feed(prompt("apt-get install -y nginx").as_bytes(), 0.0);
        t.feed(b"Reading package lists...\r\n", 0.5);
        t.owned = vec![t.blocks[0].id];
        assert!(t.folds(t.cursor_abs()).iter().all(|f| !f.hidden));
    }

    #[test]
    fn a_running_block_keeps_its_cards_under_its_live_end() {
        let mut t = Terminal::new(40, 10, 1000);
        t.feed(prompt("tail -f log").as_bytes(), 0.0);
        t.feed(b"one\r\ntwo\r\n", 0.5);
        t.cards = vec![card(&t, 1, 2)];
        // Rows: 0 prompt, 1-2 output, 3 the cursor.
        assert_eq!(t.placed(&[], t.cursor_abs())[0].after, 3);
        t.feed(b"three\r\n", 1.0);
        assert_eq!(t.placed(&[], t.cursor_abs())[0].after, 4);
        // Finished, with the next prompt on row 4: the card sits between them.
        t.feed(b"\x1b]133;D;0\x07", 1.5);
        t.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07", 1.6);
        assert_eq!(t.placed(&[], t.cursor_abs())[0].after, 3);
        assert_eq!(t.cursor_abs(), 4);
    }

    #[test]
    fn without_blocks_cards_go_above_the_prompt_line() {
        let mut t = Terminal::new(40, 10, 1000);
        t.feed(b"$ ls\r\na b\r\n$ ", 0.0);
        assert_eq!(t.anchor_now(), Anchor::Row(1, 0, 0));
        t.cards = vec![card(&t, 1, 2)];
        let placed = t.placed(&[], t.cursor_abs());
        assert_eq!(lines_up(&[], &placed, (2, None), 0, 10), vec![Line::Row(0), Line::Row(1), Line::Card { card: 0, row: 0 }, Line::Card { card: 0, row: 1 }, Line::Row(2)]);
    }

    #[test]
    fn cards_before_a_prompt_on_the_first_row_come_before_it() {
        // A new tab (or one just cleared): the live prompt is the history's first row.
        let mut t = Terminal::new(40, 10, 1000);
        t.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07", 0.0);
        assert_eq!(t.anchor_now(), Anchor::Row(-1, 0, 0));
        t.cards = vec![card(&t, 1, 2), card(&t, 2, 3)];
        let cursor = t.cursor_abs();
        let placed = t.placed(&[], cursor);
        assert!(placed.iter().all(|p| p.after == -1));
        // Before the prompt row, so hiding the live prompt (blocks view) leaves them.
        let c = |card, row| Line::Card { card, row };
        let lines = lines_up(&[], &placed, (cursor, None), 0, 10);
        assert_eq!(lines, vec![c(0, 0), c(0, 1), c(1, 0), c(1, 1), c(1, 2), Line::Row(0)]);
        assert_eq!(lines_from_top(&[], &placed, 0, 9, 6), lines);
        assert_eq!(count_from_top(&[], &placed, 0, 0, i64::MAX), 6);
        assert_eq!(count_from_top(&[], &placed, 0, 0, 0), 5);
        // Scrolling up from the prompt steps through them.
        assert_eq!(step_pos(&[], &placed, (0, Some(0)), 1), (-1, None));
        assert_eq!(lines_up(&[], &placed, (-1, Some(2)), 0, 10), vec![c(0, 0), c(0, 1)]);
        // `cls` (CSI 2 J): the new prompt is the screen's first row, above it the old rows.
        let mut t = Terminal::new(40, 10, 1000);
        t.feed(b"$ ls\r\na b\r\n", 0.0);
        t.feed(b"\x1b[H\x1b[2J\x1b]133;A\x07$ \x1b]133;B\x07", 0.5);
        let floor = t.clear_floor;
        assert_eq!(t.anchor_now(), Anchor::Row(floor - 1, 1, 0));
        t.cards = vec![card(&t, 1, 2)];
        let cursor = t.cursor_abs();
        let placed = t.placed(&[], cursor);
        assert_eq!(lines_up(&[], &placed, (cursor, None), floor, 10), vec![c(0, 0), c(0, 1), Line::Row(floor)]);
    }

    #[test]
    fn scrolling_steps_through_card_rows() {
        let folds = vec![Fold { block: 0, from: 10, to: 50, hidden: false }];
        let placed = vec![Placed { card: 0, after: 50, rows: 3 }];
        // From the row under the cards, up: the cards' rows one by one, then the fold, then above it.
        assert_eq!(step_pos(&folds, &placed, (51, None), 1), (50, None));
        assert_eq!(step_pos(&folds, &placed, (51, None), 2), (50, Some(2)));
        assert_eq!(step_pos(&folds, &placed, (51, None), 4), (50, Some(0)));
        assert_eq!(step_pos(&folds, &placed, (51, None), 5), (9, None));
        // And back down.
        assert_eq!(step_pos(&folds, &placed, (9, None), -1), (50, Some(0)));
        assert_eq!(step_pos(&folds, &placed, (50, Some(0)), -3), (50, None));
        assert_eq!(step_pos(&folds, &placed, (50, None), -1), (51, None));
        // The view ending inside a card shows its first rows only.
        assert_eq!(lines_up(&folds, &placed, (50, Some(1)), 0, 3), vec![Line::Row(9), Line::Fold(0), Line::Card { card: 0, row: 0 }]);
        assert!(pos_key(&placed, (50, Some(1))) < pos_key(&placed, (50, None)));
    }

    #[test]
    fn scrolled_back_the_view_stays_put_across_cards() {
        let mut t = Terminal::new(40, 6, 1000);
        t.feed(prompt("seq 30").as_bytes(), 0.0);
        let out: String = (1..=30).map(|i| format!("{i}\r\n")).collect();
        t.feed(format!("{out}\x1b]133;D;0\x07").as_bytes(), 0.5);
        t.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07", 0.6);
        t.cards = vec![card(&t, 1, 4)];
        let cursor = t.cursor_abs();
        let placed = t.placed(&[], cursor);
        assert_eq!(placed[0].after, 30);
        // Two lines up from the live end: inside the card.
        let up2 = step_pos(&[], &placed, t.bottom_pos(&placed, cursor), 2);
        assert_eq!(up2, (30, Some(3)));
        t.set_pos(up2, &[], &placed);
        assert!(t.scrolled());
        assert_eq!(t.bottom_pos(&placed, cursor), (30, Some(3)));
        // Back down past the end: live again.
        let down = step_pos(&[], &placed, up2, -5);
        t.set_pos(down, &[], &placed);
        assert!(!t.scrolled());
    }

    #[test]
    fn no_cards_on_the_alternate_screen() {
        let mut t = with_ai_block(5);
        t.cards = vec![card(&t, 1, 2)];
        t.feed(b"\x1b[?1049h", 2.0);
        assert!(t.placed(&[], t.cursor_abs()).is_empty());
        t.feed(b"\x1b[?1049l", 2.5);
        let cursor = t.cursor_abs();
        assert_eq!(t.placed(&t.folds(cursor), cursor).len(), 1);
    }

    #[test]
    fn cleared_anchors_drop_out() {
        // `clear` (CSI 2 J): the blocks on screen and the rows there go.
        let mut t = with_ai_block(3);
        let on_block = card(&t, 1, 2);
        t.integration = false;
        let on_row = card(&t, 2, 2);
        t.integration = true;
        t.cards = vec![on_block, on_row];
        assert!(t.anchor_alive(on_block.anchor) && t.anchor_alive(on_row.anchor));
        t.feed(b"\x1b[H\x1b[2J", 3.0);
        assert!(!t.anchor_alive(on_block.anchor));
        assert!(!t.anchor_alive(on_row.anchor));
        // Ctrl+L / Clear in TermAI: everything goes.
        let mut t = with_ai_block(3);
        let a = t.anchor_now();
        t.clear_view();
        assert!(!t.anchor_alive(a));
        // Rows that scrolled out of the history take their cards with them.
        let mut t = Terminal::new(20, 5, 3);
        t.feed(b"$ ", 0.0);
        let a = t.anchor_now();
        let out: String = (1..=30).map(|i| format!("{i}\r\n")).collect();
        t.feed(out.as_bytes(), 1.0);
        assert!(!t.anchor_alive(a));
    }

    #[test]
    fn splits_command_chains_for_the_header() {
        assert_eq!(split_chain("ip -br addr; ip route; sudo ufw status verbose; sudo nft list ruleset").len(), 4);
        assert_eq!(split_chain("a && b || c\nd"), vec!["a", "b", "c", "d"]);
        assert_eq!(split_chain("ps aux | grep 'x; y' && echo \"a;b\""), vec!["ps aux | grep 'x; y'", "echo \"a;b\""]);
        assert_eq!(split_chain("echo a\\;b"), vec!["echo a\\;b"]);
        assert!(split_chain("  ").is_empty());
    }

    /// A new session: a few rows, no scrollback, then a prompt card far taller than
    /// the view (a long paste) and the AI's reply card.
    fn tall_card_session() -> Terminal {
        let mut t = Terminal::new(80, 10, 1000);
        t.feed(b"Welcome\r\n$ ", 0.0);
        t.cards = vec![card(&t, 1, 40), card(&t, 2, 3)];
        t
    }

    #[test]
    fn a_tall_card_above_zero_scrollback_scrolls_to_its_first_row() {
        let mut t = tall_card_session();
        assert_eq!(t.parser.screen().scrollback_len(), 0);
        let cursor = t.cursor_abs();
        let placed = t.placed(&[], cursor);
        let live = t.bottom_pos(&placed, cursor);
        // Live: only the newest lines (the prompt card's top is cut off).
        assert!(!lines_up(&[], &placed, live, 0, 10).contains(&Line::Card { card: 0, row: 0 }));
        // One line up: the view really moves by one line.
        t.scroll_lines(1);
        assert!(t.scrolled());
        assert_eq!(t.bottom_pos(&placed, cursor), step_pos(&[], &placed, live, 1));
        // All the way up: the first rows, then the card from its first row.
        t.scroll_lines(1000);
        assert!(t.scrolled());
        let top = lines_up(&[], &placed, t.bottom_pos(&placed, cursor), 0, 10);
        assert_eq!(&top[..3], &[Line::Row(0), Line::Card { card: 0, row: 0 }, Line::Card { card: 0, row: 1 }]);
        // Row by row back down through the card to the live end.
        let mut seen = vec![];
        for _ in 0..60 {
            if !t.scrolled() {
                break;
            }
            t.scroll_lines(-1);
            seen.push(t.bottom_pos(&placed, cursor));
        }
        assert!(!t.scrolled(), "back at the live end");
        assert!(seen.len() > 30, "stepped line by line: {}", seen.len());
        assert!(seen.windows(2).all(|w| pos_key(&placed, w[0]) < pos_key(&placed, w[1])));
    }

    #[test]
    fn a_card_taller_than_the_view_with_history_scrolls_through() {
        // Some scrollback, the tall card inside the first screenful of rows.
        let mut t = Terminal::new(80, 10, 1000);
        t.feed(b"$ ", 0.0);
        let anchor = t.anchor_now();
        let out: String = (1..=14).map(|i| format!("{i}\r\n")).collect();
        t.feed(out.as_bytes(), 1.0);
        assert!(t.parser.screen().scrollback_len() > 0);
        t.cards = vec![Card { key: 1, anchor, rows: 25 }];
        let cursor = t.cursor_abs();
        let placed = t.placed(&[], cursor);
        let mut seen = std::collections::HashSet::new();
        let mut last = t.bottom_pos(&placed, cursor);
        for _ in 0..80 {
            t.scroll_lines(1);
            let p = t.bottom_pos(&placed, cursor);
            assert!(pos_key(&placed, p) <= pos_key(&placed, last));
            last = p;
            seen.extend(lines_up(&[], &placed, p, 0, 10));
        }
        // Every card row was in view on the way up.
        for row in 0..25u16 {
            assert!(seen.contains(&Line::Card { card: 0, row }), "card row {row} never showed");
        }
        let top = lines_up(&[], &placed, t.bottom_pos(&placed, cursor), 0, 10);
        // The card was asked above the prompt on the first row: it comes first.
        assert_eq!(top.first(), Some(&Line::Card { card: 0, row: 0 }));
    }

    /// Draws the terminal headless for `frames` frames with `events` in the first,
    /// the pointer at `at`, and a widget over the cards like ai_timeline.rs's.
    /// `docker ps -a` in a narrow terminal: its rows wrap into a jumble; the block shows
    /// one tidy line per container, the rows it doesn't need take no lines, and
    /// "raw output" brings the program's text back.
    #[test]
    fn docker_ps_draws_as_a_table() {
        let mut t = Terminal::new(70, 30, 1000);
        let ps = "CONTAINER ID   IMAGE                     COMMAND                  CREATED       STATUS                  PORTS                                         NAMES\r\n\
                  a1b2c3d4e5f6   gitlab/gitlab-ce:latest   \"/assets/wrapper\"        2 hours ago   Up 2 hours (healthy)    0.0.0.0:80->80/tcp, [::]:80->80/tcp           gitlab\r\n\
                  0f9e8d7c6b5a   postgres:16               \"docker-entrypoint.s…\"   3 days ago    Exited (1) 3 days ago                                                 db\r\n";
        t.feed(prompt("docker ps -a").as_bytes(), 1.0);
        t.feed(ps.as_bytes(), 1.2);
        t.feed(b"\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07", 1.3);
        let b = t.blocks[0].clone();
        assert!(b.table.is_some(), "parsed as a table");
        let end = t.end_abs();
        let (first, lines, last) = t.table_layout(0, end).expect("laid out");
        assert_eq!(lines.len(), 3, "heading + one line per container: {lines:?}");
        assert!(last - first + 1 > 3, "the raw rows wrapped");
        let folds = t.folds(end);
        assert_eq!(folds, vec![Fold { block: 0, from: first + 3, to: last, hidden: true }]);
        // Drawn: the block ends with the table.
        let ctx = egui::Context::default();
        let out = show_frames(&ctx, &mut t, egui::pos2(5.0, 5.0), vec![], 2.0, 2);
        assert!(out.response.is_some());
        t.blocks[0].raw = true;
        assert!(t.table_layout(0, end).is_none());
        assert!(t.folds(end).is_empty());
        // The table follows a rewrap.
        t.blocks[0].raw = false;
        t.rewrap(120, 30);
        let (first2, lines2, _) = t.table_layout(0, t.end_abs()).expect("still a table");
        assert_eq!(lines2.len(), 3);
        assert!(t.abs_text(first2, first2).starts_with("CONTAINER ID"));
        let _ = first;
    }

    fn show_frames(ctx: &egui::Context, t: &mut Terminal, at: egui::Pos2, events: Vec<egui::Event>, t0: f64, frames: usize) -> TermOutput {
        let theme = theme_by_name(DEFAULT_THEME);
        let mut last = TermOutput::default();
        let mut events = Some(events);
        for f in 0..frames {
            let mut ev = events.take().unwrap_or_default();
            ev.insert(0, egui::Event::PointerMoved(at));
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(900.0, 260.0))),
                time: Some(t0 + f as f64 / 60.0),
                events: ev,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let rect = ui.available_rect_before_wrap();
                    let o = ViewOpts { theme: &theme, font_size: 14.0, line_height: 1.2, blink: false, now: t0, reserve_bottom: 0.0, hide_live_prompt: false, keys_to_editor: false, error_hint: None, force_hover: None, active: true, osc52_clipboard: false, attention: None, ai: true, remote_block: None };
                    last = t.show(ui, egui::Id::unique("t"), rect, &o);
                    for (k, r) in &last.cards {
                        ui.interact(r.intersect(last.clip.unwrap()), egui::Id::unique(("card", *k)), Sense::click_and_drag());
                    }
                });
            });
            out.textures_delta.clear();
        }
        last
    }

    #[test]
    fn a_degenerate_rect_never_shrinks_the_shell() {
        // A minimised window (or a pane squeezed to nothing) reports a tiny rect: the
        // terminal keeps its last good size instead of telling the shell it is a sliver.
        let ctx = egui::Context::default();
        let theme = theme_by_name(DEFAULT_THEME);
        let mut t = Terminal::new(120, 30, 100);
        let frame = |t: &mut Terminal, size: Vec2, time: f64| {
            let mut res = None;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(1200.0, 800.0))), time: Some(time), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                let o = ViewOpts { theme: &theme, font_size: 14.0, line_height: 1.2, blink: false, now: time, reserve_bottom: 0.0, hide_live_prompt: false, keys_to_editor: false, error_hint: None, force_hover: None, active: true, osc52_clipboard: false, attention: None, ai: true, remote_block: None };
                res = t.show(ui, egui::Id::unique("t"), Rect::from_min_size(egui::pos2(0.0, 0.0), size), &o).resized;
            });
            out.textures_delta.clear();
            res
        };
        for (k, size) in [Vec2::ZERO, Vec2::new(40.0, 20.0), Vec2::new(-5.0, 300.0), Vec2::new(900.0, 2.0)].into_iter().enumerate() {
            assert_eq!(frame(&mut t, size, k as f64), None, "{size:?}");
            assert_eq!((t.cols, t.rows), (120, 30));
        }
        // A real rect still resizes it.
        assert!(frame(&mut t, Vec2::new(700.0, 400.0), 9.0).is_some());
        assert!(t.cols >= MIN_COLS && t.cols < 120);
    }

    #[test]
    fn the_wheel_over_a_card_reaches_the_top_of_a_tall_prompt_card() {
        let ctx = egui::Context::default();
        let mut t = tall_card_session();
        let out = show_frames(&ctx, &mut t, egui::pos2(300.0, 120.0), vec![], 0.0, 3);
        let clip = out.clip.unwrap();
        let first = |o: &TermOutput| o.cards.iter().find(|c| c.0 == 1).map(|c| c.1);
        // Live: the tall card's top is above the view.
        assert!(first(&out).is_none_or(|r| r.top() < clip.top()));
        let wheel = |dy: f32| egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, dy), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Default::default() };
        // Notch by notch (the pointer over the card): the card moves down, line by line.
        let mut tops = vec![];
        let mut now = 1.0;
        for _ in 0..40 {
            let o = show_frames(&ctx, &mut t, egui::pos2(300.0, 120.0), vec![wheel(50.0)], now, 12);
            now += 1.0;
            tops.push(first(&o).map(|r| r.top()));
        }
        assert!(t.scrolled());
        let o = show_frames(&ctx, &mut t, egui::pos2(300.0, 120.0), vec![], now, 2);
        now += 1.0;
        let r = first(&o).expect("the prompt card is in view");
        assert!(r.top() >= o.clip.unwrap().top(), "the card's first row shows: {r:?} in {:?}", o.clip);
        let known: Vec<f32> = tops.iter().flatten().copied().collect();
        assert!(known.windows(2).all(|w| w[1] >= w[0]), "the card only moved down: {known:?}");
        assert!(known.len() > 3);
        // And back down to the live end ("Jump to latest" isn't needed).
        for _ in 0..60 {
            show_frames(&ctx, &mut t, egui::pos2(300.0, 120.0), vec![wheel(-50.0)], now, 12);
            now += 1.0;
        }
        assert!(!t.scrolled(), "still at {:?} (rows {}, wheel {})", t.at, t.rows, t.wheel);
    }

    #[test]
    fn clear_sequences_work_across_chunk_boundaries() {
        let mut t = with_ai_block(3);
        let before_clears = t.clears;
        // Split CSI 2 J right across chunks: "\x1b[2" then "J".
        t.feed(b"\x1b[H\x1b[2", 3.0);
        assert_eq!(t.clears, before_clears);
        t.feed(b"J", 3.1);
        assert_eq!(t.clears, before_clears + 1);
        assert!(t.blocks.is_empty());

        // Split CSI 3 J byte-by-byte after filling scrollback.
        let mut t2 = Terminal::new(20, 5, 50);
        for i in 0..15 {
            t2.feed(format!("row {i}\r\n").as_bytes(), 0.0);
        }
        let sb_before = t2.parser.screen().scrollback_len() as i64;
        assert!(sb_before > 0);
        for b in b"\x1b[3J" {
            t2.feed(&[*b], 1.0);
        }
        assert_eq!(t2.parser.screen().scrollback_len(), 0);
        assert_eq!(t2.parser.callbacks().evicted, sb_before);
    }

    #[test]
    fn split_ai_clears_preserve_history_and_parse_following_text() {
        for split in 1..4 {
            let mut t = Terminal::new(40, 6, 100);
            t.ai_running = true;
            t.feed(b"history\r\nold screen\x1b[H", 0.0);
            for seq in [b"\x1b[2J", b"\x1b[3J"] {
                t.feed(&seq[..split], 1.0);
                t.feed(&seq[split..], 1.1);
            }
            t.feed(b"after", 1.2);
            assert_eq!(t.parser.screen().contents(), "after", "split at {split}");
            assert_eq!(t.abs_text(0, 1), "history\nold screen\n", "split at {split}");
        }
    }

    #[test]
    fn split_clear_prefix_that_becomes_a_cursor_move_is_processed_once() {
        let mut t = Terminal::new(40, 6, 100);
        for byte in b"first\x1b[2;3Hsecond" {
            t.feed(&[*byte], 0.0);
        }
        assert_eq!(t.parser.screen().contents(), "first\n  second");
    }

    #[test]
    fn clear_in_same_read_as_output_start_keeps_command_and_output() {
        for ai in [false, true] {
            let mut t = Terminal::new(40, 8, 100);
            t.feed(b"history\r\n\x1b]133;A\x07$ \x1b]133;B\x07", 0.0);
            let id = t.blocks[0].id;
            t.next_is_ai = ai;
            t.feed(b"clear; echo hi\r\n\x1b]133;C\x07\x1b[H\x1b[2J\x1b[3Jhi\r\n\x1b]133;D;0\x07", 1.0);
            let b = t.blocks.iter().find(|b| b.id == id).expect("lost the running block");
            assert_eq!(b.command, "clear; echo hi");
            assert_eq!(b.ai, ai);
            assert!(b.finished);
            assert_eq!(b.output_text.as_deref(), Some("hi"));
            assert_eq!(t.parser.screen().scrollback_len() > 0, ai);
        }
    }

    #[test]
    fn ai_command_clear_preserves_scrollback_blocks_and_cards() {
        // Prior finished AI block + anchored AI card + scrollback, then a running AI
        // command emits `clear` (CSI H, CSI 2 J, CSI 3 J) followed by output.
        let mut t = Terminal::new(40, 8, 200);
        for i in 0..10 {
            t.feed(format!("history {i}\r\n").as_bytes(), 0.0);
        }
        t.next_is_ai = true;
        t.feed(prompt("echo first").as_bytes(), 1.0);
        t.feed(b"first output\r\n\x1b]133;D;0\x07", 1.2);
        let first_block = t.blocks[0].id;
        let card1 = card(&t, 1, 3);
        t.cards = vec![card1];
        t.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07", 1.3);

        // Start a second AI command that runs `clear; echo after`.
        t.next_is_ai = true;
        t.feed(b"clear; echo after\r\n\x1b]133;C\x07", 2.0);
        let running_id = t.blocks.last().unwrap().id;
        let sb_before = t.parser.screen().scrollback_len();
        assert!(sb_before > 0);

        t.feed(b"\x1b[H\x1b[2J\x1b[3J", 2.1);
        t.feed(b"after output\r\n\x1b]133;D;0\x07", 2.2);
        t.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07", 2.3);

        // Scrollback was preserved (not wiped by 3J), prior block and card survive,
        // and the running AI block stayed intact with its post-clear output.
        assert!(t.parser.screen().scrollback_len() >= sb_before, "scrollback should not shrink");
        assert!(t.blocks.iter().any(|b| b.id == first_block), "first block vanished");
        assert!(t.anchor_alive(card1.anchor), "card anchor vanished after AI clear");
        let second = t.blocks.iter().find(|b| b.id == running_id).expect("running AI block vanished");
        assert!(second.finished);
        assert!(second.output_text.as_deref().unwrap_or("").contains("after output"), "post-clear output missing: {:?}", second.output_text);

        // Also works without OSC 133 when `ai_running` is set.
        let mut t2 = Terminal::new(40, 6, 200);
        t2.feed(b"$ ls\r\na\r\nb\r\n$ ", 0.0);
        let row_card = card(&t2, 2, 2);
        t2.cards = vec![row_card];
        t2.ai_running = true;
        t2.feed(b"clear; echo ok\r\n\x1b[H\x1b[2J\x1b[3Jok\r\n", 1.0);
        assert!(t2.anchor_alive(row_card.anchor), "row-anchored card vanished during ai_running clear");
        assert!(t2.parser.screen().scrollback_len() > 0, "scrollback wiped during ai_running clear");
    }

    #[test]
    fn user_command_clear_preserves_running_block() {
        let mut t = Terminal::new(40, 8, 100);
        t.feed(prompt("clear; echo hi").as_bytes(), 0.0);
        let id = t.blocks[0].id;
        t.feed(b"\x1b[H\x1b[2Jhi\r\n\x1b]133;D;0\x07", 0.5);
        t.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07", 0.6);
        let b = t.blocks.iter().find(|b| b.id == id).expect("running block dropped on 2J");
        assert!(b.finished);
        assert!(b.output_text.as_deref().unwrap_or("").contains("hi"), "output lost: {:?}", b.output_text);
    }

    #[test]
    fn scroll_up_works_when_dock_reserves_bottom_space() {
        let ctx = egui::Context::default();
        // Terminal height ~30 rows, dock reserves ~14 rows (~16 visible rows).
        // Cards total 22 rows: taller than the visible viewport, shorter than `self.rows`.
        let mut t = Terminal::new(60, 30, 1000);
        t.feed(b"\x1b]133;A\x07$ \x1b]133;B\x07", 0.0);
        let a = t.anchor_now();
        t.cards = vec![Card { key: 1, anchor: a, rows: 10 }, Card { key: 2, anchor: a, rows: 12 }];

        let theme = theme_by_name(DEFAULT_THEME);
        let run_frame = |t: &mut Terminal, events: Vec<egui::Event>, now: f64| -> TermOutput {
            let mut out = TermOutput::default();
            let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 560.0))), time: Some(now), ..Default::default() };
            raw.events.push(egui::Event::PointerMoved(egui::pos2(300.0, 120.0)));
            raw.events.extend(events);
            let mut full = ctx.run_ui(raw, |ui| {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
                    let o = ViewOpts { theme: &theme, font_size: 14.0, line_height: 1.2, blink: false, now, reserve_bottom: 240.0, hide_live_prompt: true, keys_to_editor: false, error_hint: None, force_hover: None, active: true, osc52_clipboard: false, attention: None, ai: true, remote_block: None };
                    out = t.show(ui, egui::Id::unique("term_dock_scroll"), ui.available_rect_before_wrap(), &o);
                });
            });
            full.textures_delta.clear();
            out
        };

        let mut now = 0.0;
        let mut out = TermOutput::default();
        for _ in 0..4 {
            out = run_frame(&mut t, vec![], now);
            now += 0.1;
        }
        let clip = out.clip.unwrap();
        let first_top = |o: &TermOutput| o.cards.iter().find(|c| c.0 == 1).map(|c| c.1.top());
        // Live: card 1 is pushed above the top of the viewport because of the bottom dock.
        assert!(first_top(&out).is_none_or(|top| top < clip.top()), "expected card 1 clipped above top: {:?} in {clip:?}", first_top(&out));
        assert!(t.rows as usize > t.page_rows(), "rows {} should exceed vis_rows {}", t.rows, t.page_rows());

        let wheel = |dy: f32| egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0.0, dy), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Default::default() };
        for _ in 0..20 {
            out = run_frame(&mut t, vec![wheel(50.0)], now);
            now += 0.1;
        }
        assert!(t.scrolled(), "scrolling up should stay scrolled when dock hides top lines");
        let top = first_top(&out).expect("card 1 should scroll into view");
        assert!(top >= clip.top() - 1.0, "card 1 top {top} should reach clip.top() {}", clip.top());

        // Scrolling back down returns to live.
        for _ in 0..25 {
            run_frame(&mut t, vec![wheel(-50.0)], now);
            now += 0.1;
        }
        assert!(!t.scrolled(), "scrolling back down should return to live");
    }

    #[test]
    fn terminal_queries_report_exact_cursor_da2_xtversion_and_osc_colors() {
        let mut t = Terminal::new(80, 24, 100);
        t.set_theme_colors(Color32::from_rgb(0xaa, 0xbb, 0xcc), Color32::from_rgb(0x11, 0x22, 0x33));
        // DSR mid-chunk: cursor must be reported right after "hello" (row 1, col 6), not after "world\r\n".
        t.feed(b"hello\x1b[6nworld\r\n", 0.0);
        assert_eq!(String::from_utf8_lossy(&t.replies), "\x1b[1;6R");
        t.replies.clear();

        // DA1, DA2, XTVERSION, OSC 10, OSC 11 (including chunk split).
        t.feed(b"\x1b[c\x1b[>c\x1b[>0", 1.0);
        t.feed(b"q\x1b]10;?\x07\x1b]11;?\x1b\\", 1.1);
        let replies = String::from_utf8_lossy(&t.replies);
        assert!(replies.contains("\x1b[?62;22c"), "DA1 missing: {replies:?}");
        assert!(replies.contains("\x1b[>0;10;1c"), "DA2 missing: {replies:?}");
        assert!(replies.contains("\x1bP>|TermAI\x1b\\"), "XTVERSION missing: {replies:?}");
        assert!(replies.contains("\x1b]10;rgb:aaaa/bbbb/cccc\x1b\\"), "OSC 10 missing: {replies:?}");
        assert!(replies.contains("\x1b]11;rgb:1111/2222/3333\x1b\\"), "OSC 11 missing: {replies:?}");
    }

    #[test]
    fn osc52_clipboard_decoding_and_size_limit() {
        let mut t = Terminal::new(80, 24, 100);
        t.feed(b"\x1b]52;c;aGVsbG8gd29ybGQ=\x07", 0.0);
        assert_eq!(t.pending_clipboard.as_deref(), Some("hello world"));
        t.pending_clipboard = None;
        // Over-limit payload (> 256 KiB decoded) is ignored.
        let huge = "A".repeat(400_000);
        t.feed(format!("\x1b]52;c;{huge}\x07").as_bytes(), 1.0);
        assert_eq!(t.pending_clipboard, None);
    }

    #[test]
    fn osc8_and_url_autodetection() {
        let mut t = Terminal::new(80, 24, 100);
        t.feed(b"See \x1b]8;;https://example.com/docs\x07docs\x1b]8;;\x07 and (https://rust-lang.org/a_(b)).\r\n", 0.0);
        assert_eq!(t.osc8_links.len(), 1);
        assert_eq!(t.osc8_links[0].url, "https://example.com/docs");
        assert_eq!((t.osc8_links[0].start_col, t.osc8_links[0].end_col), (4, 8));
        // Unsafe scheme is ignored.
        t.feed(b"\x1b]8;;javascript:alert(1)\x07bad\x1b]8;;\x07", 0.1);
        assert_eq!(t.osc8_links.len(), 1);
        let urls = find_urls_in_line("Visit (https://rust-lang.org/a_(b)), or http://127.0.0.1:8080/test.");
        assert_eq!(urls.len(), 2);
        assert_eq!(urls[0].2, "https://rust-lang.org/a_(b)");
        assert_eq!(urls[1].2, "http://127.0.0.1:8080/test");
    }

    #[test]
    fn mouse_encoding_and_shift_bypass_for_local_selection() {
        let none = egui::Modifiers::NONE;
        // SGR 1006 press, release, drag, wheel.
        assert_eq!(encode_mouse(vt100::MouseProtocolEncoding::Sgr, 0, 9, 4, true, none).unwrap(), b"\x1b[<0;10;5M");
        assert_eq!(encode_mouse(vt100::MouseProtocolEncoding::Sgr, 0, 9, 4, false, none).unwrap(), b"\x1b[<0;10;5m");
        assert_eq!(encode_mouse(vt100::MouseProtocolEncoding::Sgr, 32, 10, 4, true, none).unwrap(), b"\x1b[<32;11;5M");
        assert_eq!(encode_mouse(vt100::MouseProtocolEncoding::Sgr, 64, 9, 4, true, none).unwrap(), b"\x1b[<64;10;5M");
        // X10 Default encoding.
        assert_eq!(encode_mouse(vt100::MouseProtocolEncoding::Default, 0, 0, 0, true, none).unwrap(), b"\x1b[M !!");
        assert_eq!(encode_mouse(vt100::MouseProtocolEncoding::Default, 0, 0, 0, false, none).unwrap(), b"\x1b[M#!!");

        // Live test: enable SGR mouse reporting (?1000h?1006h); plain click forwards SGR,
        // while Shift+drag bypasses mouse forwarding and selects text locally!
        let ctx = egui::Context::default();
        let mut t = Terminal::new(80, 24, 100);
        t.feed(b"\x1b[?1000h\x1b[?1006hhello world\r\n", 0.0);
        assert!(t.mouse_reporting());
        let p0 = egui::pos2(PAD_L + 4.0, PAD_T + 8.0);
        let p1 = egui::pos2(PAD_L + 80.0, PAD_T + 8.0);
        let press = |pos, pressed, modifiers| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers };
        let o1 = show_frames(&ctx, &mut t, p0, vec![press(p0, true, none)], 1.0, 1);
        assert!(String::from_utf8_lossy(&o1.send).starts_with("\x1b[<0;"), "got {:?}", String::from_utf8_lossy(&o1.send));
        let _ = show_frames(&ctx, &mut t, p0, vec![press(p0, false, none)], 1.1, 1);
        // Shift+drag: must NOT send mouse escape codes and MUST select local text!
        let shift = egui::Modifiers::SHIFT;
        let run_shift = |t: &mut Terminal, at: egui::Pos2, mut ev: Vec<egui::Event>, time: f64| {
            ev.insert(0, egui::Event::PointerMoved(at));
            let theme = theme_by_name(DEFAULT_THEME);
            let mut last = TermOutput::default();
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(900.0, 260.0))),
                time: Some(time),
                events: ev,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let rect = ui.available_rect_before_wrap();
                    let o = ViewOpts { theme: &theme, font_size: 14.0, line_height: 1.2, blink: false, now: time, reserve_bottom: 0.0, hide_live_prompt: false, keys_to_editor: false, error_hint: None, force_hover: None, active: true, osc52_clipboard: false, attention: None, ai: true, remote_block: None };
                    last = t.show(ui, egui::Id::unique("t"), rect, &o);
                });
            });
            out.textures_delta.clear();
            last
        };
        let o2 = run_shift(&mut t, p0, vec![], 1.95);
        assert!(o2.send.is_empty());
        let o2 = run_shift(&mut t, p0, vec![press(p0, true, shift)], 2.0);
        assert!(o2.send.is_empty(), "Shift+press must not forward mouse: {:?}", o2.send);
        let _ = run_shift(&mut t, p0 + Vec2::new(6.0, 0.0), vec![], 2.05);
        let o3 = run_shift(&mut t, p1, vec![], 2.1);
        assert!(o3.send.is_empty());
        let o4 = run_shift(&mut t, p1, vec![press(p1, false, shift)], 2.2);
        assert!(o4.send.is_empty(), "Shift+release must not forward mouse: {:?}", o4.send);
        assert!(
            t.selection_text().is_some_and(|s| s.contains("hello")),
            "sel: {:?}, start={:?}, end={:?}, screen={:?}",
            t.selection_text(),
            t.sel_start,
            t.sel_end,
            t.parser.screen().contents()
        );
    }

    #[test]
    fn ime_commit_sends_utf8_bytes() {
        let ctx = egui::Context::default();
        let mut t = Terminal::new(80, 24, 100);
        let id = egui::Id::unique("ime_t");
        ctx.memory_mut(|m| m.request_focus(id));
        let theme = theme_by_name(DEFAULT_THEME);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(900.0, 300.0))),
            time: Some(1.0),
            events: vec![
                egui::Event::Ime(egui::ImeEvent::Preedit { text: "にほ".into(), active_range_chars: None }),
                egui::Event::Ime(egui::ImeEvent::Commit("日本語".into())),
            ],
            ..Default::default()
        };
        let mut sent = vec![];
        let mut out = ctx.run_ui(input, |ui| {
            let o = ViewOpts { theme: &theme, font_size: 14.0, line_height: 1.2, blink: false, now: 1.0, reserve_bottom: 0.0, hide_live_prompt: false, keys_to_editor: false, error_hint: None, force_hover: None, active: true, osc52_clipboard: false, attention: None, ai: false, remote_block: None };
            sent = t.show(ui, id, ui.available_rect_before_wrap(), &o).send;
        });
        out.textures_delta.clear();
        assert_eq!(sent, "日本語".as_bytes());
        assert!(t.ime_preedit.is_empty());
    }

    #[test]
    fn search_finds_matches_and_navigates() {
        let mut t = Terminal::new(60, 6, 1000);
        for i in 0..30 {
            let word = if i == 2 || i == 15 || i == 28 { "ERROR: boom" } else { "ok" };
            t.feed(format!("line {i} {word}\r\n").as_bytes(), i as f64 * 0.1);
        }
        t.open_search();
        t.search_query = "error".into();
        t.update_search();
        assert_eq!(t.search_matches.len(), 3);
        assert_eq!(t.search_matches[0].0, 2);
        assert_eq!(t.search_matches[1].0, 15);
        assert_eq!(t.search_matches[2].0, 28);
        t.search_current = 2;
        t.search_prev();
        assert_eq!(t.search_current, 1);
        t.search_prev();
        assert_eq!(t.search_current, 0);
        assert!(t.scrolled(), "scrolling to match on row 2");
        t.search_next();
        assert_eq!(t.search_current, 1);
        t.close_search();
        assert!(!t.search_open && t.search_matches.is_empty());
    }

    #[test]
    fn search_finds_wrapped_row_matches_with_multi_row_spans() {
        // 20-column terminal: URL wraps cleanly across row 0 and row 1.
        let mut t = Terminal::new(20, 6, 100);
        t.feed(b"0123456789abcdeWRAP_MATCH_HERE\r\n", 0.0);
        // Row 0: "0123456789abcdeWRAP_" (cols 0..20, wrapped = true)
        // Row 1: "MATCH_HERE"           (cols 0..10, wrapped = false)
        assert!(t.parser.screen().row_wrapped(0));
        t.open_search();
        t.search_query = "wrap_match_here".into();
        t.update_search();
        assert_eq!(t.search_matches.len(), 1);
        assert_eq!(t.search_matches[0], (0, 15, 20));
        assert_eq!(t.search_spans, vec![(0, 15, 20, 0), (1, 0, 10, 0)]);
    }

    #[test]
    fn search_maps_unicode_cjk_emoji_and_combining_columns() {
        let mut t = Terminal::new(40, 8, 100);
        t.feed("日本語ERROR\r\n".as_bytes(), 0.0);
        t.feed("🀄ok\r\n".as_bytes(), 0.1);
        t.feed("e\u{0301}ok\r\n".as_bytes(), 0.2);
        t.feed("ש\u{05B0}לום hit\r\n".as_bytes(), 0.3);

        // Verify vt100 cell positions match our expected display columns.
        assert_eq!(t.parser.screen().cell(0, 6).unwrap().contents(), "E");
        assert_eq!(t.parser.screen().cell(1, 2).unwrap().contents(), "o");
        assert_eq!(t.parser.screen().cell(2, 1).unwrap().contents(), "o");
        assert_eq!(t.parser.screen().cell(3, 5).unwrap().contents(), "h");

        t.open_search();
        t.search_query = "error".into();
        t.update_search();
        assert_eq!(t.search_matches, vec![(0, 6, 11)]);

        t.search_query = "本語".into();
        t.update_search();
        assert_eq!(t.search_matches, vec![(0, 2, 6)]);

        t.search_query = "ok".into();
        t.update_search();
        assert_eq!(t.search_matches, vec![(1, 2, 4), (2, 1, 3)]);

        t.search_query = "hit".into();
        t.update_search();
        assert_eq!(t.search_matches, vec![(3, 5, 8)]);
    }

    #[test]
    fn search_strips_hidden_shell_integration_markers() {
        // Narrow width so the marker wraps across rows too.
        let mut t = Terminal::new(30, 8, 100);
        t.feed(format!("ls -la{MARK_SH}\r\n").as_bytes(), 0.0);
        t.feed(format!("dir{MARK_PS}\r\n").as_bytes(), 0.1);
        t.feed(format!("pwd{MARK_STATUS}\r\n").as_bytes(), 0.2);

        t.open_search();
        for forbidden in ["7717", "printf", "$?", "Write-Host", "$status"] {
            t.search_query = forbidden.into();
            t.update_search();
            assert!(
                t.search_matches.is_empty(),
                "hidden marker text {forbidden:?} must not match: {:?}",
                t.search_matches
            );
        }
        // Visible commands before the markers still match at exact columns.
        t.search_query = "ls -la".into();
        t.update_search();
        assert_eq!(t.search_matches, vec![(0, 0, 6)]);
    }

    #[test]
    fn search_cap_keeps_newest_matches_and_preserves_current_across_eviction() {
        // 1. Cap keeps the NEWEST SEARCH_MAX_MATCHES matches, dropping oldest.
        let mut t = Terminal::new(60, 6, 2000);
        for i in 0..1050 {
            // 10 matches per row -> 10,500 total matches (> 10,000 cap).
            t.feed(format!("{i:04} hit hit hit hit hit hit hit hit hit hit\r\n").as_bytes(), 0.0);
        }
        t.open_search();
        t.search_query = "hit".into();
        t.update_search();
        assert_eq!(t.search_matches.len(), SEARCH_MAX_MATCHES);
        assert_eq!(t.search_matches.last().unwrap().0, 1049, "newest row must be kept");
        assert!(t.search_matches.first().unwrap().0 >= 50, "oldest rows dropped: {:?}", t.search_matches.first());

        // 2. Current match anchor (abs, col) survives eviction of older rows and newly appended matches.
        let mut t2 = Terminal::new(40, 5, 15);
        for i in 0..15 {
            t2.feed(format!("row {i} match\r\n").as_bytes(), i as f64 * 0.1);
        }
        t2.open_search();
        t2.search_query = "match".into();
        t2.update_search();
        // Pick the match on row 10 as current.
        let idx10 = t2.search_matches.iter().position(|m| m.0 == 10).expect("row 10 match");
        t2.search_current = idx10;
        let anchored = t2.search_matches[idx10];
        // Feed 10 more rows so rows 0..5 are evicted AND new matches arrive at the bottom.
        for i in 15..25 {
            t2.feed(format!("row {i} match\r\n").as_bytes(), i as f64 * 0.1);
        }
        assert!(t2.parser.callbacks().evicted > 0);
        t2.update_search();
        assert_eq!(t2.search_matches[t2.search_current], anchored, "current match must stay anchored on row 10");
        assert!(t2.search_matches.iter().all(|m| m.0 >= t2.parser.callbacks().evicted));

        // 3. If the anchored row itself gets evicted, search_current clamps cleanly without panicking.
        for i in 25..60 {
            t2.feed(format!("row {i} match\r\n").as_bytes(), i as f64 * 0.1);
        }
        t2.update_search();
        assert!(t2.search_current < t2.search_matches.len());
        assert_eq!(t2.search_current, 0, "evicted anchor falls forward to oldest surviving match");
    }

    #[test]
    fn search_throttles_streaming_rescans_and_scans_incrementally() {
        let ctx = egui::Context::default();
        let theme = theme_by_name(DEFAULT_THEME);
        let mut t = Terminal::new(60, 6, 200);
        for i in 0..20 {
            t.feed(format!("scroll {i} needle\r\n").as_bytes(), 0.0);
        }
        t.open_search();
        t.search_query = "needle".into();
        t.search_dirty = true;

        let draw = |t: &mut Terminal, now: f64| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(800.0, 200.0))),
                time: Some(now),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let o = ViewOpts {
                    theme: &theme,
                    font_size: 14.0,
                    line_height: 1.2,
                    blink: false,
                    now,
                    reserve_bottom: 0.0,
                    hide_live_prompt: false,
                    keys_to_editor: false,
                    error_hint: None,
                    force_hover: None,
                    active: true,
                    osc52_clipboard: false,
                    attention: None,
                    ai: false,
                    remote_block: None,
                };
                t.show(ui, egui::Id::unique("search_throttle"), ui.available_rect_before_wrap(), &o);
            });
            out.textures_delta.clear();
        };

        // Initial scan runs immediately.
        draw(&mut t, 1.0);
        assert!(!t.search_dirty);
        assert_eq!(t.search_matches.len(), 20);
        let scanned_before = t.search_scanned_until.expect("incremental boundary recorded");

        // Streaming output 50 ms later (< 150 ms) must be throttled, not rescanned immediately.
        t.feed(b"streamed needle\r\n", 1.05);
        assert!(t.search_dirty);
        draw(&mut t, 1.05);
        assert!(t.search_dirty, "rescan should be throttled within 150 ms");
        assert_eq!(t.search_matches.len(), 20);

        // Once >= 150 ms have elapsed, incremental rescan picks up the new match.
        draw(&mut t, 1.25);
        assert!(!t.search_dirty);
        assert_eq!(t.search_matches.len(), 21);
        assert!(t.search_scanned_until.unwrap() >= scanned_before);
    }

    #[test]
    fn search_scopes_to_alternate_screen_when_active() {
        let mut t = Terminal::new(60, 6, 100);
        t.feed(b"normal_only_text\r\n", 0.0);
        t.feed(b"\x1b[?1049h", 0.1);
        assert!(t.parser.screen().alternate_screen());
        t.feed(b"alt_only_text\r\n", 0.2);

        t.open_search();
        t.search_query = "normal_only".into();
        t.update_search();
        assert!(t.search_matches.is_empty(), "normal screen must not be searched on alt screen");

        t.search_query = "alt_only".into();
        t.update_search();
        assert_eq!(t.search_matches.len(), 1);
        assert_eq!(t.search_matches[0].1, 0);
        assert_eq!(t.search_matches[0].2, 8);

        // Returning to normal screen restores normal-screen search scope.
        t.feed(b"\x1b[?1049l", 0.3);
        assert!(!t.parser.screen().alternate_screen());
        t.search_query = "normal_only".into();
        t.update_search();
        assert_eq!(t.search_matches.len(), 1);
        assert_eq!(t.search_matches[0], (0, 0, 11));
    }

    #[test]
    fn osc52_clipboard_requires_setting_and_active_pane() {
        let ctx = egui::Context::default();
        let theme = theme_by_name(DEFAULT_THEME);
        let mut t = Terminal::new(80, 24, 100);
        let run = |t: &mut Terminal, osc52_clipboard: bool, active: bool, now: f64| -> TermOutput {
            let mut res = TermOutput::default();
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(800.0, 300.0))),
                time: Some(now),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                let o = ViewOpts {
                    theme: &theme,
                    font_size: 14.0,
                    line_height: 1.2,
                    blink: false,
                    now,
                    reserve_bottom: 0.0,
                    hide_live_prompt: false,
                    keys_to_editor: false,
                    error_hint: None,
                    force_hover: None,
                    active,
                    osc52_clipboard,
                    attention: None,
                    ai: false,
                    remote_block: None,
                };
                res = t.show(ui, egui::Id::unique("osc52_gate"), ui.available_rect_before_wrap(), &o);
            });
            out.textures_delta.clear();
            res
        };

        // 1. Disabled setting: pending write is discarded and osc52_copied stays false.
        t.feed(b"\x1b]52;c;aGVsbG8=\x07", 0.0);
        assert_eq!(t.pending_clipboard.as_deref(), Some("hello"));
        let o1 = run(&mut t, false, true, 1.0);
        assert!(!o1.osc52_copied);
        assert_eq!(t.pending_clipboard, None);

        // 2. Enabled setting, inactive pane: pending write is discarded and osc52_copied stays false.
        t.feed(b"\x1b]52;c;aGVsbG8=\x07", 2.0);
        let o2 = run(&mut t, true, false, 2.0);
        assert!(!o2.osc52_copied);
        assert_eq!(t.pending_clipboard, None);

        // 3. Enabled setting AND active pane: clipboard write proceeds and sets osc52_copied.
        t.feed(b"\x1b]52;c;aGVsbG8=\x07", 3.0);
        let o3 = run(&mut t, true, true, 3.0);
        assert!(o3.osc52_copied);
        assert_eq!(t.pending_clipboard, None);
    }

    #[test]
    fn key_bytes_supports_alt_backspace_and_xterm_modifiers() {
        use egui::{Key, Modifiers};
        assert_eq!(key_bytes(Key::Backspace, Modifiers::ALT, false).unwrap(), b"\x1b\x7f");
        assert_eq!(key_bytes(Key::Backspace, Modifiers::CTRL, false).unwrap(), vec![0x17]);
        assert_eq!(key_bytes(Key::Home, Modifiers::CTRL, false).unwrap(), b"\x1b[1;5H");
        assert_eq!(key_bytes(Key::End, Modifiers::SHIFT, false).unwrap(), b"\x1b[1;2F");
        assert_eq!(key_bytes(Key::Delete, Modifiers::ALT, false).unwrap(), b"\x1b[3;3~");
        assert_eq!(key_bytes(Key::PageUp, Modifiers::SHIFT, false).unwrap(), b"\x1b[5;2~");
        assert_eq!(key_bytes(Key::Insert, Modifiers::CTRL, false).unwrap(), b"\x1b[2;5~");
        assert_eq!(key_bytes(Key::F1, Modifiers::SHIFT, false).unwrap(), b"\x1b[1;2P");
        assert_eq!(key_bytes(Key::F5, Modifiers::CTRL, false).unwrap(), b"\x1b[15;5~");
        assert_eq!(key_bytes(Key::F12, Modifiers::ALT, false).unwrap(), b"\x1b[24;3~");
        assert_eq!(key_bytes(Key::ArrowUp, Modifiers::SHIFT, false).unwrap(), b"\x1b[1;2A");
        // App shortcut Ctrl+Shift+C still returns None.
        assert_eq!(key_bytes(Key::C, Modifiers::CTRL | Modifiers::SHIFT, false), None);
    }

    #[test]
    fn recent_text_backwards_scan_matches_lines() {
        let mut t = Terminal::new(80, 24, 100);
        assert_eq!(t.recent_text(5), "");
        t.transcript = "a\nb\nc\nd\n".into();
        assert_eq!(t.recent_text(0), "");
        assert_eq!(t.recent_text(2), "c\nd");
        assert_eq!(t.recent_text(10), "a\nb\nc\nd");
        t.transcript = "one\ntwo\n\n".into();
        assert_eq!(t.recent_text(2), "two\n");
    }

    #[test]
    fn themes_cache_returns_consistent_themes() {
        let a = themes_slice();
        let b = themes_slice();
        assert_eq!(a.as_ptr(), b.as_ptr());
        assert_eq!(theme_by_name(DEFAULT_THEME).name, DEFAULT_THEME);
        assert_eq!(theme_by_name("Dracula").name, "Dracula");
    }
}

/// How many bytes at the end form an unfinished escape sequence or UTF-8
/// character, to be completed by the next read.
fn incomplete_tail(data: &[u8]) -> usize {
    let n = data.len();
    // Unfinished escape sequence in the last 256 bytes?
    let window = n.saturating_sub(256);
    if let Some(p) = data[window..].iter().rposition(|&b| b == 0x1b).map(|p| p + window) {
        let seq = &data[p..];
        let complete = match seq.get(1) {
            None => false,
            Some(b'[') => seq[2..].iter().any(|b| (0x40..=0x7e).contains(b)),
            Some(b']') => seq.contains(&0x07) || seq.windows(2).any(|w| w == b"\x1b\\"),
            Some(b'(') | Some(b')') => seq.len() >= 3,
            Some(_) => true,
        };
        if !complete {
            return n - p;
        }
    }
    // Unfinished UTF-8 character?
    for back in 1..=3.min(n) {
        let b = data[n - back];
        if b & 0xC0 == 0x80 {
            continue;
        }
        let need = if b >= 0xF0 { 4 } else if b >= 0xE0 { 3 } else if b >= 0xC0 { 2 } else { 1 };
        return if need > back { back } else { 0 };
    }
    0
}
