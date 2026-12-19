//! Pane focus inside a session: the terminal (with the bar in Shell mode) or the AI
//! (the bar in AI mode and the conversation drawer above it) is the *active pane*, and
//! only the active pane receives keyboard input. The panes are stacked (terminal on
//! top, drawer and bar below), so focus moves on a click into a pane or from the
//! keyboard (Ctrl+`, Ctrl+Shift+L, Ctrl+Space) — never because the pointer drifted
//! over the terminal while someone types a question. While a palette, menu, popup or
//! dialog is open neither pane gets keys.
//!
//! The routing decisions are pure functions here so they can be unit-tested; the
//! session code (workspace.rs) feeds them pointer samples and pane rectangles.

use eframe::egui::{Pos2, Rect};

/// One of the two panes of a session.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Pane {
    #[default]
    Terminal,
    Ai,
}

/// Per-session pane state.
#[derive(Clone, Copy, Debug, Default)]
pub struct PaneState {
    pub active: Pane,
}

/// What the pointer did this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct PointerSample {
    pub pos: Option<Pos2>,
    /// A button went down this frame.
    pub pressed: bool,
}

/// Which pane is under `pos`. The AI region (drawer + AI bar) wins where they touch.
pub fn pane_at(pos: Option<Pos2>, term: Option<Rect>, ai: Option<Rect>) -> Option<Pane> {
    let p = pos?;
    if ai.is_some_and(|r| r.contains(p)) {
        Some(Pane::Ai)
    } else if term.is_some_and(|r| r.contains(p)) {
        Some(Pane::Terminal)
    } else {
        None
    }
}

/// Updates the active pane from this frame's pointer; returns the new pane if it changed.
/// Only a press switches panes. `ai` is None when no AI surface is on screen (then
/// the terminal is active). `overlay`: a palette, menu, popup or dialog is open.
pub fn follow_pointer(st: &mut PaneState, s: PointerSample, term: Option<Rect>, ai: Option<Rect>, overlay: bool) -> Option<Pane> {
    if ai.is_none() {
        return set(st, Pane::Terminal);
    }
    if overlay || !s.pressed {
        return None;
    }
    pane_at(s.pos, term, ai).and_then(|p| set(st, p))
}

fn set(st: &mut PaneState, p: Pane) -> Option<Pane> {
    if st.active == p {
        None
    } else {
        st.active = p;
        Some(p)
    }
}

/// Which pane gets this frame's keyboard input (None while an overlay is open).
pub fn key_target(st: &PaneState, overlay: bool) -> Option<Pane> {
    if overlay {
        None
    } else {
        Some(st.active)
    }
}

/// The other pane (Ctrl+`): the AI input is always one keystroke away in the bar.
pub fn toggled(active: Pane) -> Pane {
    match active {
        Pane::Terminal => Pane::Ai,
        Pane::Ai => Pane::Terminal,
    }
}

/// `TERMAI_DEMO_FOCUS=terminal|ai` pins the active pane in demos (screenshots have no pointer).
pub fn demo_pane() -> Option<Pane> {
    match std::env::var("TERMAI_DEMO_FOCUS").ok()?.as_str() {
        "terminal" => Some(Pane::Terminal),
        "ai" => Some(Pane::Ai),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    /// Terminal on top, the drawer + AI bar below it.
    fn rects() -> (Option<Rect>, Option<Rect>) {
        (Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 400.0))), Some(Rect::from_min_max(pos2(0.0, 400.0), pos2(1000.0, 700.0))))
    }
    fn at(y: f32, pressed: bool) -> PointerSample {
        PointerSample { pos: Some(pos2(300.0, y)), pressed }
    }

    #[test]
    fn a_press_activates_the_pane() {
        let (t, a) = rects();
        let mut st = PaneState::default();
        assert_eq!(follow_pointer(&mut st, at(500.0, true), t, a, false), Some(Pane::Ai));
        assert_eq!(follow_pointer(&mut st, at(100.0, true), t, a, false), Some(Pane::Terminal));
    }

    #[test]
    fn hovering_never_moves_the_keyboard() {
        let (t, a) = rects();
        let mut st = PaneState { active: Pane::Ai };
        // Someone types a question and moves the pointer up to read the output.
        assert_eq!(follow_pointer(&mut st, at(100.0, false), t, a, false), None);
        assert_eq!(st.active, Pane::Ai);
        let mut st = PaneState { active: Pane::Terminal };
        assert_eq!(follow_pointer(&mut st, at(600.0, false), t, a, false), None);
        assert_eq!(st.active, Pane::Terminal);
    }

    #[test]
    fn keyboard_switch_sticks() {
        let (t, a) = rects();
        let mut st = PaneState { active: Pane::Ai };
        st.active = toggled(st.active);
        assert_eq!(st.active, Pane::Terminal);
        assert_eq!(follow_pointer(&mut st, at(650.0, false), t, a, false), None);
        assert_eq!(st.active, Pane::Terminal);
        assert_eq!(toggled(Pane::Terminal), Pane::Ai);
    }

    #[test]
    fn overlays_block_switching_and_keys() {
        let (t, a) = rects();
        let mut st = PaneState::default();
        assert_eq!(follow_pointer(&mut st, at(600.0, true), t, a, true), None);
        assert_eq!(key_target(&st, true), None);
        assert_eq!(key_target(&st, false), Some(Pane::Terminal));
    }

    #[test]
    fn no_ai_surface_means_terminal() {
        let (t, _) = rects();
        let mut st = PaneState { active: Pane::Ai };
        assert_eq!(follow_pointer(&mut st, at(100.0, false), t, None, false), Some(Pane::Terminal));
    }

    #[test]
    fn ai_region_wins_on_the_shared_edge() {
        let (t, a) = rects();
        assert_eq!(pane_at(Some(pos2(10.0, 400.0)), t, a), Some(Pane::Ai));
        assert_eq!(pane_at(Some(pos2(10.0, 800.0)), t, a), None);
    }
}
