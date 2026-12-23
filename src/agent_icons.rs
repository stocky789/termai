//! Brand marks for the coding agents (Claude, OpenAI/Codex, Gemini), drawn wherever an
//! agent is named: Settings › Agents, the model picker and chip, and the header of the
//! agent's reply cards. The SVGs (assets/agent_icons, from Simple Icons, CC0) are
//! rendered with resvg at the size on screen and kept as textures.
//!
//! Which mark an agent gets is read from its id, name and command, so a custom agent
//! such as `npx some-claude-wrapper` or one named "Gemini (work)" gets the right one too.

use std::collections::HashMap;
use std::sync::Mutex;

use eframe::egui::{self, Color32, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Brand {
    Claude,
    OpenAi,
    Gemini,
}

impl Brand {
    fn svg(self) -> &'static [u8] {
        match self {
            Brand::Claude => include_bytes!("../assets/agent_icons/claude.svg"),
            Brand::OpenAi => include_bytes!("../assets/agent_icons/openai.svg"),
            Brand::Gemini => include_bytes!("../assets/agent_icons/gemini.svg"),
        }
    }

    /// The colour the texture is multiplied by: the OpenAI mark is white in the file and
    /// takes the text colour; the others keep their own colours.
    pub fn tint(self) -> Color32 {
        match self {
            Brand::OpenAi => crate::style::TEXT_PRIMARY,
            _ => Color32::WHITE,
        }
    }
}

/// The mark for an agent, from its id, then its name and command.
pub fn for_agent(id: &str, name: &str, command: &str) -> Option<Brand> {
    match id {
        "claude-code" => return Some(Brand::Claude),
        "codex" => return Some(Brand::OpenAi),
        "gemini" | "antigravity" => return Some(Brand::Gemini),
        _ => {}
    }
    for_text(name).or_else(|| for_text(command))
}

/// The mark named by some text ("Claude Code", "@agentclientprotocol/codex-acp", …).
pub fn for_text(text: &str) -> Option<Brand> {
    let t = text.to_ascii_lowercase();
    if t.contains("claude") || t.contains("anthropic") {
        Some(Brand::Claude)
    } else if t.contains("codex") || t.contains("openai") || t.contains("chatgpt") {
        Some(Brand::OpenAi)
    } else if t.contains("gemini") || t.contains("antigravity") {
        Some(Brand::Gemini)
    } else {
        None
    }
}

static CACHE: Mutex<Option<HashMap<(Brand, u32), egui::TextureHandle>>> = Mutex::new(None);

/// The mark as a texture `px` pixels square (sharp at the current zoom).
pub fn texture(ctx: &egui::Context, brand: Brand, px: u32) -> Option<egui::TextureHandle> {
    let px = px.clamp(8, 256);
    let mut g = CACHE.lock().unwrap();
    let map = g.get_or_insert_with(HashMap::new);
    if let Some(t) = map.get(&(brand, px)) {
        return Some(t.clone());
    }
    let img = render(brand.svg(), px)?;
    let tex = ctx.load_texture(format!("agent-icon-{brand:?}-{px}"), img, egui::TextureOptions::LINEAR);
    map.insert((brand, px), tex.clone());
    Some(tex)
}

fn render(svg: &[u8], px: u32) -> Option<egui::ColorImage> {
    let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default(), &Default::default()).ok()?;
    let size = tree.size();
    let scale = px as f32 / size.width().max(size.height());
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px, px)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    // tiny-skia is premultiplied, as egui wants.
    Some(egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data()))
}

/// Draws the mark into `rect`.
pub fn paint(p: &egui::Painter, rect: Rect, brand: Brand) {
    let ppp = p.ctx().pixels_per_point();
    let px = (rect.width().max(rect.height()) * ppp).ceil() as u32;
    if let Some(t) = texture(p.ctx(), brand, px) {
        p.image(t.id(), rect, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), brand.tint());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brands_from_agents() {
        assert_eq!(for_agent("claude-code", "", ""), Some(Brand::Claude));
        assert_eq!(for_agent("x", "My agent", "npx -y @agentclientprotocol/codex-acp"), Some(Brand::OpenAi));
        assert_eq!(for_agent("x", "Gemini (work)", "/opt/g --acp"), Some(Brand::Gemini));
        assert_eq!(for_agent("antigravity", "", ""), Some(Brand::Gemini));
        assert_eq!(for_agent("x", "Goose", "goose acp"), None);
        assert_eq!(for_text("@agentclientprotocol/claude-agent-acp"), Some(Brand::Claude));
    }

    #[test]
    fn every_mark_renders() {
        for b in [Brand::Claude, Brand::OpenAi, Brand::Gemini] {
            let img = render(b.svg(), 32).expect("renders");
            assert!(img.as_raw().chunks(4).any(|c| c[3] > 0), "{b:?} is blank");
        }
    }
}
