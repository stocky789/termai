//! Writes the installer's generated files into <out-dir>:
//!
//!   banner.bmp   493x58   banner at the top of the WixUI dialogs
//!   dialog.bmp   493x312  background of the welcome and finish dialogs
//!   termai.ico            Add/Remove Programs icon (same sizes and artwork as build.rs)
//!   License.rtf           LICENSE, reflowed for the license page
//!
//!   msi-assets <repo-root> <out-dir>

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use std::path::Path;

/// Sizes in the .ico, as in build.rs.
const ICO_SIZES: &[u32] = &[16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
/// At or below this size the bolder small artwork is used, as in build.rs.
const SMALL_MAX: u32 = 32;
/// Hard-wrapped LICENSE lines shorter than this end a line on purpose (addresses, sample notices).
const SHORT_LINE: usize = 55;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [root, out] = args.as_slice() else {
        eprintln!("usage: msi-assets <repo-root> <out-dir>");
        std::process::exit(2);
    };
    let (root, out) = (Path::new(root), Path::new(out));
    std::fs::create_dir_all(out).expect("create the output directory");
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_else(|e| panic!("{p}: {e}"));
    let big = read("assets/icon/termai.svg");
    let small = read("assets/icon/termai-small.svg");
    let write = |name: &str, data: &[u8]| std::fs::write(out.join(name), data).unwrap_or_else(|e| panic!("{name}: {e}"));

    write("banner.bmp", &bmp(&render(&banner_svg(&big), 493, 58)));
    write("dialog.bmp", &bmp(&render(&dialog_svg(&big), 493, 312)));
    write("termai.ico", &ico(&big, &small));
    write("License.rtf", rtf(&read("LICENSE")).as_bytes());
}

/// The icon's markup inside a nested <svg> placed at (x, y) with the given size.
fn place_icon(icon: &str, x: u32, y: u32, size: u32) -> String {
    let start = icon.find("<svg").expect("icon <svg>");
    let body_start = start + icon[start..].find('>').expect("end of the <svg> tag") + 1;
    let body_end = icon.rfind("</svg>").expect("icon </svg>");
    format!(
        r#"<svg x="{x}" y="{y}" width="{size}" height="{size}" viewBox="0 0 256 256">{}</svg>"#,
        &icon[body_start..body_end]
    )
}

/// White, with the icon at the right; WixUI draws the dialog title over the left part.
fn banner_svg(icon: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="493" height="58" viewBox="0 0 493 58">
  <rect width="493" height="58" fill="#FFFFFF"/>
  {}
</svg>"##,
        place_icon(icon, 437, 5, 48)
    )
}

/// A dark panel with the icon on the left 164 px; WixUI draws the text on white from x = 180.
fn dialog_svg(icon: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="493" height="312" viewBox="0 0 493 312">
  <defs>
    <linearGradient id="msiPanel" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#252A36"/>
      <stop offset="1" stop-color="#13151B"/>
    </linearGradient>
    <linearGradient id="msiAccent" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#4C8DFF"/>
      <stop offset="1" stop-color="#A78BFA"/>
    </linearGradient>
  </defs>
  <rect width="493" height="312" fill="#FFFFFF"/>
  <rect width="164" height="312" fill="url(#msiPanel)"/>
  <rect x="164" width="3" height="312" fill="url(#msiAccent)"/>
  {}
</svg>"##,
        place_icon(icon, 22, 56, 120)
    )
}

fn render(svg: &str, width: u32, height: u32) -> Pixmap {
    let tree = Tree::from_data(svg.as_bytes(), &Options::default(), &Default::default()).expect("parse SVG");
    let scale = width as f32 / tree.size().width();
    let mut pixmap = Pixmap::new(width, height).expect("pixmap");
    resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap
}

/// A bottom-up 24-bit BMP. The scenes are opaque, so premultiplied RGBA is plain RGB.
fn bmp(pixmap: &Pixmap) -> Vec<u8> {
    let (w, h) = (pixmap.width(), pixmap.height());
    let row = (w * 3).next_multiple_of(4);
    let size = 54 + row * h;
    let mut b = Vec::with_capacity(size as usize);
    // BITMAPFILEHEADER
    b.extend_from_slice(b"BM");
    b.extend_from_slice(&size.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&54u32.to_le_bytes());
    // BITMAPINFOHEADER
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&(w as i32).to_le_bytes());
    b.extend_from_slice(&(h as i32).to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // planes
    b.extend_from_slice(&24u16.to_le_bytes()); // bits per pixel
    b.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    b.extend_from_slice(&(row * h).to_le_bytes());
    b.extend_from_slice(&2835i32.to_le_bytes()); // 72 dpi
    b.extend_from_slice(&2835i32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    let pad = (row - w * 3) as usize;
    for line in pixmap.data().chunks_exact(w as usize * 4).rev() {
        for px in line.chunks_exact(4) {
            b.extend_from_slice(&[px[2], px[1], px[0]]);
        }
        b.extend(std::iter::repeat_n(0, pad));
    }
    b
}

/// PNG entries in one .ico, laid out as in build.rs.
fn ico(big: &str, small: &str) -> Vec<u8> {
    let pngs: Vec<(u32, Vec<u8>)> = ICO_SIZES
        .iter()
        .map(|&s| {
            let svg = if s <= SMALL_MAX { small } else { big };
            let tree = Tree::from_data(svg.as_bytes(), &Options::default(), &Default::default()).expect("parse icon SVG");
            let scale = s as f32 / tree.size().width().max(tree.size().height());
            let mut pixmap = Pixmap::new(s, s).expect("pixmap");
            resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
            (s, pixmap.encode_png().expect("encode icon PNG"))
        })
        .collect();
    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    ico.extend_from_slice(&(pngs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pngs.len() as u32;
    for (s, png) in &pngs {
        let dim = if *s >= 256 { 0u8 } else { *s as u8 }; // 0 means 256
        ico.extend_from_slice(&[dim, dim, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes()); // colour planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in &pngs {
        ico.extend_from_slice(png);
    }
    ico
}

/// LICENSE as RTF. Paragraphs are reflowed so the narrow license box wraps them cleanly;
/// centred headings stay centred and indented list items stay indented.
fn rtf(text: &str) -> String {
    let mut out = String::from("{\\rtf1\\ansi\\ansicpg1252\\deff0{\\fonttbl{\\f0\\fswiss\\fcharset0 Segoe UI;}}\\viewkind4\\uc1\\f0\\fs17\n");
    let text = text.replace('\r', "");
    for para in text.split("\n\n") {
        let lines: Vec<&str> = para.lines().filter(|l| !l.trim().is_empty()).collect();
        let Some(first) = lines.first() else { continue };
        let indent = |l: &str| l.len() - l.trim_start().len();
        let heading = indent(first) >= 8;
        out.push_str(if heading {
            "\\pard\\qc\\sa120\\b "
        } else if lines.iter().all(|l| indent(l) >= 4) {
            "\\pard\\li360\\sa120 "
        } else {
            "\\pard\\sa120 "
        });
        for (i, line) in lines.iter().enumerate() {
            let line = line.trim();
            escape_rtf(line, &mut out);
            if i + 1 < lines.len() {
                out.push_str(if heading || line.len() < SHORT_LINE { "\\line " } else { " " });
            }
        }
        out.push_str(if heading { "\\b0\\par\n" } else { "\\par\n" });
    }
    out.push('}');
    out
}

fn escape_rtf(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '\\' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_ascii() => out.push(c),
            c => {
                let mut units = [0u16; 2];
                for u in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{}?", *u as i16));
                }
            }
        }
    }
}
