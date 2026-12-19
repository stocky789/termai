#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod acp;
mod agent_detect;
mod agent_icons;
mod agent_files;
mod ai;
mod ai_bar;
mod ai_timeline;
mod ai_panel;
mod app;
mod attach;
mod chrome;
mod cmdspec;
mod complete;
mod complete_ui;
mod completer;
mod cred_app;
mod cred_ui;
mod credentials;
mod crosstalk;
mod danger;
mod editor;
mod focus;
mod fonts;
mod glass;
mod host_icons;
mod pages;
mod session;
mod shell_integration;
#[cfg(test)]
mod ssh_test;
mod sftp;
mod sftp_ops;
mod style;
mod term;
mod termview;
mod threads;
mod threads_ui;
#[cfg(target_os = "linux")]
mod keychain;
mod vault;
mod workspace;
mod zoom;

use eframe::egui;

pub struct Options {
    pub screenshot: Option<std::path::PathBuf>,
    /// Starts on a demo screen with sample data (also used for screenshots):
    /// "hosts", "session", "settings", "sftp", "sftp-editor", "sftp-review".
    pub demo: Option<String>,
    /// Developer check of the built-in agent: `--agent-test "<goal>" --agent-log <file>`
    /// opens a local shell, gives the agent the goal (permission "safe", settings not
    /// saved), writes every step to the file when it finishes, and closes.
    pub agent_test: Option<(String, std::path::PathBuf)>,
    /// Start at this interface zoom (`--zoom 1.5` or env `TERMAI_ZOOM=1.5`), e.g. for screenshots.
    pub zoom: Option<f32>,
}

fn parse_args() -> Options {
    let mut o = Options { screenshot: None, demo: None, agent_test: None, zoom: std::env::var("TERMAI_ZOOM").ok().and_then(|z| z.parse().ok()) };
    let mut args = std::env::args().skip(1);
    let mut goal = None;
    let mut log = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--screenshot" => o.screenshot = args.next().map(Into::into),
            "--demo" => o.demo = args.next(),
            "--agent-test" => goal = args.next(),
            "--agent-log" => log = args.next().map(std::path::PathBuf::from),
            "--zoom" => o.zoom = args.next().and_then(|z| z.trim_end_matches('%').parse::<f32>().ok()).map(|z| if z > 5.0 { z / 100.0 } else { z }),
            _ => {}
        }
    }
    if let (Some(g), Some(l)) = (goal, log) {
        o.agent_test = Some((g, l));
    }
    o
}

fn main() -> eframe::Result {
    let opts = parse_args();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("TermAI")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([760.0, 480.0])
        .with_icon(chrome::app_icon())
        // On Windows and Linux the app draws its own title bar (see chrome.rs).
        .with_decorations(!chrome::CUSTOM_TITLE_BAR)
        // Glass themes show the blurred desktop through the window (glass.rs).
        .with_transparent(cfg!(windows));
    if opts.screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    // The Wayland app_id and X11 WM_CLASS; must match packaging/linux/termai.desktop.
    #[cfg(target_os = "linux")]
    {
        viewport = viewport.with_app_id("termai");
    }
    let mut native = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(target_os = "macos")]
    if opts.screenshot.is_some() {
        native.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    native.persist_window = opts.screenshot.is_none();
    eframe::run_native("TermAI", native, Box::new(move |cc| Ok(Box::new(app::App::new(cc, opts)))))
}
