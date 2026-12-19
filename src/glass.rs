//! Glass themes: the window shows a blurred view of what is behind it, under the
//! theme's tint. The surfaces on top are the translucent tokens in style.rs.
//!
//! The blur is the system's (Windows acrylic). Elsewhere the window stays opaque and
//! a glass theme is drawn on its tint alone.

use eframe::egui::{self, Rect};

use crate::style;

/// The window, for [`set_backdrop`]: `None` where there is no system blur to ask for.
pub fn window(cc: &eframe::CreationContext<'_>) -> Option<isize> {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(h) = cc.window_handle() {
            if let RawWindowHandle::Win32(w) = h.as_raw() {
                return Some(w.hwnd.get());
            }
        }
    }
    let _ = cc;
    None
}

/// Turns the system's blurred backdrop (Windows 11 acrylic) on or off behind the
/// window's transparent pixels. Windows shows it as a flat colour while the window is
/// not the active one, and older versions ignore the request (plain see-through).
#[cfg(windows)]
pub fn set_backdrop(hwnd: isize, on: bool) {
    #[link(name = "dwmapi", kind = "raw-dylib")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attr: u32, value: *const core::ffi::c_void, size: u32) -> i32;
        fn DwmExtendFrameIntoClientArea(hwnd: isize, margins: *const [i32; 4]) -> i32;
    }
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    const DWMSBT_NONE: i32 = 1;
    const DWMSBT_ACRYLIC: i32 = 3;
    let dark: i32 = 1;
    let kind = if on { DWMSBT_ACRYLIC } else { DWMSBT_NONE };
    // The backdrop is drawn in the window frame: the frame covers the whole window.
    let margins = if on { [-1i32; 4] } else { [0i32; 4] };
    // SAFETY: `hwnd` is this process's live window; the pointers are to locals of
    // the stated sizes and are only read during each call.
    unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dark as *const i32).cast(), 4);
        DwmExtendFrameIntoClientArea(hwnd, &margins);
        DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, (&kind as *const i32).cast(), 4);
    }
}

/// With the frame extended over the window, Windows draws its own caption buttons
/// there and they show through the glass under ours. A window without a system
/// menu gets none, so the style is kept off while glass is on (winit puts it back
/// when the window's state changes: call this every frame).
#[cfg(windows)]
pub fn keep_native_caption_hidden(hwnd: isize, glass: bool) {
    #[link(name = "user32", kind = "raw-dylib")]
    extern "system" {
        fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
        fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    }
    const GWL_STYLE: i32 = -16;
    const WS_SYSMENU: isize = 0x0008_0000;
    // No move, no size, no z-order change, no activation; the frame is recalculated.
    const FLAGS: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0010 | 0x0020;
    // SAFETY: `hwnd` is this process's live window; these calls take no pointers.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let want = if glass { style & !WS_SYSMENU } else { style | WS_SYSMENU };
        if want != style {
            SetWindowLongPtrW(hwnd, GWL_STYLE, want);
            SetWindowPos(hwnd, 0, 0, 0, 0, 0, FLAGS);
        }
    }
}

#[cfg(not(windows))]
pub fn set_backdrop(_hwnd: isize, _on: bool) {}
#[cfg(not(windows))]
pub fn keep_native_caption_hidden(_hwnd: isize, _glass: bool) {}

/// Paints the glass theme's tint over the whole window, under everything else: one
/// flat colour.
pub fn paint_tint(painter: &egui::Painter, rect: Rect) {
    if let Some(tint) = style::glass_tint() {
        painter.rect_filled(rect, 0.0, tint);
    }
}
