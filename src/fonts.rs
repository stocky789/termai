//! System font discovery for Settings › Appearance (interface and terminal font).
//!
//! The installed font folders are scanned once, in the background, the first time
//! the list is asked for. Only each file's table directory and its `name`, `OS/2`
//! and `post` tables are read, so even large CJK collections cost a few kilobytes.
//! The chosen family is saved in the settings together with its face files, so
//! start-up never has to scan.

use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// One face (weight + italic) of a family, inside a font file.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Face {
    pub path: PathBuf,
    /// Face index inside a `.ttc` / `.otc` collection (0 otherwise).
    #[serde(default)]
    pub index: u32,
    /// OS/2 weight class (400 regular, 700 bold).
    pub weight: u16,
    #[serde(default)]
    pub italic: bool,
}

/// A chosen font family. An empty `family` means the bundled default
/// (Inter for the interface, JetBrains Mono for the terminal).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct FontChoice {
    pub family: String,
    pub faces: Vec<Face>,
}

impl FontChoice {
    pub fn is_default(&self) -> bool {
        self.family.is_empty() || self.faces.is_empty()
    }

    /// The face closest to `weight` with the wanted slant; falls back to upright,
    /// then to anything.
    pub fn pick(&self, weight: u16, italic: bool) -> Option<&Face> {
        let best = |it: bool| self.faces.iter().filter(|f| f.italic == it).min_by_key(|f| (f.weight as i32 - weight as i32).abs());
        best(italic).or_else(|| best(!italic))
    }
}

/// An installed font family.
#[derive(Clone, Debug)]
pub struct Family {
    pub name: String,
    pub mono: bool,
    pub faces: Vec<Face>,
}

impl Family {
    pub fn choice(&self) -> FontChoice {
        FontChoice { family: self.name.clone(), faces: self.faces.clone() }
    }
}

static SCAN: OnceLock<Mutex<Option<Arc<Vec<Family>>>>> = OnceLock::new();

/// The installed families, sorted by name. `None` while the first scan runs
/// (call again next frame; a repaint is requested when it finishes).
pub fn families(ctx: &eframe::egui::Context) -> Option<Arc<Vec<Family>>> {
    let mut started = false;
    let slot = SCAN.get_or_init(|| {
        started = true;
        Mutex::new(None)
    });
    if started {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let list = Arc::new(scan());
            if let Some(m) = SCAN.get() {
                *m.lock().unwrap_or_else(|e| e.into_inner()) = Some(list);
            }
            ctx.request_repaint();
        });
    }
    slot.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Folders that hold installed fonts on this platform.
fn font_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    if cfg!(windows) {
        let win = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
        v.push(win.join("Fonts"));
        if let Some(l) = std::env::var_os("LOCALAPPDATA") {
            v.push(PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts"));
        }
    } else if cfg!(target_os = "macos") {
        v.push("/System/Library/Fonts".into());
        v.push("/Library/Fonts".into());
        if let Some(h) = &home {
            v.push(h.join("Library/Fonts"));
        }
    } else {
        v.push("/usr/share/fonts".into());
        v.push("/usr/local/share/fonts".into());
        if let Some(h) = &home {
            v.push(h.join(".local/share/fonts"));
            v.push(h.join(".fonts"));
        }
        if let Some(d) = std::env::var_os("XDG_DATA_HOME") {
            v.push(PathBuf::from(d).join("fonts"));
        }
        // Fonts from Flatpak, Snap and Nix data folders; the default /usr/share is already listed.
        if let Some(dirs) = std::env::var_os("XDG_DATA_DIRS") {
            for d in std::env::split_paths(&dirs) {
                if d.as_os_str().is_empty() {
                    continue;
                }
                let p = d.join("fonts");
                if !v.contains(&p) {
                    v.push(p);
                }
            }
        }
    }
    v
}

fn scan() -> Vec<Family> {
    let mut files = Vec::new();
    for d in font_dirs() {
        walk(&d, 0, &mut files);
    }
    let mut map: std::collections::BTreeMap<String, Family> = Default::default();
    for path in files {
        for (name, face, mono) in read_file(&path) {
            let key = name.to_lowercase();
            let fam = map.entry(key).or_insert_with(|| Family { name: name.clone(), mono: false, faces: vec![] });
            if !face.italic && (fam.faces.iter().all(|f| f.italic) || face.weight == 400) {
                // The regular face decides whether the family is monospaced.
                fam.mono = mono;
            }
            if !fam.faces.iter().any(|f| f.weight == face.weight && f.italic == face.italic) {
                fam.faces.push(face);
            }
        }
    }
    let mut out: Vec<Family> = map.into_values().filter(|f| !f.faces.is_empty() && !f.name.starts_with('.')).collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        // A symlink is judged by what it points to; the depth bound stops link loops.
        let (is_dir, is_file) = if ft.is_symlink() { (p.is_dir(), p.is_file()) } else { (ft.is_dir(), !ft.is_dir()) };
        if is_dir {
            if depth < 6 {
                walk(&p, depth + 1, out);
            }
        } else if is_file {
            let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
            if matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
                out.push(p);
            }
        }
    }
}

/// Reads (family name, face, monospaced) for every face in a font file.
fn read_file(path: &Path) -> Vec<(String, Face, bool)> {
    let mut out = Vec::new();
    let Ok(mut f) = std::fs::File::open(path) else { return out };
    // The header and table directories sit at the start of the file (also in collections).
    let mut head = vec![0u8; 64 * 1024];
    let n = read_up_to(&mut f, &mut head);
    head.truncate(n);
    let count = ttf_parser::fonts_in_collection(&head).unwrap_or(1).min(64);
    for index in 0..count {
        let Ok(raw) = ttf_parser::RawFace::parse(&head, index) else { continue };
        let mut table = |tag: &[u8; 4]| -> Option<Vec<u8>> {
            let tag = ttf_parser::Tag::from_bytes(tag);
            let rec = raw.table_records.into_iter().find(|r| r.tag == tag)?;
            if rec.length > 4 * 1024 * 1024 {
                return None;
            }
            let mut buf = vec![0u8; rec.length as usize];
            f.seek(SeekFrom::Start(rec.offset as u64)).ok()?;
            f.read_exact(&mut buf).ok()?;
            Some(buf)
        };
        let Some(name_data) = table(b"name") else { continue };
        let os2_data = table(b"OS/2");
        let post_data = table(b"post");
        let Some(name) = family_name(&name_data) else { continue };
        let (weight, italic) = os2_data
            .as_deref()
            .and_then(ttf_parser::os2::Table::parse)
            .map(|t| (t.weight().to_number(), t.style() != ttf_parser::Style::Normal))
            .unwrap_or((400, false));
        let mono = post_data.as_deref().and_then(ttf_parser::post::Table::parse).map(|t| t.is_monospaced).unwrap_or(false);
        out.push((name, Face { path: path.to_path_buf(), index, weight: weight.clamp(1, 1000), italic }, mono));
    }
    out
}

fn read_up_to(f: &mut std::fs::File, buf: &mut [u8]) -> usize {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..]) {
            Ok(0) | Err(_) => break,
            Ok(k) => n += k,
        }
    }
    n
}

/// The family name: typographic family (16) before legacy family (1), English first.
fn family_name(data: &[u8]) -> Option<String> {
    let t = ttf_parser::name::Table::parse(data)?;
    let mut best: Option<(u8, String)> = None;
    for n in t.names {
        let id_rank = match n.name_id {
            16 => 0,
            1 => 2,
            _ => continue,
        };
        let english = n.language() == ttf_parser::Language::English_UnitedStates;
        let rank = id_rank + if english { 0 } else { 1 };
        let Some(s) = n.to_string() else { continue };
        let s = s.trim().to_string();
        if s.is_empty() {
            continue;
        }
        if best.as_ref().is_none_or(|(r, _)| rank < *r) {
            best = Some((rank, s));
        }
    }
    best.map(|(_, s)| s)
}

/// Reads the bytes of a face's file (shared between faces of one collection).
pub fn load(face: &Face, cache: &mut std::collections::HashMap<PathBuf, Arc<Vec<u8>>>) -> Option<Arc<Vec<u8>>> {
    if let Some(b) = cache.get(&face.path) {
        return Some(b.clone());
    }
    let b = Arc::new(std::fs::read(&face.path).ok()?);
    // A face that does not parse would make egui panic; check it first.
    ttf_parser::Face::parse(&b, face.index).ok()?;
    cache.insert(face.path.clone(), b.clone());
    Some(b)
}

// ---------------------------------------------------------------------
// System symbol fonts: the last fallbacks for glyphs no picked or bundled font has
// (✔ ✘ ★, braille spinners, dingbats) that CLI tools such as docker compose print.
// ---------------------------------------------------------------------

/// Symbol fonts that ship with the OS, most useful first.
fn symbol_candidates() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        let win = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
        let f = win.join("Fonts");
        v.push(f.join("seguisym.ttf"));
        v.push(f.join("seguiemj.ttf"));
    } else if cfg!(target_os = "macos") {
        v.push("/System/Library/Fonts/Apple Symbols.ttf".into());
        v.push("/System/Library/Fonts/Menlo.ttc".into());
    } else {
        for d in ["/usr/share/fonts", "/usr/local/share/fonts"] {
            for rel in [
                "truetype/dejavu/DejaVuSansMono.ttf",
                "dejavu/DejaVuSansMono.ttf",
                "TTF/DejaVuSansMono.ttf",
                "truetype/dejavu/DejaVuSans.ttf",
                "dejavu/DejaVuSans.ttf",
                "TTF/DejaVuSans.ttf",
                "truetype/noto/NotoSansSymbols2-Regular.ttf",
                "noto/NotoSansSymbols2-Regular.ttf",
                "google-noto/NotoSansSymbols2-Regular.ttf",
                "truetype/ancient-scripts/Symbola_hint.ttf",
            ] {
                v.push(PathBuf::from(d).join(rel));
            }
        }
    }
    v
}

/// The installed symbol fonts as (font_data key, bytes), read once. Fonts over 16 MB
/// or that don't parse are skipped.
pub fn symbol_fallbacks() -> &'static [(String, Arc<Vec<u8>>)] {
    static LIST: OnceLock<Vec<(String, Arc<Vec<u8>>)>> = OnceLock::new();
    LIST.get_or_init(|| {
        let mut out = Vec::new();
        for p in symbol_candidates() {
            let small = std::fs::metadata(&p).map(|m| m.len() <= 16 * 1024 * 1024).unwrap_or(false);
            if !small {
                continue;
            }
            let face = Face { path: p.clone(), index: 0, weight: 400, italic: false };
            if let Some(b) = load(&face, &mut Default::default()) {
                let name = format!("sys-symbols-{}", p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
                if !out.iter().any(|(n, _)| *n == name) {
                    out.push((name, b));
                }
            }
        }
        out
    })
}

// ---------------------------------------------------------------------
// Previews: each family in the picker is drawn in its own regular face.
// ---------------------------------------------------------------------

enum Preview {
    Loading,
    Ready(Arc<Vec<u8>>, u32),
    Failed,
}

/// Font files bigger than this are not loaded just for a preview row.
const PREVIEW_MAX_BYTES: u64 = 40 * 1024 * 1024;

static PREVIEWS: OnceLock<Mutex<std::collections::HashMap<String, Preview>>> = OnceLock::new();
static WORKER: OnceLock<Mutex<std::sync::mpsc::Sender<(String, Face, eframe::egui::Context)>>> = OnceLock::new();

fn previews() -> std::sync::MutexGuard<'static, std::collections::HashMap<String, Preview>> {
    PREVIEWS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

fn queue_preview(name: String, face: Face, ctx: eframe::egui::Context) {
    let tx = WORKER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<(String, Face, eframe::egui::Context)>();
        std::thread::spawn(move || {
            while let Ok((name, face, ctx)) = rx.recv() {
                let small = std::fs::metadata(&face.path).map(|m| m.len() <= PREVIEW_MAX_BYTES).unwrap_or(false);
                let got = if small { load(&face, &mut Default::default()) } else { None };
                previews().insert(name, got.map(|b| Preview::Ready(b, face.index)).unwrap_or(Preview::Failed));
                ctx.request_repaint();
            }
        });
        Mutex::new(tx)
    });
    let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send((name, face, ctx));
}

/// The egui family that draws `fam` in its own regular face, once it is loaded.
/// `None` while it loads (a repaint follows) or when it cannot be previewed.
pub fn preview_family(ctx: &eframe::egui::Context, fam: &Family) -> Option<eframe::egui::FontFamily> {
    use eframe::egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
    let key_name = format!("preview:{}", fam.name);
    let key = eframe::egui::FontFamily::Name(key_name.clone().into());
    if ctx.fonts(|f| f.definitions().families.contains_key(&key)) {
        return Some(key);
    }
    let mut map = previews();
    match map.get(&fam.name) {
        None => {
            let face = FontChoice { family: fam.name.clone(), faces: fam.faces.clone() }.pick(400, false).cloned()?;
            map.insert(fam.name.clone(), Preview::Loading);
            drop(map);
            queue_preview(fam.name.clone(), face, ctx.clone());
        }
        Some(Preview::Ready(bytes, index)) => {
            // (Re-)registered after a font change wiped it; usable from the next frame.
            let data = eframe::egui::FontData::from_blob(bytes.clone(), *index);
            drop(map);
            ctx.add_font(FontInsert { name: key_name, data, families: vec![InsertFontFamily { family: key, priority: FontPriority::Highest }] });
            ctx.request_repaint();
        }
        Some(Preview::Loading | Preview::Failed) => {}
    }
    None
}

/// "1 style" / "4 styles".
pub fn styles_label(fam: &Family) -> String {
    match fam.faces.len() {
        1 => "1 style".into(),
        n => format!("{n} styles"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_finds_families_without_panicking() {
        let t = std::time::Instant::now();
        let list = scan();
        eprintln!("{} families ({} mono) in {:?}", list.len(), list.iter().filter(|f| f.mono).count(), t.elapsed());
        for f in list.iter().filter(|f| f.mono).take(12) {
            eprintln!("  mono: {} ({} faces)", f.name, f.faces.len());
        }
        // Every face that was listed should load and parse.
        if let Some(f) = list.iter().find(|f| f.name == "Consolas" || f.name == "Segoe UI") {
            let c = f.choice();
            assert!(load(c.pick(400, false).unwrap(), &mut Default::default()).is_some());
        }
    }

    #[test]
    fn pick_prefers_nearest_weight_and_slant() {
        let face = |w, i| Face { path: "x".into(), index: 0, weight: w, italic: i };
        let c = FontChoice { family: "X".into(), faces: vec![face(400, false), face(700, false), face(400, true)] };
        assert_eq!(c.pick(600, false).unwrap().weight, 700);
        assert!(c.pick(700, true).unwrap().italic);
        let up = FontChoice { family: "X".into(), faces: vec![face(400, false)] };
        assert!(!up.pick(400, true).unwrap().italic);
    }
}
