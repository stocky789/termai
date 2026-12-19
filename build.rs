//! Windows: turns assets/icon/*.svg into a multi-size .ico and embeds it in termai.exe,
//! together with the version information Explorer shows under Properties › Details
//! (file description, version, product name, publisher, copyright).
//!
//! The publisher and copyright come from `[package.metadata.termai]` in Cargo.toml; the
//! version comes from `[package] version`.

use std::path::{Path, PathBuf};

/// Sizes in the .ico. Explorer, the taskbar and Alt+Tab pick the nearest one.
const SIZES: &[u32] = &[16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
/// At or below this size the bolder small artwork is used.
const SMALL_MAX: u32 = 32;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon/termai.svg");
    println!("cargo:rerun-if-changed=assets/icon/termai-small.svg");
    println!("cargo:rerun-if-changed=Cargo.toml");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ico = out.join("termai.ico");
    write_ico(&ico, &out);

    let meta = Meta::from_cargo_toml();
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let year = meta.copyright_year;

    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico.to_str().unwrap())
        .set("FileDescription", "TermAI")
        .set("ProductName", "TermAI")
        .set("CompanyName", &meta.publisher)
        .set("LegalCopyright", &format!("Copyright © {year} {}", meta.publisher))
        .set("OriginalFilename", "termai.exe")
        .set("InternalName", "termai")
        .set("Comments", &std::env::var("CARGO_PKG_DESCRIPTION").unwrap_or_default())
        .set("FileVersion", &version)
        .set("ProductVersion", &version)
        .set_language(0x0409); // English (United States)
    if let Err(e) = res.compile() {
        // A missing Windows SDK shouldn't stop a build; the exe just has no icon/details.
        println!("cargo:warning=Couldn't embed the icon and version info: {e}");
    }
}

/// Renders every size (PNG entries; Windows Vista and later read them) into one .ico,
/// and keeps the PNGs next to it for checking.
fn write_ico(path: &Path, out: &Path) {
    let big = std::fs::read("assets/icon/termai.svg").expect("assets/icon/termai.svg");
    let small = std::fs::read("assets/icon/termai-small.svg").expect("assets/icon/termai-small.svg");
    let pngs: Vec<(u32, Vec<u8>)> = SIZES
        .iter()
        .map(|&s| {
            let png = render_png(if s <= SMALL_MAX { &small } else { &big }, s);
            let _ = std::fs::write(out.join(format!("termai-{s}.png")), &png);
            (s, png)
        })
        .collect();

    // ICONDIR, then one ICONDIRENTRY per image, then the images.
    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    ico.extend_from_slice(&(pngs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pngs.len() as u32;
    for (s, png) in &pngs {
        let dim = if *s >= 256 { 0u8 } else { *s as u8 }; // 0 means 256
        ico.extend_from_slice(&[dim, dim, 0, 0]); // width, height, palette, reserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // colour planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in &pngs {
        ico.extend_from_slice(png);
    }
    std::fs::write(path, ico).expect("write termai.ico");
}

fn render_png(svg: &[u8], size: u32) -> Vec<u8> {
    let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default(), &Default::default()).expect("parse icon SVG");
    let scale = size as f32 / tree.size().width().max(tree.size().height());
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size).unwrap();
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap.encode_png().expect("encode icon PNG")
}

/// `[package.metadata.termai]` from Cargo.toml (read by hand to keep build deps small).
struct Meta {
    publisher: String,
    copyright_year: String,
}

impl Meta {
    fn from_cargo_toml() -> Self {
        let text = std::fs::read_to_string("Cargo.toml").unwrap_or_default();
        let mut in_section = false;
        let mut m = Meta { publisher: "The TermAI contributors".into(), copyright_year: "2026".into() };
        for line in text.lines() {
            let l = line.trim();
            if l.starts_with('[') {
                in_section = l == "[package.metadata.termai]";
                continue;
            }
            if !in_section {
                continue;
            }
            let Some((k, v)) = l.split_once('=') else { continue };
            let v = v.trim().trim_matches('"').to_string();
            match k.trim() {
                "publisher" => m.publisher = v,
                "copyright_year" => m.copyright_year = v,
                _ => {}
            }
        }
        m
    }
}
