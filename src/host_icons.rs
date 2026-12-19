//! Custom host icons: imported from a file, a URL or a dropped file, normalised to a
//! 128 px PNG in the `icons` folder next to the vault (`<host-id>-<hash>.png`), and
//! drawn from a small texture cache wherever a host's letter avatar appears.
//!
//! The vault only keeps the file name (`Host::icon`); a name whose file is missing
//! falls back to the letter avatar. Remote images are fetched once, on import, never
//! at render time.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use eframe::egui::{self, Color32, CornerRadius, Rect};
use image::RgbaImage;

/// Stored icons are this many pixels square.
pub const SIZE: u32 = 128;
/// Largest file or download accepted.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;
/// Largest decoded width or height accepted.
pub const MAX_DIM: u32 = 8192;
/// File types offered by the file dialog (content is sniffed, not trusted by name).
pub const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "svg"];

// ---------- where icons live ----------

static DIR_OVERRIDE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Points icons at another folder (demos and screenshots, so they never touch the real one).
pub fn set_dir(dir: PathBuf) {
    *DIR_OVERRIDE.lock().unwrap() = Some(dir);
}

/// The `icons` folder next to the vault file.
pub fn dir() -> PathBuf {
    if let Some(d) = DIR_OVERRIDE.lock().unwrap().clone() {
        return d;
    }
    crate::vault::Vault::path().parent().map(|p| p.join("icons")).unwrap_or_else(|| PathBuf::from("icons"))
}

/// A name we wrote ourselves: `[A-Za-z0-9_-]+.png`. Anything else (a path, `..`) is
/// ignored, so a hand-edited or imported vault can't point reads or deletes elsewhere.
pub fn is_safe_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".png") else { return false };
    !stem.is_empty() && stem.len() <= 96 && stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn path_in(dir: &Path, name: &str) -> Option<PathBuf> {
    is_safe_name(name).then(|| dir.join(name))
}

// ---------- decoding and normalising ----------

/// Decodes an image from its bytes (format sniffed from the content: PNG, JPEG, GIF's
/// first frame, WebP, BMP, ICO or SVG) and fits it on a transparent 128 px square.
pub fn prepare(bytes: &[u8]) -> Result<RgbaImage, String> {
    if bytes.len() > MAX_BYTES {
        return Err(too_big_bytes());
    }
    if bytes.is_empty() {
        return Err("The file is empty.".into());
    }
    let img = if looks_like_svg(bytes) { decode_svg(bytes)? } else { decode_raster(bytes)? };
    Ok(normalise(&img))
}

fn too_big_bytes() -> String {
    format!("The image is larger than {} MB.", MAX_BYTES / (1024 * 1024))
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(4096)];
    let text = String::from_utf8_lossy(head);
    let t = text.trim_start_matches('\u{feff}').trim_start();
    (t.starts_with('<')) && text.to_ascii_lowercase().contains("<svg")
}

fn decode_raster(bytes: &[u8]) -> Result<RgbaImage, String> {
    let reader = || image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string());
    let r = reader()?;
    if r.format().is_none() {
        return Err("That isn't a supported image (PNG, JPEG, GIF, WebP, BMP, ICO or SVG).".into());
    }
    let (w, h) = r.into_dimensions().map_err(|e| format!("Could not read the image: {e}"))?;
    if w > MAX_DIM || h > MAX_DIM {
        return Err(format!("The image is too large ({w}×{h}); the limit is {MAX_DIM} px a side."));
    }
    if w == 0 || h == 0 {
        return Err("The image has no pixels.".into());
    }
    let mut r = reader()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DIM);
    limits.max_image_height = Some(MAX_DIM);
    r.limits(limits);
    let img = r.decode().map_err(|e| format!("Could not read the image: {e}"))?;
    Ok(img.to_rgba8())
}

/// Fonts for SVG text, loaded from the system only if an SVG has text.
static SVG_FONTS: LazyLock<resvg::usvg::FontdbResolver> = LazyLock::new(resvg::usvg::FontdbResolver::system);

/// The resolvers SVGs are parsed with: embedded `data:` images work; files and URLs
/// referenced by the SVG are never loaded.
fn svg_resolvers() -> resvg::usvg::Resolvers<'static> {
    resvg::usvg::Resolvers {
        image_href: resvg::usvg::ImageHrefResolver {
            resolve_data: resvg::usvg::ImageHrefResolver::default_data_resolver(),
            resolve_string: Box::new(|_, _, _| None),
        },
        font: &*SVG_FONTS,
    }
}

/// Renders an SVG so its longer side is 128 px.
fn decode_svg(bytes: &[u8]) -> Result<RgbaImage, String> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(bytes, &opt, &svg_resolvers()).map_err(|e| format!("Could not read the SVG: {e}"))?;
    let size = tree.size();
    let (sw, sh) = (size.width(), size.height());
    if !(sw.is_finite() && sh.is_finite()) || sw <= 0.0 || sh <= 0.0 {
        return Err("The SVG has no size.".into());
    }
    let scale = SIZE as f32 / sw.max(sh);
    let w = ((sw * scale).round() as u32).clamp(1, SIZE);
    let h = ((sh * scale).round() as u32).clamp(1, SIZE);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h).ok_or("Could not render the SVG.")?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let mut out = RgbaImage::new(w, h);
    for (px, dst) in pixmap.pixels().iter().zip(out.pixels_mut()) {
        let c = px.demultiply();
        *dst = image::Rgba([c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Ok(out)
}

/// Fits an image inside 128×128 (keeping its aspect ratio), centred on a transparent square.
pub fn normalise(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(SIZE, SIZE);
    if w == 0 || h == 0 {
        return out;
    }
    let scale = SIZE as f32 / w.max(h) as f32;
    let nw = ((w as f32 * scale).round() as u32).clamp(1, SIZE);
    let nh = ((h as f32 * scale).round() as u32).clamp(1, SIZE);
    let fitted = if (nw, nh) == (w, h) { img.clone() } else { image::imageops::resize(img, nw, nh, image::imageops::FilterType::Lanczos3) };
    image::imageops::overlay(&mut out, &fitted, ((SIZE - nw) / 2) as i64, ((SIZE - nh) / 2) as i64);
    out
}

// ---------- files ----------

/// A short, stable hash of the icon's pixels (FNV-1a), for its file name.
fn short_hash(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{:08x}", (h >> 32) as u32 ^ h as u32)
}

fn id_part(host_id: &str) -> String {
    let s: String = host_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect();
    if s.is_empty() {
        "host".into()
    } else {
        s
    }
}

/// Writes a normalised icon as `<host-id>-<hash>.png` in `dir` and returns its file name.
pub fn save(dir: &Path, host_id: &str, img: &RgbaImage) -> Result<String, String> {
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| format!("Could not encode the icon: {e}"))?;
    let name = format!("{}-{}.png", id_part(host_id), short_hash(img.as_raw()));
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create the icons folder: {e}"))?;
    let path = dir.join(&name);
    let tmp = dir.join(format!("{name}.tmp"));
    std::fs::write(&tmp, &png).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Could not save the icon: {e}")
    })?;
    Ok(name)
}

/// Deletes an icon file (quietly: a missing one is fine).
pub fn remove(dir: &Path, name: &str) {
    if let Some(p) = path_in(dir, name) {
        let _ = std::fs::remove_file(p);
    }
}

/// Copies a host's icon for another host (Duplicate); None when there's nothing to copy.
pub fn duplicate(dir: &Path, name: &str, new_host_id: &str) -> Option<String> {
    let src = path_in(dir, name)?;
    let bytes = std::fs::read(src).ok()?;
    let new = format!("{}-{}.png", id_part(new_host_id), short_hash(&bytes));
    if new != name {
        std::fs::write(dir.join(&new), bytes).ok()?;
    }
    Some(new)
}

/// After an edit is saved: the old icon goes if it was replaced or removed, and so do
/// files imported during the edit that weren't kept. `in_use` says whether a vault host
/// still points at a name (never delete those).
pub fn finish_edit(dir: &Path, staged: &mut Vec<String>, old: Option<&str>, new: Option<&str>, in_use: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut gone = vec![];
    if let Some(o) = old {
        if Some(o) != new && !in_use(o) {
            gone.push(o.to_string());
        }
    }
    for s in staged.drain(..) {
        if Some(s.as_str()) != new && !in_use(&s) && !gone.contains(&s) {
            gone.push(s);
        }
    }
    for g in &gone {
        remove(dir, g);
    }
    gone
}

/// After an edit is cancelled: files imported during it go (unless a host uses them).
pub fn cancel_edit(dir: &Path, staged: &mut Vec<String>, in_use: &dyn Fn(&str) -> bool) -> Vec<String> {
    finish_edit(dir, staged, None, None, in_use)
}

// ---------- sources ----------

/// Reads a local image, refusing anything over the size cap before reading it.
pub fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Could not open the file: {e}"))?;
    if meta.len() > MAX_BYTES as u64 {
        return Err(too_big_bytes());
    }
    let f = std::fs::File::open(path).map_err(|e| format!("Could not open the file: {e}"))?;
    read_capped(f)
}

fn read_capped(r: impl Read) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    r.take(MAX_BYTES as u64 + 1).read_to_end(&mut buf).map_err(|e| format!("Could not read the image: {e}"))?;
    if buf.len() > MAX_BYTES {
        return Err(too_big_bytes());
    }
    Ok(buf)
}

/// Only http and https addresses are fetched.
pub fn check_url(url: &str) -> Result<(), String> {
    let u = url.trim();
    if u.is_empty() {
        return Err("Enter the image's address.".into());
    }
    let lower = u.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"));
    match rest {
        Some(r) if !r.is_empty() && !r.starts_with('/') => Ok(()),
        Some(_) => Err("That address has no host name.".into()),
        None => Err("Only http:// and https:// addresses can be fetched.".into()),
    }
}

/// Downloads an image: http(s) only, 10 s overall, at most 10 MB, User-Agent "TermAI".
/// The type is sniffed from the bytes afterwards, not taken from Content-Type.
pub fn fetch(url: &str) -> Result<Vec<u8>, String> {
    check_url(url)?;
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).user_agent("TermAI").http_status_as_error(false).max_redirects(5).build().into();
    let resp = agent.get(url.trim()).call().map_err(|e| match e {
        ureq::Error::Timeout(_) => "The server took too long to answer (10 s).".to_string(),
        ureq::Error::HostNotFound => "Couldn't find that server. Check the address.".to_string(),
        ureq::Error::Io(e) => format!("Couldn't reach the server: {e}"),
        e => format!("Couldn't download the image: {e}"),
    })?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("The server answered {status}."));
    }
    read_capped(resp.into_body().into_reader())
}

/// Where an import comes from.
pub enum Source {
    File(PathBuf),
    Url(String),
}

/// An import running off the UI thread: read / download, decode and normalise.
pub struct Job {
    rx: Receiver<Result<RgbaImage, String>>,
    /// The host it's for (a result for another host is dropped).
    pub host_id: String,
    /// "Downloading…", "Reading…": shown next to the spinner.
    pub label: &'static str,
}

impl Job {
    pub fn start(ctx: &egui::Context, host_id: &str, src: Source) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        let label = if matches!(src, Source::Url(_)) { "Downloading…" } else { "Reading…" };
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let bytes = match src {
                Source::File(p) => read_file(&p),
                Source::Url(u) => fetch(&u),
            };
            let _ = tx.send(bytes.and_then(|b| prepare(&b)));
            ctx.request_repaint();
        });
        Self { rx, host_id: host_id.to_string(), label }
    }

    /// The result once it's ready.
    pub fn poll(&self) -> Option<Result<RgbaImage, String>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("The import stopped unexpectedly.".into())),
        }
    }
}

/// The host editor's icon state (kept in App while an editor is open).
#[derive(Default)]
pub struct EditorState {
    /// The host this state belongs to (reset when the editor switches hosts).
    pub for_host: Option<String>,
    /// Files written during this edit; whichever isn't kept is deleted on Save / Cancel.
    pub staged: Vec<String>,
    pub url_open: bool,
    pub url: String,
    pub job: Option<Job>,
    pub error: Option<String>,
}

// ---------- textures ----------

type Cache = Arc<Mutex<HashMap<String, Option<egui::TextureHandle>>>>;

fn cache(ctx: &egui::Context) -> Cache {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(egui::Id::unique("termai_host_icon_cache")).clone())
}

const TEX_OPTIONS: egui::TextureOptions = egui::TextureOptions {
    magnification: egui::TextureFilter::Linear,
    minification: egui::TextureFilter::Linear,
    wrap_mode: egui::TextureWrapMode::ClampToEdge,
    mipmap_mode: Some(egui::TextureFilter::Linear),
};

fn to_color_image(img: &RgbaImage) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

/// The texture for an icon file name, loaded from disk the first time it's asked for.
/// None (draw the letter avatar) when there's no icon or its file is missing or bad.
pub fn texture(ctx: &egui::Context, name: Option<&str>) -> Option<egui::TextureId> {
    let name = name?;
    let c = cache(ctx);
    let mut map = c.lock().unwrap();
    if let Some(t) = map.get(name) {
        return t.as_ref().map(|t| t.id());
    }
    let loaded = path_in(&dir(), name).and_then(|p| std::fs::read(p).ok()).and_then(|b| image::load_from_memory_with_format(&b, image::ImageFormat::Png).ok()).map(|img| ctx.load_texture(format!("host-icon-{name}"), to_color_image(&img.to_rgba8()), TEX_OPTIONS));
    let id = loaded.as_ref().map(|t| t.id());
    map.insert(name.to_string(), loaded);
    id
}

/// Puts a just-saved icon in the cache (no reload from disk).
pub fn remember(ctx: &egui::Context, name: &str, img: &RgbaImage) {
    let t = ctx.load_texture(format!("host-icon-{name}"), to_color_image(img), TEX_OPTIONS);
    cache(ctx).lock().unwrap().insert(name.to_string(), Some(t));
}

/// Drops an icon from the cache (its file was deleted).
pub fn forget(ctx: &egui::Context, name: &str) {
    cache(ctx).lock().unwrap().remove(name);
}

/// Draws an icon on an avatar tile: the tile's background, then the image inset a
/// little (so transparent logos sit on it) with matching rounded corners.
pub fn paint_tile(p: &egui::Painter, tile: Rect, tex: egui::TextureId, radius: u8, bg: Color32) {
    p.rect_filled(tile, CornerRadius::same(radius), bg);
    let inset = (tile.width() * 0.09).clamp(1.5, 5.0).round();
    let r = tile.shrink(inset);
    let cr = CornerRadius::same(radius.saturating_sub(inset as u8).max(2));
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    p.add(egui::epaint::RectShape::filled(r, cr, Color32::WHITE).with_texture(tex, uv));
}

/// The letter for a host's avatar (first letter or digit of its name).
pub fn letter(title: &str) -> String {
    title.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into())
}

// ---------- demo ----------

/// Sample icons for `--demo hosts-icons` / `host-editor-icon`: simple shapes drawn here
/// (SVG and PNG, through the normal import path), no third-party logos.
pub fn demo_icons(host_ids: &[String]) -> Vec<Option<String>> {
    let d = dir();
    let svgs = [
        // A green hexagon with a white "cube" mark.
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><polygon points="32,3 58,18 58,46 32,61 6,46 6,18" fill="#2f9e6e"/><path d="M32 17 46 25 46 40 32 48 18 40 18 25Z" fill="none" stroke="#fff" stroke-width="3.5" stroke-linejoin="round"/><path d="M18 25 32 33 46 25M32 33V48" fill="none" stroke="#fff" stroke-width="3.5" stroke-linejoin="round"/></svg>"##,
        // A database cylinder on transparent (a logo without a background).
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><ellipse cx="32" cy="14" rx="22" ry="8" fill="#5aa9ff"/><path d="M10 14v36c0 4.4 9.8 8 22 8s22-3.6 22-8V14c0 4.4-9.8 8-22 8s-22-3.6-22-8z" fill="#3b82f6"/><path d="M10 26c0 4.4 9.8 8 22 8s22-3.6 22-8M10 38c0 4.4 9.8 8 22 8s22-3.6 22-8" fill="none" stroke="#bfdbfe" stroke-width="2.5"/></svg>"##,
        // A wide orange badge (tests the aspect fit).
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 48"><rect x="2" y="2" width="92" height="44" rx="10" fill="#f97316"/><path d="M20 34 34 14 48 34M44 34 58 20 76 34" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
        // A raspberry-ish berry.
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><path d="M22 10c4 2 7 6 10 9 3-3 6-7 10-9" fill="none" stroke="#4ade80" stroke-width="4" stroke-linecap="round"/><g fill="#e11d48"><circle cx="24" cy="28" r="8"/><circle cx="40" cy="28" r="8"/><circle cx="32" cy="38" r="8"/><circle cx="20" cy="42" r="7"/><circle cx="44" cy="42" r="7"/><circle cx="32" cy="52" r="7"/></g></svg>"##,
    ];
    let mut out = vec![];
    for (i, id) in host_ids.iter().enumerate() {
        let img = match i {
            0..=3 => prepare(svgs[i].as_bytes()).ok(),
            4 => {
                // A PNG made in memory: a purple square with a lighter disc.
                let mut im = RgbaImage::from_pixel(48, 48, image::Rgba([124, 58, 237, 255]));
                for (x, y, px) in im.enumerate_pixels_mut() {
                    let (dx, dy) = (x as f32 - 23.5, y as f32 - 23.5);
                    if dx * dx + dy * dy < 14.0 * 14.0 {
                        *px = image::Rgba([196, 181, 253, 255]);
                    }
                }
                let mut png = Vec::new();
                let _ = im.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png);
                prepare(&png).ok()
            }
            _ => None,
        };
        out.push(img.and_then(|im| save(&d, id, &im).ok()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageFormat, Rgba};

    fn tmp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("termai-icons-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn sample(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_pixel(w, h, Rgba([200, 30, 40, 255]))
    }

    fn encode(img: &RgbaImage, fmt: ImageFormat) -> Vec<u8> {
        let mut out = Vec::new();
        let dynimg = if fmt == ImageFormat::Jpeg { DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(img.clone()).to_rgb8()) } else { DynamicImage::ImageRgba8(img.clone()) };
        dynimg.write_to(&mut std::io::Cursor::new(&mut out), fmt).unwrap();
        out
    }

    #[test]
    fn normalise_fits_keeping_the_aspect_ratio_on_a_transparent_square() {
        // Wide: 256×64 → 128×32, centred vertically.
        let n = normalise(&sample(256, 64));
        assert_eq!(n.dimensions(), (SIZE, SIZE));
        assert_eq!(n.get_pixel(64, 64)[3], 255);
        assert_eq!(n.get_pixel(64, 40)[3], 0, "above the band is transparent");
        assert_eq!(n.get_pixel(64, 47)[3], 0);
        assert_eq!(n.get_pixel(64, 49)[3], 255);
        assert_eq!(n.get_pixel(64, 95)[3], 0);
        // Tall and small: 10×20 → 64×128, centred horizontally.
        let n = normalise(&sample(10, 20));
        assert_eq!(n.dimensions(), (SIZE, SIZE));
        assert_eq!(n.get_pixel(20, 64)[3], 0);
        assert_eq!(n.get_pixel(64, 64)[3], 255);
        assert_eq!(n.get_pixel(100, 64)[3], 0);
        // Square stays square and fills it.
        let n = normalise(&sample(300, 300));
        assert_eq!(n.get_pixel(0, 0)[3], 255);
        assert_eq!(n.get_pixel(127, 127)[3], 255);
    }

    #[test]
    fn every_supported_format_decodes() {
        let img = sample(20, 10);
        for fmt in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::Gif, ImageFormat::WebP, ImageFormat::Bmp, ImageFormat::Ico] {
            let bytes = encode(&img, fmt);
            let out = prepare(&bytes).unwrap_or_else(|e| panic!("{fmt:?}: {e}"));
            assert_eq!(out.dimensions(), (SIZE, SIZE), "{fmt:?}");
            let px = out.get_pixel(64, 64);
            assert!(px[3] == 255 && px[0] > 150 && px[1] < 90, "{fmt:?} centre was {px:?}");
            assert_eq!(out.get_pixel(64, 4)[3], 0, "{fmt:?} letterboxed");
        }
        // SVG: a wide red rectangle.
        let svg = br##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#c81e28"/></svg>"##;
        let out = prepare(svg).unwrap();
        assert_eq!(out.dimensions(), (SIZE, SIZE));
        assert_eq!(*out.get_pixel(64, 64), Rgba([200, 30, 40, 255]));
        assert_eq!(out.get_pixel(64, 10)[3], 0);
    }

    #[test]
    fn an_animated_gif_gives_its_first_frame() {
        use image::codecs::gif::GifEncoder;
        use image::{Delay, Frame};
        let mut bytes = Vec::new();
        {
            let mut enc = GifEncoder::new(&mut bytes);
            let red = Frame::from_parts(RgbaImage::from_pixel(8, 8, Rgba([255, 0, 0, 255])), 0, 0, Delay::from_numer_denom_ms(100, 1));
            let blue = Frame::from_parts(RgbaImage::from_pixel(8, 8, Rgba([0, 0, 255, 255])), 0, 0, Delay::from_numer_denom_ms(100, 1));
            enc.encode_frames([red, blue]).unwrap();
        }
        let out = prepare(&bytes).unwrap();
        let px = out.get_pixel(64, 64);
        assert!(px[0] > 200 && px[2] < 50, "first frame (red), got {px:?}");
    }

    #[test]
    fn svg_files_and_urls_it_refers_to_are_not_loaded() {
        let d = tmp_dir("svgref");
        let red = d.join("red.png");
        std::fs::write(&red, encode(&sample(4, 4), ImageFormat::Png)).unwrap();
        let href = red.to_string_lossy().replace('\\', "/");
        // (Sanity check: usvg's default resolver would draw that file.)
        let probe = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="{href}" width="10" height="10"/></svg>"##);
        let tree = resvg::usvg::Tree::from_data(probe.as_bytes(), &Default::default(), &Default::default()).unwrap();
        let mut pm = resvg::tiny_skia::Pixmap::new(10, 10).unwrap();
        resvg::render(&tree, Default::default(), &mut pm.as_mut());
        assert!(pm.pixel(5, 5).unwrap().red() > 150, "default resolver should load the file");
        for target in [href.as_str(), "http://127.0.0.1:9/x.png", "file:///etc/passwd"] {
            let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10"><rect width="10" height="10" fill="#0000ff" fill-opacity="0.01"/><image href="{target}" xlink:href="{target}" width="10" height="10"/></svg>"##);
            let out = prepare(svg.as_bytes()).unwrap();
            assert!(out.pixels().all(|p| p[0] == 0), "{target}: the referenced image must not be drawn");
        }
        // An embedded (data:) image is part of the file and does draw.
        let b64 = base64_encode(&encode(&sample(4, 4), ImageFormat::Png));
        let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="data:image/png;base64,{b64}" width="10" height="10"/></svg>"##);
        let out = prepare(svg.as_bytes()).unwrap();
        assert!(out.get_pixel(64, 64)[0] > 150);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn base64_encode(b: &[u8]) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in b.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                s.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
            }
        }
        s
    }

    #[test]
    fn oversized_input_is_refused_with_a_clear_message() {
        let big = vec![0u8; MAX_BYTES + 1];
        assert!(prepare(&big).unwrap_err().contains("10 MB"));
        let d = tmp_dir("cap");
        let f = d.join("big.png");
        std::fs::write(&f, &big).unwrap();
        assert!(read_file(&f).unwrap_err().contains("10 MB"));
        assert!(read_capped(std::io::Cursor::new(big)).unwrap_err().contains("10 MB"));
        // Small file, huge dimensions.
        let wide = encode(&RgbaImage::new(MAX_DIM + 1, 1), ImageFormat::Png);
        assert!(wide.len() < MAX_BYTES);
        let e = prepare(&wide).unwrap_err();
        assert!(e.contains("too large") && e.contains("8192"), "{e}");
        assert!(prepare(b"not an image").is_err());
        assert!(prepare(b"").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_http_and_https_addresses_are_fetched() {
        assert!(check_url("https://example.org/logo.png").is_ok());
        assert!(check_url("  HTTP://example.org/a.svg ").is_ok());
        for bad in ["file:///C:/Windows/win.ini", "ftp://example.org/a.png", "data:image/png;base64,AAAA", "javascript:alert(1)", "example.org/a.png", "", "https://", "http:///etc/passwd", "gopher://x"] {
            assert!(check_url(bad).is_err(), "{bad} should be refused");
            assert!(fetch(bad).is_err(), "{bad} should not be fetched");
        }
    }

    /// A one-request HTTP server on localhost answering with `status`, a misleading
    /// Content-Type and `body`; returns its URL and the request it received.
    fn serve_once(status: &str, body: Vec<u8>) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{BufRead, BufReader, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/logo", l.local_addr().unwrap());
        let status = status.to_string();
        let t = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut req = String::new();
            let mut r = BufReader::new(c.try_clone().unwrap());
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                req.push_str(&line);
            }
            let _ = write!(c, "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = c.write_all(&body);
            req
        });
        (url, t)
    }

    #[test]
    fn fetch_downloads_sniffs_the_content_and_caps_the_size() {
        // A PNG served as text/html: the bytes decide, and the User-Agent is just "TermAI".
        let png = encode(&sample(8, 8), ImageFormat::Png);
        let (url, t) = serve_once("200 OK", png.clone());
        let got = fetch(&url).unwrap();
        assert_eq!(got, png);
        assert!(prepare(&got).is_ok());
        let req = t.join().unwrap().to_ascii_lowercase();
        assert!(req.contains("\r\nuser-agent: termai\r\n"), "{req}");
        // An error status is reported, not decoded.
        let (url, t) = serve_once("404 Not Found", b"nope".to_vec());
        let e = fetch(&url).unwrap_err();
        assert!(e.contains("404"), "{e}");
        t.join().unwrap();
        // More than 10 MB is cut off and refused.
        let (url, t) = serve_once("200 OK", vec![0u8; MAX_BYTES + 100]);
        assert!(fetch(&url).unwrap_err().contains("10 MB"));
        let _ = t.join();
    }

    #[test]
    fn names_from_the_vault_cannot_escape_the_icons_folder() {
        assert!(is_safe_name("0f3c-12ab34cd.png"));
        for bad in ["../vault.json", "..\\x.png", "a/b.png", "C:\\x.png", ".png", "x.svg", "x.png.exe", "a b.png"] {
            assert!(!is_safe_name(bad), "{bad}");
        }
        let d = tmp_dir("names");
        let outside = d.parent().unwrap().join(format!("termai-icons-keep-{}.png", std::process::id()));
        std::fs::write(&outside, b"x").unwrap();
        remove(&d, &format!("../{}", outside.file_name().unwrap().to_string_lossy()));
        assert!(outside.exists());
        let _ = std::fs::remove_file(outside);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn save_names_files_by_host_and_content_and_duplicate_copies() {
        let d = tmp_dir("save");
        let img = normalise(&sample(30, 30));
        let a = save(&d, "host-1", &img).unwrap();
        assert!(a.starts_with("host-1-") && a.ends_with(".png") && is_safe_name(&a), "{a}");
        assert_eq!(save(&d, "host-1", &img).unwrap(), a, "same pixels, same name");
        let other = save(&d, "host-1", &normalise(&sample(30, 10))).unwrap();
        assert_ne!(other, a);
        assert!(save(&d, "../evil/..", &img).unwrap().starts_with("evil-"));
        let copy = duplicate(&d, &a, "host-2").unwrap();
        assert!(copy.starts_with("host-2-"));
        assert_eq!(std::fs::read(d.join(&copy)).unwrap(), std::fs::read(d.join(&a)).unwrap());
        assert!(duplicate(&d, "missing-0.png", "host-3").is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn edits_clean_up_replaced_removed_and_cancelled_icons() {
        let d = tmp_dir("cleanup");
        let mk = |id: &str, w: u32| save(&d, id, &normalise(&sample(w, 16))).unwrap();
        let exists = |n: &str| d.join(n).exists();
        let none = |_: &str| false;

        // Replace: the old icon and an unused staged import go, the new one stays.
        let old = mk("h", 16);
        let tried = mk("h", 20);
        let kept = mk("h", 24);
        let mut staged = vec![tried.clone(), kept.clone()];
        finish_edit(&d, &mut staged, Some(&old), Some(&kept), &none);
        assert!(!exists(&old) && !exists(&tried) && exists(&kept));
        assert!(staged.is_empty());

        // Remove: the icon goes.
        let mut staged = vec![];
        finish_edit(&d, &mut staged, Some(&kept), None, &none);
        assert!(!exists(&kept));

        // Saved without touching the icon: nothing goes.
        let same = mk("h", 30);
        finish_edit(&d, &mut vec![], Some(&same), Some(&same), &none);
        assert!(exists(&same));

        // Cancel: whatever was imported during the edit goes; the saved icon stays.
        let staged_a = mk("h", 40);
        let mut staged = vec![staged_a.clone()];
        cancel_edit(&d, &mut staged, &|n| n == same);
        assert!(!exists(&staged_a) && exists(&same));

        // A name another host still uses is never deleted.
        let shared = mk("h", 50);
        finish_edit(&d, &mut vec![], Some(&shared), None, &|n| n == shared);
        assert!(exists(&shared));

        // Host deleted: its icon file goes.
        remove(&d, &same);
        assert!(!exists(&same));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn old_vaults_without_icons_still_load() {
        let old = r#"{"hosts":[{"id":"a","label":"web","address":"10.0.0.1","port":22}]}"#;
        let v: crate::vault::Vault = serde_json::from_str(old).unwrap();
        assert_eq!(v.hosts[0].icon, None);
        let mut h = v.hosts[0].clone();
        h.icon = Some("a-0123abcd.png".into());
        let back: crate::vault::Host = serde_json::from_str(&serde_json::to_string(&h).unwrap()).unwrap();
        assert_eq!(back.icon.as_deref(), Some("a-0123abcd.png"));
    }
}
