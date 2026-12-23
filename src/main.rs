#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod acp;
#[cfg(test)]
mod acp_e2e;
mod agent_detect;
mod agent_icons;
mod agent_files;
mod ai;
mod ai_bar;
mod ai_timeline;
mod ai_panel;
mod app;
mod attach;
mod blockfmt;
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
mod handoff;
mod host_icons;
mod launch;
mod mcp_bridge;
mod mentions;
mod pages;
mod policy;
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
mod update;
mod update_ui;
mod vault;
#[cfg(windows)]
mod winplat;
mod workspace;
mod zoom;

use eframe::egui;

#[derive(Default)]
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
    /// `--cwd <dir>`: the first local shell starts there.
    pub cwd: Option<std::path::PathBuf>,
    /// A positional `ssh://[user@]host[:port]` link (the protocol handler), or why it was refused.
    pub ssh_url: Option<Result<launch::SshUrl, String>>,
    /// `--purge-data`: delete TermAI's files and keychain entries, then exit without a window.
    pub purge_data: bool,
}

fn parse_args() -> Options {
    let mut o = Options { zoom: std::env::var("TERMAI_ZOOM").ok().and_then(|z| z.parse().ok()), ..Default::default() };
    let argv: Vec<String> = std::env::args().skip(1).collect();
    // A link comes from a web page through the protocol handler (`termai.exe "%1"`): it
    // comes first and must be the only argument, so a crafted link can't smuggle in options.
    if launch::is_link_launch(&argv) {
        o.ssh_url = Some(match argv.as_slice() {
            [url] => launch::parse_ssh_url(url),
            _ => Err("A link must be the only argument.".into()),
        });
        return o;
    }
    let mut args = argv.into_iter();
    let mut goal = None;
    let mut log = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--screenshot" => o.screenshot = args.next().map(Into::into),
            "--demo" => o.demo = args.next(),
            "--agent-test" => goal = args.next(),
            "--agent-log" => log = args.next().map(std::path::PathBuf::from),
            "--zoom" => o.zoom = args.next().and_then(|z| z.trim_end_matches('%').parse::<f32>().ok()).map(|z| if z > 5.0 { z / 100.0 } else { z }),
            "--cwd" => o.cwd = args.next().map(|d| launch::cwd_arg(&d)),
            "--purge-data" => o.purge_data = true,
            // Restarted after an update (winplat::register_restart): a normal start.
            "--restored" => {}
            _ => {}
        }
    }
    if let (Some(g), Some(l)) = (goal, log) {
        o.agent_test = Some((g, l));
    }
    o
}

fn main() -> eframe::Result {
    // TermAI's tools for a coding agent, started by the agent itself: no window.
    if let Some(code) = mcp_bridge::startup() {
        std::process::exit(code);
    }
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() == Some(winplat::GL_PROBE_ARG) {
        gl_probe();
    }
    // Default-terminal switches, and the COM server for console sessions (handoff.rs).
    #[cfg(windows)]
    if let Some(code) = handoff::startup() {
        std::process::exit(code);
    }
    // The elevated `--apply-update` helper, and cleaning up after the last update (update.rs).
    if let Some(code) = update::startup() {
        std::process::exit(code);
    }
    let opts = parse_args();
    if opts.purge_data {
        launch::purge_data();
        return Ok(());
    }
    #[cfg(windows)]
    {
        winplat::set_app_user_model_id();
        winplat::choose_opengl();
        if opts.screenshot.is_none() && opts.demo.is_none() && opts.agent_test.is_none() {
            winplat::register_restart();
        }
    }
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

/// `--gl-probe` (winplat::choose_opengl): an off-screen window like the real one that exits
/// 0 once it has drawn a few frames; Mesa ends the process instead when it can't.
#[cfg(windows)]
fn gl_probe() -> ! {
    struct Probe(u32);
    impl eframe::App for Probe {
        fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
            // Text, so the font atlas is uploaded: that is where Mesa's d3d12 driver fails.
            ui.label("TermAI");
            self.0 += 1;
            if self.0 > 3 {
                std::process::exit(0);
            }
            ui.ctx().request_repaint();
        }
    }
    let viewport = egui::ViewportBuilder::default()
        .with_inner_size([64.0, 64.0])
        .with_position([-32000.0, -32000.0])
        .with_decorations(!chrome::CUSTOM_TITLE_BAR)
        .with_transparent(true)
        .with_taskbar(false)
        .with_active(false);
    let native = eframe::NativeOptions { viewport, persist_window: false, ..Default::default() };
    let _ = eframe::run_native("TermAI", native, Box::new(|_| Ok(Box::new(Probe(0)))));
    std::process::exit(1)
}
