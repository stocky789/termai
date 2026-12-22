//! Built-in updates: checks the newest release, downloads it in the background and installs it
//! the way this copy was installed.
//!
//! Every release carries `latest.json` (what's new, and each file's address and SHA-256) and
//! `latest.json.sig`, an Ed25519 signature made in CI (.github/workflows/release.yml) with a key
//! whose public half is built in below. A manifest without a good signature is ignored, and a
//! downloaded file must match the manifest's SHA-256 before it is used.
//!
//! How it installs:
//! - `$APPIMAGE` is set: the AppImage file is replaced.
//! - the program is under /usr and a package manager owns it: the package is installed with
//!   pkexec (the system asks for the password), so dpkg / rpm / pacman stay in step.
//! - anything else (Windows, the tarball, a binary copied anywhere): the program file is
//!   replaced in place. Windows allows renaming a running exe, so the old one is moved aside as
//!   `termai.exe.old` (`.old.N` while an older one still runs) and removed on the next start.
//!   A folder this user can't write gets one
//!   UAC (Windows) or pkexec (Linux) prompt.
//!
//! Builds not made by the release workflow (no `TERMAI_RELEASE=1` at compile time) only say that
//! a new version exists; they never replace themselves.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use eframe::egui;
use serde::Deserialize;

pub const RELEASES_URL: &str = "https://github.com/stocky789/termai/releases/latest";
const MANIFEST_URL: &str = "https://github.com/stocky789/termai/releases/latest/download/latest.json";
/// The release signing key's public half (raw Ed25519, base64). The private half is the
/// `UPDATE_SIGNING_KEY` secret of the GitHub release workflow.
const PUBLIC_KEY: &str = "KwJaqgDnapSPNduERI9xMFbegUoNfPJuVNg9uBphcQI=";
/// Automatic checks: this long after start, then this often.
const FIRST_CHECK_AFTER: f64 = 4.0;
pub const CHECK_EVERY: f64 = 6.0 * 3600.0;
/// "Later" hides the title bar chip for this long.
const SNOOZE: f64 = 24.0 * 3600.0;
const MANIFEST_MAX: u64 = 1 << 20;
const DOWNLOAD_MAX: u64 = 1 << 30;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The release workflow's run number (0 for any other build): a rebuilt release keeps its
/// version, so this tells a newer build of the same version apart.
pub fn build() -> u64 {
    option_env!("TERMAI_BUILD").and_then(|b| b.trim().parse().ok()).unwrap_or(0)
}

/// Built by the release workflow, so it may replace itself.
pub fn official() -> bool {
    option_env!("TERMAI_RELEASE") == Some("1")
}

// =====================================================================
// The manifest
// =====================================================================

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Release {
    pub version: String,
    #[serde(default)]
    pub build: u64,
    /// Release date, YYYY-MM-DD.
    #[serde(default)]
    pub date: String,
    /// The changelog section (Markdown).
    #[serde(default)]
    pub notes: String,
    /// The release page.
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub assets: HashMap<String, Asset>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
}

impl Release {
    /// Names this exact build, for "Skip this version".
    pub fn key(&self) -> String {
        format!("{}+{}", self.version, self.build)
    }
    /// Same version as the running one (a rebuilt release).
    pub fn rebuild(&self) -> bool {
        parse_version(&self.version) == parse_version(VERSION)
    }
    pub fn page(&self) -> &str {
        if self.url.starts_with("https://") {
            &self.url
        } else {
            RELEASES_URL
        }
    }
    /// What's new as plain lines: headings and bullets kept, Markdown marks dropped.
    pub fn note_lines(&self) -> Vec<(bool, String)> {
        let mut out = vec![];
        for l in self.notes.lines() {
            let t = l.trim();
            if t.is_empty() || t.starts_with('>') {
                continue;
            }
            if let Some(h) = t.strip_prefix("### ").or_else(|| t.strip_prefix("## ")) {
                out.push((true, h.trim().to_string()));
            } else if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
                out.push((false, b.replace("**", "").replace('`', "")));
            } else if let Some((false, last)) = out.last_mut() {
                // A bullet wrapped onto the next line.
                last.push(' ');
                last.push_str(&t.replace("**", "").replace('`', ""));
            } else {
                out.push((false, t.replace("**", "").replace('`', "")));
            }
        }
        // Drop headings with nothing under them.
        let mut kept = vec![];
        for (i, (head, t)) in out.iter().enumerate() {
            if *head && out.get(i + 1).is_none_or(|n| n.0) {
                continue;
            }
            kept.push((*head, t.clone()));
        }
        kept
    }
}

pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let mut it = v.trim().trim_start_matches('v').split(['.', '-', '+']);
    let a = it.next()?.parse().ok()?;
    let b = it.next()?.parse().ok()?;
    let c = it.next()?.parse().ok()?;
    Some((a, b, c))
}

/// `version`+`build` is newer than `cur`+`cur_build`. A build number only counts when both
/// have one (a source build, 0, never sees the same version as newer).
pub fn newer(version: &str, build: u64, cur: &str, cur_build: u64) -> bool {
    match (parse_version(version), parse_version(cur)) {
        (Some(a), Some(c)) => a > c || (a == c && cur_build > 0 && build > cur_build),
        _ => false,
    }
}

/// Checks the signature and parses the manifest.
fn verify(manifest: &[u8], signature_b64: &str, public_b64: &str) -> Result<Release, String> {
    let sig = data_encoding::BASE64.decode(signature_b64.trim().as_bytes()).map_err(|_| "The update signature is malformed.".to_string())?;
    let key = data_encoding::BASE64.decode(public_b64.as_bytes()).map_err(|_| "The built-in update key is malformed.".to_string())?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
        .verify(manifest, &sig)
        .map_err(|_| "The update's signature doesn't match. It was not installed.".to_string())?;
    serde_json::from_slice(manifest).map_err(|e| format!("The update information can't be read: {e}"))
}

// =====================================================================
// How this copy was installed
// =====================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pm {
    Apt,
    Dnf,
    Zypper,
    Rpm,
    Pacman,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Install {
    /// Not a release build, or a system without release files: tell, don't install.
    Manual,
    /// Replace this program file (Windows, the tarball, a binary put anywhere).
    Binary(PathBuf),
    AppImage(PathBuf),
    Package(Pm, PathBuf),
}

impl Install {
    pub fn detect() -> Install {
        let supported = cfg!(all(windows, any(target_arch = "x86_64", target_arch = "aarch64")))
            || cfg!(all(target_os = "linux", target_arch = "x86_64"));
        if !official() || !supported {
            return Install::Manual;
        }
        let Ok(exe) = std::env::current_exe() else { return Install::Manual };
        let exe = exe.canonicalize().unwrap_or(exe);
        if cfg!(windows) {
            return Install::Binary(exe);
        }
        if !cfg!(target_os = "linux") {
            return Install::Manual;
        }
        if let Some(p) = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file()) {
            return Install::AppImage(p);
        }
        if exe.starts_with("/usr/") {
            if let Some(pm) = owner(&exe) {
                return Install::Package(pm, exe);
            }
        }
        Install::Binary(exe)
    }

    /// The manifest entry this install needs.
    pub fn asset_key(&self) -> Option<&'static str> {
        Some(match self {
            Install::Manual => return None,
            Install::Binary(_) if cfg!(all(windows, target_arch = "aarch64")) => "windows-aarch64-exe",
            Install::Binary(_) if cfg!(windows) => "windows-x86_64-exe",
            Install::Binary(_) => "linux-x86_64-bin",
            Install::AppImage(_) => "linux-x86_64-appimage",
            Install::Package(Pm::Apt, _) => "linux-x86_64-deb",
            Install::Package(Pm::Pacman, _) => "linux-x86_64-arch",
            Install::Package(_, _) => "linux-x86_64-rpm",
        })
    }

    pub fn can_install(&self) -> bool {
        !matches!(self, Install::Manual)
    }

    /// Replacing a file (not running a package manager) in a folder this user can write: quick,
    /// fine to do while quitting.
    pub fn self_replace(&self) -> bool {
        match self {
            Install::Binary(p) | Install::AppImage(p) => p.parent().is_some_and(dir_writable_cached),
            _ => false,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Install::Manual if !official() => "Built from source",
            Install::Manual => "Manual install",
            Install::Binary(_) if cfg!(windows) => "Windows app",
            Install::Binary(_) => "Linux program",
            Install::AppImage(_) => "AppImage",
            Install::Package(Pm::Apt, _) => "Debian / Ubuntu package",
            Install::Package(Pm::Dnf, _) => "Fedora / RHEL package",
            Install::Package(Pm::Zypper, _) => "openSUSE package",
            Install::Package(Pm::Rpm, _) => "RPM package",
            Install::Package(Pm::Pacman, _) => "Arch package",
        }
    }

    pub fn path(&self) -> Option<&Path> {
        match self {
            Install::Manual => None,
            Install::Binary(p) | Install::AppImage(p) | Install::Package(_, p) => Some(p),
        }
    }
}

fn quiet(cmd: &str, args: &[&std::ffi::OsStr]) -> bool {
    std::process::Command::new(cmd)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn on_path(cmd: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file()))
}

/// The package manager that owns `exe`, if any.
fn owner(exe: &Path) -> Option<Pm> {
    let p = exe.as_os_str();
    if on_path("dpkg-query") && quiet("dpkg-query", &["-S".as_ref(), p]) {
        return Some(Pm::Apt);
    }
    if on_path("rpm") && quiet("rpm", &["-qf".as_ref(), p]) {
        return Some(if on_path("dnf") {
            Pm::Dnf
        } else if on_path("zypper") {
            Pm::Zypper
        } else {
            Pm::Rpm
        });
    }
    if on_path("pacman") && quiet("pacman", &["-Qo".as_ref(), p]) {
        return Some(Pm::Pacman);
    }
    None
}

// =====================================================================
// Network
// =====================================================================

/// Where the manifest comes from and the key it must be signed with. `TERMAI_UPDATE_URL`
/// points the check at another manifest (testing a release before it is published); it must
/// still be signed with the release key.
#[derive(Clone, Debug)]
pub struct Source {
    pub manifest: String,
    pub key: String,
}

impl Default for Source {
    fn default() -> Self {
        let manifest = std::env::var("TERMAI_UPDATE_URL").ok().filter(|u| u.starts_with("https://") || loopback(u)).unwrap_or_else(|| MANIFEST_URL.into());
        Source { manifest, key: PUBLIC_KEY.into() }
    }
}

/// Plain http is allowed only to this computer.
fn loopback(url: &str) -> bool {
    url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:")
}

fn agent(url: &str) -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(format!("TermAI/{VERSION}"))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .max_redirects(8)
        .http_status_as_error(false)
        .https_only(!loopback(url))
        .build()
        .into()
}

fn net_err(e: ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "GitHub took too long to answer.".into(),
        ureq::Error::HostNotFound => "No internet connection (GitHub can't be found).".into(),
        ureq::Error::Io(e) => format!("Couldn't reach GitHub: {e}"),
        e => format!("Couldn't reach GitHub: {e}"),
    }
}

fn get_small(url: &str) -> Result<Vec<u8>, String> {
    let mut r = agent(url).get(url).call().map_err(net_err)?;
    match r.status().as_u16() {
        200 => {}
        404 => return Err("No release with update information yet.".into()),
        s => return Err(format!("GitHub answered {s}.")),
    }
    r.body_mut().with_config().limit(MANIFEST_MAX).read_to_vec().map_err(net_err)
}

/// The raw manifest JSON and its base64 Ed25519 signature, retained so the elevated Windows
/// helper can independently verify the manifest against the compiled-in `PUBLIC_KEY`.
type SignedManifest = (Vec<u8>, String);

/// The newest release, checked against the key, together with the signed payload.
fn fetch_latest_signed(src: &Source) -> Result<(Release, SignedManifest), String> {
    let manifest = get_small(&src.manifest)?;
    let sig = String::from_utf8_lossy(&get_small(&format!("{}.sig", src.manifest))?).into_owned();
    let rel = verify(&manifest, &sig, &src.key)?;
    Ok((rel, (manifest, sig)))
}

/// Where downloads wait to be installed: a per-user folder (`~/.cache/termai/update`,
/// `%LOCALAPPDATA%\termai\update`, `~/Library/Caches/termai/update`), never a shared one.
pub fn stage_dir() -> PathBuf {
    match directories::BaseDirs::new() {
        Some(d) => d.cache_dir().join("termai").join("update"),
        #[cfg(unix)]
        // SAFETY: geteuid has no preconditions and can't fail.
        None => std::env::temp_dir().join(format!("termai-update-{}", unsafe { libc::geteuid() })),
        #[cfg(not(unix))]
        None => std::env::temp_dir().join("termai-update"),
    }
}

/// Creates the staging folder. On Unix it must be a real folder owned by this user and closed
/// to everyone else (0700): the file in it is later handed to the package manager as root, so
/// nobody else may be able to swap it after its hash was checked.
fn prepare_stage_dir() -> Result<PathBuf, String> {
    let dir = stage_dir();
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).map_err(|e| format!("Can't create {}: {e}", dir.display()))?;
        // SAFETY: geteuid has no preconditions and can't fail.
        let me = unsafe { libc::geteuid() };
        // The folder and its parent (`termai`, which we create too).
        for d in [Some(dir.as_path()), dir.parent()].into_iter().flatten() {
            let m = std::fs::symlink_metadata(d).map_err(|e| format!("Can't read {}: {e}", d.display()))?;
            if !m.file_type().is_dir() || m.uid() != me {
                return Err(format!("{} isn't a folder of yours, so the update won't be stored there.", d.display()));
            }
            if m.mode() & 0o077 != 0 {
                std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)).map_err(|e| format!("Can't make {} private: {e}", d.display()))?;
            }
        }
    }
    #[cfg(not(unix))]
    std::fs::create_dir_all(&dir).map_err(|e| format!("Can't create {}: {e}", dir.display()))?;
    Ok(dir)
}

/// A download's temporary file, unique to this process and download, so two copies of TermAI
/// downloading at once don't write into the same file. Startup removes ones left behind.
fn part_path(dir: &Path, name: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    dir.join(format!("{name}.{}-{t:x}-{}.part", std::process::id(), N.fetch_add(1, Ordering::Relaxed)))
}

/// The staged file still has the hash the manifest gives, checked right before it is installed.
fn verify_staged(staged: &Path, a: &Asset) -> Result<(), String> {
    match sha256_file(staged) {
        Ok(h) if h == a.sha256.trim().to_ascii_lowercase() => Ok(()),
        Ok(_) => Err("The downloaded update changed since it was checked, so it wasn't installed. Download it again.".into()),
        Err(e) => Err(format!("Can't read the downloaded update: {e}")),
    }
}

#[derive(Default)]
pub struct Progress {
    pub got: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}

/// Downloads `a` into the staging folder and checks its SHA-256. A file already there with the
/// right hash is used as it is.
fn download(a: &Asset, prog: &Progress, ctx: &egui::Context) -> Result<PathBuf, String> {
    let name = Path::new(&a.name).file_name().and_then(|n| n.to_str()).filter(|n| !n.starts_with('.')).ok_or("The update's file name is invalid.")?;
    let want = a.sha256.trim().to_ascii_lowercase();
    let dir = prepare_stage_dir()?;
    let dest = dir.join(name);
    if dest.is_file() && sha256_file(&dest).is_ok_and(|h| h == want) {
        prog.total.store(a.size, Ordering::Relaxed);
        prog.got.store(a.size, Ordering::Relaxed);
        return Ok(dest);
    }
    if !a.url.starts_with("https://") && !loopback(&a.url) {
        return Err("The update's address isn't secure.".into());
    }
    let r = agent(&a.url).get(&a.url).call().map_err(net_err)?;
    if r.status().as_u16() != 200 {
        return Err(format!("The download failed (GitHub answered {}).", r.status().as_u16()));
    }
    let body = r.into_body();
    prog.total.store(body.content_length().unwrap_or(a.size), Ordering::Relaxed);
    let mut rd = body.into_with_config().limit(DOWNLOAD_MAX).reader();
    let part = part_path(&dir, name);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&part).map_err(|e| format!("Can't write {}: {e}", part.display()))?;
    let written = (|| {
        let mut h = ring::digest::Context::new(&ring::digest::SHA256);
        let mut buf = vec![0u8; 64 * 1024];
        let mut got = 0u64;
        let mut last_paint = std::time::Instant::now();
        loop {
            if prog.cancel.load(Ordering::Relaxed) {
                return Err(String::new());
            }
            let n = rd.read(&mut buf).map_err(|e| format!("The download stopped: {e}"))?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
            f.write_all(&buf[..n]).map_err(|e| format!("Can't write the download: {e}"))?;
            got += n as u64;
            prog.got.store(got, Ordering::Relaxed);
            if last_paint.elapsed() > Duration::from_millis(100) {
                last_paint = std::time::Instant::now();
                ctx.request_repaint();
            }
        }
        f.sync_all().ok();
        if data_encoding::HEXLOWER.encode(h.finish().as_ref()) != want {
            return Err("The download is damaged (its SHA-256 doesn't match). Try again.".into());
        }
        Ok(())
    })();
    drop(f);
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o644));
    }
    // Atomic, so the final name only ever holds a whole, checked file.
    if let Err(e) = std::fs::rename(&part, &dest) {
        let _ = std::fs::remove_file(&part);
        // Another copy of TermAI may have put the same file there first (and have it open).
        if dest.is_file() && sha256_file(&dest).is_ok_and(|h| h == want) {
            return Ok(dest);
        }
        return Err(format!("Can't move the download into place: {e}"));
    }
    Ok(dest)
}

fn sha256_file(p: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(p)?;
    let mut h = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(data_encoding::HEXLOWER.encode(h.finish().as_ref()))
}

// =====================================================================
// Installing
// =====================================================================

/// Whether this user can create files in `dir` (probed with a throwaway file). A folder that
/// isn't there counts as writable: there is nothing to ask for rights to.
fn dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".termai-write-test-{}", std::process::id()));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(f) => {
            drop(f);
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => true,
        Err(_) => !dir.is_dir(),
    }
}

/// [`dir_writable`], probed once per folder (Settings asks every frame).
fn dir_writable_cached(dir: &Path) -> bool {
    static CACHE: std::sync::Mutex<Option<HashMap<PathBuf, bool>>> = std::sync::Mutex::new(None);
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    *c.get_or_insert_with(HashMap::new).entry(dir.to_path_buf()).or_insert_with(|| dir_writable(dir))
}

/// Removes the `termai.exe.old*` files earlier updates left next to `exe`. Ones still running
/// (another window) can't go yet and are left for a later start.
fn remove_old_copies(exe: &Path) {
    let (Some(dir), Some(name)) = (exe.parent(), exe.file_name()) else { return };
    let old = format!("{}.old", name.to_string_lossy());
    let numbered = format!("{old}.");
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n == old || n.starts_with(&numbered) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Holds why "Install when TermAI closes" failed, for the next start to show.
fn quit_failure_file() -> Option<PathBuf> {
    #[cfg(test)]
    {
        None
    }
    #[cfg(not(test))]
    {
        directories::ProjectDirs::from("org", "TermAI", "TermAI").map(|d| d.data_local_dir().join("update-failed.txt"))
    }
}

/// Puts `src` in place of `dst` (the running program or AppImage).
#[cfg(test)]
pub fn replace_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    replace_file_inner(src, dst, None).map(|_| ())
}

fn is_valid_sha256(hex: &str) -> bool {
    let s = hex.trim();
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn paths_same_file(a: &Path, b: &Path) -> bool {
    let (Ok(ca), Ok(cb)) = (a.canonicalize(), b.canonicalize()) else {
        return false;
    };
    #[cfg(windows)]
    {
        ca == cb || ca.to_string_lossy().eq_ignore_ascii_case(&cb.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        ca == cb
    }
}

/// [`replace_file`]; on Windows also returns where the old program was moved to.
/// When `expected_sha256` is given, `src` is opened once and streamed into the temporary
/// `.new` file while computing SHA-256 so the bytes verified are the exact bytes swapped in.
fn replace_file_inner(src: &Path, dst: &Path, expected_sha256: Option<&str>) -> std::io::Result<Option<PathBuf>> {
    let name = dst.file_name().ok_or_else(|| std::io::Error::other("no file name"))?.to_string_lossy().to_string();
    let new = dst.with_file_name(format!(".{name}.new"));
    let _ = std::fs::remove_file(&new);
    if let Some(want) = expected_sha256 {
        let want = want.trim().to_ascii_lowercase();
        if !is_valid_sha256(&want) {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid sha256"));
        }
        let mut rd = std::fs::File::open(src)?;
        let mut wr = std::fs::OpenOptions::new().write(true).create_new(true).open(&new)?;
        let copy_res = (|| -> std::io::Result<()> {
            let mut h = ring::digest::Context::new(&ring::digest::SHA256);
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let n = rd.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                h.update(&buf[..n]);
                wr.write_all(&buf[..n])?;
            }
            wr.sync_all()?;
            let got = data_encoding::HEXLOWER.encode(h.finish().as_ref());
            if got != want {
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "SHA-256 mismatch"));
            }
            Ok(())
        })();
        drop(wr);
        if let Err(e) = copy_res {
            let _ = std::fs::remove_file(&new);
            return Err(e);
        }
    } else {
        std::fs::copy(src, &new)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755))?;
    }
    #[cfg(windows)]
    {
        // A running exe can be renamed but not overwritten. An earlier `.old` still running in
        // another window can't be removed, so the next free `.old.N` is used instead.
        let old = std::iter::once(format!("{name}.old"))
            .chain((1..1000).map(|n| format!("{name}.old.{n}")))
            .map(|n| dst.with_file_name(n))
            .find(|p| {
                let _ = std::fs::remove_file(p);
                !p.exists()
            })
            .unwrap_or_else(|| dst.with_file_name(format!("{name}.old.{}", std::process::id())));
        if let Err(e) = std::fs::rename(dst, &old) {
            let _ = std::fs::remove_file(&new);
            return Err(e);
        }
        if let Err(e) = std::fs::rename(&new, dst) {
            let _ = std::fs::rename(&old, dst);
            let _ = std::fs::remove_file(&new);
            return Err(e);
        }
        Ok(Some(old))
    }
    #[cfg(not(windows))]
    {
        if let Err(e) = std::fs::rename(&new, dst) {
            let _ = std::fs::remove_file(&new);
            return Err(e);
        }
        Ok(None)
    }
}

/// Reads up to `limit` bytes from `p` so an untrusted caller can't force unbounded allocation.
fn read_limited(p: &Path, limit: u64) -> std::io::Result<Vec<u8>> {
    let f = std::fs::File::open(p)?;
    let mut out = Vec::new();
    let n = f.take(limit + 1).read_to_end(&mut out)?;
    if n as u64 > limit {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "file too large"));
    }
    Ok(out)
}

struct ApplyPolicy<'a> {
    current_exe: &'a Path,
    public_key: &'a str,
    cur_version: &'a str,
    cur_build: u64,
}

/// The elevated `--apply-update <src> <dst> <manifest> <sig>` helper's swap. Refuses any
/// target other than the running executable, verifies the manifest's Ed25519 signature against
/// the compiled-in release key (and checks that it is newer than this binary), and verifies
/// `src`'s SHA-256 against that signed manifest while copying it into place. Removes earlier
/// `.old` copies first and has Windows delete the new one at the next restart, since the
/// unelevated program can't remove it from a protected folder.
fn apply_update(src: &Path, dst: &Path, manifest_path: &Path, sig_path: &Path) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let policy = ApplyPolicy {
        current_exe: &exe,
        public_key: PUBLIC_KEY,
        cur_version: VERSION,
        cur_build: build(),
    };
    apply_update_for(src, dst, manifest_path, sig_path, &policy)
}

fn apply_update_for(src: &Path, dst: &Path, manifest_path: &Path, sig_path: &Path, policy: &ApplyPolicy<'_>) -> bool {
    if !paths_same_file(dst, policy.current_exe) {
        return false;
    }
    let Ok(manifest) = read_limited(manifest_path, MANIFEST_MAX) else { return false };
    let Ok(sig_bytes) = read_limited(sig_path, 4096) else { return false };
    let Ok(sig) = std::str::from_utf8(&sig_bytes) else { return false };
    let Ok(rel) = verify(&manifest, sig, policy.public_key) else { return false };
    if !newer(&rel.version, rel.build, policy.cur_version, policy.cur_build) {
        return false;
    }
    let Some(asset_key) = Install::Binary(policy.current_exe.to_path_buf()).asset_key() else { return false };
    let Some(asset) = rel.assets.get(asset_key) else { return false };
    if !is_valid_sha256(&asset.sha256) {
        return false;
    }
    remove_old_copies(dst);
    match replace_file_inner(src, dst, Some(&asset.sha256)) {
        Ok(old) => {
            if let Some(old) = old {
                if std::fs::remove_file(&old).is_err() {
                    delete_at_reboot(&old);
                }
            }
            true
        }
        Err(_) => false,
    }
}

#[cfg(windows)]
fn delete_at_reboot(p: &Path) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
    }
    const MOVEFILE_DELAY_UNTIL_REBOOT: u32 = 0x4;
    let w: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: `w` is a NUL-terminated wide string that outlives the call; a null target means delete.
    unsafe {
        MoveFileExW(w.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT);
    }
}

#[cfg(not(windows))]
fn delete_at_reboot(_: &Path) {}

fn install(how: &Install, staged: &Path, rel: &Release, signed: Option<&SignedManifest>) -> Result<(), String> {
    if matches!(how, Install::Manual) {
        return Err("This copy of TermAI can't update itself.".into());
    }
    let a = how.asset_key().and_then(|k| rel.assets.get(k)).ok_or("The release has no file for this install.")?;
    let expected_sha = a.sha256.trim().to_ascii_lowercase();
    match how {
        Install::Manual => unreachable!(),
        Install::Binary(dst) | Install::AppImage(dst) => match replace_file_inner(staged, dst, Some(&expected_sha)) {
            Ok(_) => {
                after_windows_update(&rel.version);
                Ok(())
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::InvalidData | std::io::ErrorKind::InvalidInput) => {
                Err("The downloaded update changed since it was checked, so it wasn't installed. Download it again.".into())
            }
            // Admin rights only help when the folder itself is closed to this user, not when a
            // file in it is busy.
            Err(_) if !dst.parent().is_none_or(dir_writable) => {
                verify_staged(staged, a)?;
                elevated_replace(staged, dst, signed).inspect(|_| after_windows_update(&rel.version))
            }
            Err(e) => Err(format!("Can't replace {}: {e}", dst.display())),
        },
        Install::Package(pm, _) => {
            // Checked again right before use, as the file goes to the package manager as root.
            verify_staged(staged, a)?;
            install_package(*pm, staged, rel.rebuild())
        }
    }
}

/// Runs this program elevated to do the swap (`--apply-update`), one UAC prompt.
#[cfg(windows)]
fn elevated_replace(src: &Path, dst: &Path, signed: Option<&SignedManifest>) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (manifest, signature) = signed.ok_or("The signed update manifest is missing. Check for updates again.")?;
    let dir = prepare_stage_dir()?;
    let manifest_path = part_path(&dir, "latest.json");
    let sig_path = part_path(&dir, "latest.json.sig");
    let write_new = |p: &Path, bytes: &[u8]| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(p)?;
        f.write_all(bytes)?;
        f.sync_all()
    };
    write_new(&manifest_path, manifest).map_err(|e| format!("Can't stage the update manifest: {e}"))?;
    if let Err(e) = write_new(&sig_path, signature.as_bytes()) {
        let _ = std::fs::remove_file(&manifest_path);
        return Err(format!("Can't stage the update signature: {e}"));
    }
    let q = |p: &Path| p.display().to_string().replace('\'', "''");
    // Start-Process joins the arguments with spaces, so each one is quoted.
    let script = format!(
        "$p = Start-Process -FilePath '{}' -ArgumentList @('--apply-update','\"{}\"','\"{}\"','\"{}\"','\"{}\"') -Verb RunAs -Wait -PassThru; exit $p.ExitCode",
        q(&exe),
        q(src),
        q(dst),
        q(&manifest_path),
        q(&sig_path),
    );
    let st = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(0x0800_0000)
        .status();
    let _ = std::fs::remove_file(&manifest_path);
    let _ = std::fs::remove_file(&sig_path);
    let st = st.map_err(|e| format!("Can't ask for administrator rights: {e}"))?;
    if st.success() {
        Ok(())
    } else {
        Err(format!("{} needs administrator rights to update, and they weren't given.", dst.parent().unwrap_or(dst).display()))
    }
}

#[cfg(not(windows))]
fn elevated_replace(src: &Path, dst: &Path, _signed: Option<&SignedManifest>) -> Result<(), String> {
    if !on_path("pkexec") {
        return Err(format!("{} isn't writable and pkexec isn't installed.", dst.parent().unwrap_or(dst).display()));
    }
    let out = std::process::Command::new("pkexec")
        .arg("install")
        .args(["-m", "755"])
        .arg(src)
        .arg(dst)
        .output()
        .map_err(|e| format!("Can't run pkexec: {e}"))?;
    pkexec_result(out)
}

#[cfg(not(windows))]
fn pkexec_result(out: std::process::Output) -> Result<(), String> {
    match out.status.code() {
        Some(0) => Ok(()),
        Some(126) | Some(127) => Err("The update needs your password; it was cancelled.".into()),
        _ => {
            let err = String::from_utf8_lossy(&out.stderr);
            let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it failed").trim();
            Err(format!("The package manager stopped: {last}"))
        }
    }
}

#[cfg(windows)]
fn install_package(_: Pm, _: &Path, _: bool) -> Result<(), String> {
    Err("Packages are for Linux.".into())
}

#[cfg(not(windows))]
fn install_package(pm: Pm, file: &Path, rebuild: bool) -> Result<(), String> {
    if !on_path("pkexec") {
        return Err("pkexec isn't installed, so the package can't be installed from here.".into());
    }
    let args: &[&str] = match pm {
        // pkexec clears the environment; apt must not stop at a debconf question.
        Pm::Apt => &["env", "DEBIAN_FRONTEND=noninteractive", "apt-get", "install", "-y", "--reinstall", "--allow-downgrades"],
        Pm::Dnf if rebuild => &["dnf", "reinstall", "-y"],
        Pm::Dnf => &["dnf", "install", "-y"],
        Pm::Zypper => &["zypper", "--non-interactive", "install", "--allow-unsigned-rpm", "--force"],
        Pm::Rpm => &["rpm", "-U", "--replacepkgs"],
        Pm::Pacman => &["pacman", "-U", "--noconfirm"],
    };
    let out = std::process::Command::new("pkexec").args(args).arg(file).stdin(std::process::Stdio::null()).output().map_err(|e| format!("Can't run pkexec: {e}"))?;
    pkexec_result(out)
}

/// Keeps the version in Windows' installed-apps list right (install.ps1 registers TermAI there).
fn after_windows_update(version: &str) {
    #[cfg(all(windows, not(test)))]
    {
        use std::os::windows::process::CommandExt;
        const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\TermAI";
        let run = |args: &[&str]| std::process::Command::new("reg").args(args).creation_flags(0x0800_0000).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
        if run(&["query", KEY]) {
            run(&["add", KEY, "/v", "DisplayVersion", "/d", version, "/f"]);
        }
    }
    #[cfg(not(all(windows, not(test))))]
    let _ = version;
}

/// Starts the (new) program again after an update.
pub fn relaunch(how: &Install) {
    let Some(p) = how.path() else { return };
    let mut cmd = std::process::Command::new(p);
    // An AppImage's runtime sets these again for the new one.
    cmd.env_remove("APPIMAGE").env_remove("APPDIR").env_remove("ARGV0").env_remove("OWD");
    let _ = cmd.spawn();
}

/// At start, before anything else: the elevated `--apply-update <src> <dst> <manifest> <sig>`
/// helper (returns its exit code), and removing what the last update left behind.
pub fn startup() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--apply-update") {
        if args.len() == 6 {
            let unq = |s: &str| PathBuf::from(s.trim_matches('"'));
            return Some(if apply_update(&unq(&args[2]), &unq(&args[3]), &unq(&args[4]), &unq(&args[5])) { 0 } else { 1 });
        }
        return Some(1);
    }
    if let Ok(exe) = std::env::current_exe() {
        remove_old_copies(&exe.canonicalize().unwrap_or(exe));
    }
    // Old downloads (an hour, so another running copy's download is left alone).
    if let Ok(rd) = std::fs::read_dir(stage_dir()) {
        for e in rd.flatten() {
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d > Duration::from_secs(3600));
            if old {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    None
}

// =====================================================================
// The updater the app holds
// =====================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    No,
    Checking,
    Downloading,
    Installing,
}

/// What the status light shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    /// Not checked yet, or checks are off.
    Off,
    Busy,
    UpToDate,
    Available,
    Ready,
    Failed,
}

enum Msg {
    Detected(Install),
    Checked(Result<(Release, SignedManifest), String>),
    Downloaded(Result<PathBuf, String>),
    Installed(Result<(), String>),
}

pub struct Updater {
    ctx: egui::Context,
    enabled: bool,
    source: Source,
    tx: mpsc::Sender<Msg>,
    rx: mpsc::Receiver<Msg>,
    pub install: Option<Install>,
    pub busy: Busy,
    /// The newest release when it is newer than this one.
    pub release: Option<Release>,
    signed_manifest: Option<SignedManifest>,
    /// The verified download, ready to install.
    pub staged: Option<PathBuf>,
    pub error: Option<String>,
    /// The person asked (Check now, Download): report the outcome.
    pub asked: bool,
    /// Unix time of the last successful check.
    pub checked_at: Option<u64>,
    /// egui time of the last check started.
    last_try: Option<f64>,
    pub progress: Arc<Progress>,
    /// "Later": the chip stays hidden until then (egui time).
    pub snoozed_until: Option<f64>,
    /// Restart once the window has closed.
    pub relaunch: bool,
    /// Install as soon as the download is done, then restart.
    pub install_when_ready: bool,
    quit_failure_path: Option<PathBuf>,
}

impl Updater {
    pub fn new(ctx: &egui::Context, enabled: bool) -> Self {
        let enabled = enabled && !crate::policy::get().disable_updates;
        let mut u = Self::with(ctx, enabled, Source::default());
        // "Install when TermAI closes" failed last time.
        if let Some(p) = u.quit_failure_path.as_deref() {
            if let Ok(e) = std::fs::read_to_string(p) {
                let _ = std::fs::remove_file(p);
                u.error = Some(e);
            }
        }
        if enabled {
            let tx = u.tx.clone();
            let c = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Msg::Detected(Install::detect()));
                c.request_repaint();
            });
        }
        u
    }

    fn with(ctx: &egui::Context, enabled: bool, source: Source) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            ctx: ctx.clone(),
            enabled,
            source,
            tx,
            rx,
            install: None,
            busy: Busy::No,
            release: None,
            signed_manifest: None,
            staged: None,
            error: None,
            asked: false,
            checked_at: None,
            last_try: None,
            progress: Default::default(),
            snoozed_until: None,
            relaunch: false,
            install_when_ready: false,
            quit_failure_path: quit_failure_file(),
        }
    }

    pub fn light(&self) -> Light {
        match self.busy {
            Busy::No => {}
            _ => return Light::Busy,
        }
        if self.error.is_some() {
            Light::Failed
        } else if self.release.is_some() && self.staged.is_some() {
            Light::Ready
        } else if self.release.is_some() {
            Light::Available
        } else if self.checked_at.is_some() {
            Light::UpToDate
        } else {
            Light::Off
        }
    }

    pub fn can_install(&self) -> bool {
        self.install.as_ref().is_some_and(Install::can_install)
    }

    /// The manifest file for this install, if the release has one.
    pub fn asset(&self) -> Option<&Asset> {
        let key = self.install.as_ref()?.asset_key()?;
        self.release.as_ref()?.assets.get(key)
    }

    /// Download progress 0..1 and (bytes so far, total).
    pub fn fraction(&self) -> (f32, u64, u64) {
        let got = self.progress.got.load(Ordering::Relaxed);
        let total = self.progress.total.load(Ordering::Relaxed);
        (if total > 0 { (got as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 }, got, total)
    }

    /// Each frame: takes in results and starts automatic checks and downloads.
    /// Returns a message to show as a toast.
    pub fn tick(&mut self, now: f64, auto_check: bool, auto_download: bool, skipped: &str) -> Option<(bool, String)> {
        let mut note = None;
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Detected(i) => self.install = Some(i),
                Msg::Checked(r) => {
                    self.busy = Busy::No;
                    match r {
                        Ok((rel, signed)) => {
                            self.error = None;
                            self.checked_at = Some(crate::vault::now_secs());
                            let fresh = newer(&rel.version, rel.build, VERSION, build());
                            if !fresh {
                                self.release = None;
                                self.signed_manifest = None;
                                self.staged = None;
                                if self.asked {
                                    note = Some((true, format!("TermAI {VERSION} is the newest version.")));
                                }
                            } else {
                                if self.release.as_ref().map(Release::key) != Some(rel.key()) {
                                    self.staged = None;
                                }
                                if self.asked && rel.key() == skipped {
                                    note = Some((true, format!("TermAI {} is available (skipped).", rel.version)));
                                }
                                self.release = Some(rel);
                                self.signed_manifest = Some(signed);
                            }
                        }
                        Err(e) => {
                            // A failed background check stays quiet in the title bar; Settings shows it.
                            if self.asked {
                                note = Some((false, e.clone()));
                            }
                            // With a release already known, an earlier download / install error
                            // stays (it also keeps the automatic download from retrying).
                            if self.release.is_none() {
                                self.error = Some(e);
                            }
                        }
                    }
                    self.asked = false;
                }
                Msg::Downloaded(r) => {
                    self.busy = Busy::No;
                    match r {
                        Ok(p) => {
                            self.staged = Some(p);
                            self.error = None;
                        }
                        // Cancelled.
                        Err(e) if e.is_empty() => self.install_when_ready = false,
                        Err(e) => {
                            self.install_when_ready = false;
                            self.error = Some(e);
                        }
                    }
                    self.asked = false;
                }
                Msg::Installed(r) => {
                    self.busy = Busy::No;
                    match r {
                        Ok(()) => {
                            self.relaunch = true;
                            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
            }
        }
        if !self.enabled || self.install.is_none() {
            return note;
        }
        if self.busy == Busy::No && auto_check {
            let due = match self.last_try {
                None => now >= FIRST_CHECK_AFTER,
                Some(t) => now - t >= CHECK_EVERY,
            };
            if due {
                self.check(now, false);
            }
        }
        if self.busy == Busy::No && self.staged.is_none() && self.error.is_none() && self.can_install() {
            let want = self.install_when_ready || (auto_download && self.release.as_ref().is_some_and(|r| r.key() != skipped));
            if want && self.asset().is_some() {
                self.download(false);
            }
        }
        if self.busy == Busy::No && self.install_when_ready && self.staged.is_some() {
            self.install_when_ready = false;
            self.install_now();
        }
        if self.busy != Busy::No {
            self.ctx.request_repaint_after(Duration::from_millis(250));
        } else if let Some(t) = self.last_try {
            self.ctx.request_repaint_after(Duration::from_secs_f64((t + CHECK_EVERY - now).max(1.0)));
        } else {
            self.ctx.request_repaint_after(Duration::from_secs_f64((FIRST_CHECK_AFTER - now).max(0.2)));
        }
        note
    }

    pub fn check(&mut self, now: f64, asked: bool) {
        if !self.enabled || self.busy != Busy::No {
            return;
        }
        self.busy = Busy::Checking;
        self.asked = asked;
        self.last_try = Some(now);
        if asked {
            self.error = None;
        }
        let tx = self.tx.clone();
        let c = self.ctx.clone();
        let src = self.source.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Checked(fetch_latest_signed(&src)));
            c.request_repaint();
        });
    }

    pub fn download(&mut self, asked: bool) {
        if !self.enabled || self.busy != Busy::No {
            return;
        }
        let Some(a) = self.asset().cloned() else {
            self.error = Some("This release has no file for this kind of install.".into());
            return;
        };
        self.busy = Busy::Downloading;
        self.asked = asked;
        self.error = None;
        self.progress = Arc::new(Progress { total: AtomicU64::new(a.size), ..Default::default() });
        let prog = self.progress.clone();
        let tx = self.tx.clone();
        let c = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Downloaded(download(&a, &prog, &c)));
            c.request_repaint();
        });
    }

    pub fn cancel(&mut self) {
        self.progress.cancel.store(true, Ordering::Relaxed);
        self.install_when_ready = false;
    }

    /// Restart & update: downloads first when needed, then installs and restarts.
    pub fn update_now(&mut self) {
        if self.staged.is_some() {
            self.install_now();
        } else {
            self.install_when_ready = true;
            self.error = None;
            self.download(true);
        }
    }

    fn install_now(&mut self) {
        let (Some(how), Some(staged), Some(rel)) = (self.install.clone(), self.staged.clone(), self.release.clone()) else { return };
        if self.busy != Busy::No {
            return;
        }
        // The file may have gone (temp cleaned): download it again.
        if !staged.is_file() {
            self.staged = None;
            self.update_now();
            return;
        }
        self.busy = Busy::Installing;
        self.error = None;
        let signed = self.signed_manifest.clone();
        let tx = self.tx.clone();
        let c = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Installed(install(&how, &staged, &rel, signed.as_ref())));
            c.request_repaint();
        });
    }

    /// While quitting with "Install when TermAI closes": replaces the program file now while
    /// verifying its SHA-256 on the bytes being copied (no package manager, no prompt) so the
    /// next start runs the new version.
    pub fn install_on_quit(&mut self) {
        let (Some(how), Some(staged), Some(rel)) = (self.install.as_ref(), self.staged.as_ref(), self.release.as_ref()) else { return };
        if self.relaunch || !how.self_replace() || self.busy != Busy::No || !staged.is_file() {
            return;
        }
        let fail_path = self.quit_failure_path.clone();
        let write_fail = |msg: String| {
            if let Some(p) = &fail_path {
                let _ = p.parent().map(std::fs::create_dir_all);
                let _ = std::fs::write(p, msg);
            }
        };
        let Some(a) = how.asset_key().and_then(|k| rel.assets.get(k)) else {
            let _ = std::fs::remove_file(staged);
            let msg = format!("TermAI {} wasn't installed on close: the release has no file for this install.", rel.version);
            self.staged = None;
            write_fail(msg);
            return;
        };
        let Some(dst) = how.path() else { return };
        match replace_file_inner(staged, dst, Some(&a.sha256)) {
            Ok(_) => after_windows_update(&rel.version),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::InvalidData | std::io::ErrorKind::InvalidInput) => {
                let _ = std::fs::remove_file(staged);
                let msg = format!(
                    "TermAI {} wasn't installed on close: The downloaded update changed since it was checked, so it wasn't installed. Download it again.",
                    rel.version
                );
                self.staged = None;
                write_fail(msg);
            }
            // Shown on the next start.
            Err(e) => write_fail(format!("TermAI {} wasn't installed on close: {e}", rel.version)),
        }
    }

    pub fn snooze(&mut self, now: f64) {
        self.snoozed_until = Some(now + SNOOZE);
    }

    pub fn snoozed(&self, now: f64) -> bool {
        self.snoozed_until.is_some_and(|t| now < t)
    }

    /// Sample states for `--demo update-*` screenshots.
    pub fn demo(&mut self, state: &str) {
        self.install = Some(Install::Binary(PathBuf::from(if cfg!(windows) { r"C:\Users\you\AppData\Local\Programs\TermAI\termai.exe" } else { "/home/you/.local/bin/termai" })));
        let mut assets = HashMap::new();
        for k in ["windows-x86_64-exe", "windows-aarch64-exe", "linux-x86_64-bin"] {
            assets.insert(k.to_string(), Asset { name: "termai".into(), url: String::new(), sha256: String::new(), size: 18_400_000 });
        }
        self.release = Some(Release {
            version: "1.2.0".into(),
            build: build() + 1,
            date: "2026-12-20".into(),
            notes: "### Major Feature\n\n- Built-in updates: TermAI checks for new versions and installs them with one click.\n\n### Bug Fixes\n\n- The SFTP editor keeps the cursor where it was after saving.\n- Reconnecting after sleep no longer opens a second tab.".into(),
            url: RELEASES_URL.into(),
            assets,
        });
        self.checked_at = Some(crate::vault::now_secs() - 120);
        self.enabled = false;
        match state {
            "update-downloading" => {
                self.busy = Busy::Downloading;
                self.progress.total.store(18_400_000, Ordering::Relaxed);
                self.progress.got.store(7_900_000, Ordering::Relaxed);
            }
            "update-ready" => self.staged = Some(PathBuf::from("termai")),
            "update-failed" => self.error = Some("The download is damaged (its SHA-256 doesn't match). Try again.".into()),
            "update-none" => self.release = None,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("1.2.0", 0, "1.1.9", 0));
        assert!(newer("2.0.0", 1, "1.10.3", 50));
        assert!(!newer("1.1.0", 0, "1.1.0", 0));
        assert!(!newer("1.0.9", 99, "1.1.0", 1));
        // A rebuilt release (same version, later build).
        assert!(newer("1.1.0", 42, "1.1.0", 41));
        assert!(!newer("1.1.0", 41, "1.1.0", 41));
        // A source build never takes a rebuild of its own version.
        assert!(!newer("1.1.0", 42, "1.1.0", 0));
        assert!(newer("v1.10.0", 0, "1.9.0", 0));
        assert!(!newer("garbage", 0, "1.0.0", 0));
    }

    // Made with: openssl genpkey -algorithm ed25519; openssl pkeyutl -sign -rawin.
    const TEST_PUB: &str = "E2UhdUaDqfbGAYpCCnaYmWLaQmC9yR2TuzwmFSfZ2P4=";
    const TEST_SIG: &str = "ea5rSWA4gDDmPMhHrBtBL/31aZnZroxByXkqrHih/g1HD32lginshwVirnrP8+WVriObbWpm/6mf86nfHsxMCA==";

    #[test]
    fn signatures() {
        let r = verify(br#"{"version":"9.9.9"}"#, TEST_SIG, TEST_PUB).unwrap();
        assert_eq!(r.version, "9.9.9");
        assert!(verify(br#"{"version":"9.9.8"}"#, TEST_SIG, TEST_PUB).is_err());
        assert!(verify(br#"{"version":"9.9.9"}"#, TEST_SIG, PUBLIC_KEY).is_err());
        assert!(verify(br#"{"version":"9.9.9"}"#, "nope", TEST_PUB).is_err());
        assert_eq!(data_encoding::BASE64.decode(PUBLIC_KEY.as_bytes()).unwrap().len(), 32);
    }

    #[test]
    fn notes() {
        let r = Release {
            version: "1.2.0".into(),
            build: 0,
            date: String::new(),
            notes: "### Major Feature\n\n- One **bold** thing\n  that wraps\n\n### Minor Feature\n\n### Bug Fixes\n\n- `x` fixed\n".into(),
            url: String::new(),
            assets: HashMap::new(),
        };
        assert_eq!(
            r.note_lines(),
            vec![(true, "Major Feature".into()), (false, "One bold thing that wraps".into()), (true, "Bug Fixes".into()), (false, "x fixed".into())]
        );
    }

    /// A tiny HTTP server for the files in `files`; returns its address.
    fn serve(files: HashMap<String, Vec<u8>>) -> String {
        use std::io::BufRead;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut rd = std::io::BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                rd.read_line(&mut line).unwrap();
                loop {
                    let mut h = String::new();
                    if rd.read_line(&mut h).unwrap_or(0) <= 2 {
                        break;
                    }
                }
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                let mut w = s;
                match files.get(&path) {
                    Some(b) => {
                        let _ = write!(w, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len());
                        let _ = w.write_all(b);
                    }
                    None => {
                        let _ = write!(w, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                }
            }
        });
        addr
    }

    /// Runs `u` until `done` or 20 s.
    fn run(u: &mut Updater, done: impl Fn(&Updater) -> bool) {
        let t = std::time::Instant::now();
        while !done(u) && t.elapsed() < Duration::from_secs(20) {
            u.tick(1e9, false, true, "");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The whole round: signed manifest, background download, hash check, install, restart.
    #[test]
    fn updates_end_to_end() {
        use ring::signature::KeyPair;
        let rng = ring::rand::SystemRandom::new();
        let doc = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let kp = ring::signature::Ed25519KeyPair::from_pkcs8(doc.as_ref()).unwrap();
        let key = data_encoding::BASE64.encode(kp.public_key().as_ref());
        let program = b"the new program".to_vec();
        let sha = data_encoding::HEXLOWER.encode(ring::digest::digest(&ring::digest::SHA256, &program).as_ref());
        let pid = std::process::id();
        let mut files = HashMap::new();
        files.insert(format!("/termai-e2e-{pid}"), program.clone());
        files.insert(format!("/bad-{pid}"), b"tampered".to_vec());
        // The program files on one server, the manifests (pointing at it) on another.
        let base = serve(files.clone());
        let manifest = |file: &str| {
            let asset = format!(r#"{{"name":"{file}","url":"{base}/{file}","sha256":"{sha}","size":{}}}"#, program.len());
            format!(r#"{{"version":"99.0.0","build":7,"notes":"- New","assets":{{"windows-x86_64-exe":{asset},"windows-aarch64-exe":{asset},"linux-x86_64-bin":{asset}}}}}"#)
        };
        for (name, file) in [("good", format!("termai-e2e-{pid}")), ("bad", format!("bad-{pid}"))] {
            let m = manifest(&file);
            files.insert(format!("/{name}.json.sig"), data_encoding::BASE64.encode(kp.sign(m.as_bytes()).as_ref()).into_bytes());
            files.insert(format!("/{name}.json"), m.into_bytes());
        }
        files.insert("/forged.json".into(), manifest(&format!("termai-e2e-{pid}")).replace("99.0.0", "99.0.1").into_bytes());
        files.insert("/forged.json.sig".into(), files["/good.json.sig"].clone());
        let base = serve(files);

        let dir = std::env::temp_dir().join(format!("termai-e2e-{pid}"));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join(if cfg!(windows) { "termai.exe" } else { "termai" });
        std::fs::write(&exe, b"the old program").unwrap();
        let ctx = egui::Context::default();
        let mk = |name: &str| {
            let mut u = Updater::with(&ctx, true, Source { manifest: format!("{base}/{name}.json"), key: key.clone() });
            u.install = Some(Install::Binary(exe.clone()));
            u
        };

        // A good release: found, downloaded in the background, installed, restart asked for.
        let mut u = mk("good");
        u.check(0.0, true);
        run(&mut u, |u| u.staged.is_some() || u.error.is_some());
        assert_eq!(u.error, None);
        assert_eq!(u.light(), Light::Ready);
        assert_eq!(u.release.as_ref().unwrap().version, "99.0.0");
        u.update_now();
        run(&mut u, |u| u.relaunch || u.error.is_some());
        assert_eq!(u.error, None);
        assert!(u.relaunch);
        assert_eq!(std::fs::read(&exe).unwrap(), program);

        // A file that doesn't match the manifest's SHA-256 is refused.
        let mut u = mk("bad");
        u.check(0.0, true);
        run(&mut u, |u| u.error.is_some() || u.staged.is_some());
        assert!(u.staged.is_none());
        assert!(u.error.as_deref().unwrap_or("").contains("SHA-256"), "{:?}", u.error);

        // A manifest changed after signing is refused.
        let mut u = mk("forged");
        u.check(0.0, true);
        run(&mut u, |u| u.busy == Busy::No && u.checked_at.is_none() && u.error.is_some());
        assert!(u.release.is_none());
        assert!(u.error.as_deref().unwrap_or("").contains("signature"), "{:?}", u.error);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn replaces_a_file() {
        let d = std::env::temp_dir().join(format!("termai-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (src, dst) = (d.join("new"), d.join("termai.exe"));
        std::fs::write(&src, b"new").unwrap();
        std::fs::write(&dst, b"old").unwrap();
        replace_file(&src, &dst).unwrap();
        assert_eq!(std::fs::read(&dst).unwrap(), b"new");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn apply_update_verifies_manifest_target_and_sha256() {
        use ring::signature::KeyPair;
        let rng = ring::rand::SystemRandom::new();
        let doc = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let kp = ring::signature::Ed25519KeyPair::from_pkcs8(doc.as_ref()).unwrap();
        let pub_b64 = data_encoding::BASE64.encode(kp.public_key().as_ref());

        let other_doc = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let other_kp = ring::signature::Ed25519KeyPair::from_pkcs8(other_doc.as_ref()).unwrap();

        let d = std::env::temp_dir().join(format!("termai-apply-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let src = d.join("staged.bin");
        let exe = d.join("termai.exe");
        let other = d.join("other.exe");
        let manifest_path = d.join("latest.json");
        let sig_path = d.join("latest.json.sig");

        let payload = b"verified-update-payload";
        let sha = data_encoding::HEXLOWER.encode(ring::digest::digest(&ring::digest::SHA256, payload).as_ref());
        let mk_manifest = |ver: &str, bld: u64, digest: &str| {
            let asset = format!(r#"{{"name":"termai.exe","url":"https://example.com/termai","sha256":"{digest}","size":{}}}"#, payload.len());
            format!(r#"{{"version":"{ver}","build":{bld},"assets":{{"windows-x86_64-exe":{asset},"windows-aarch64-exe":{asset},"linux-x86_64-bin":{asset}}}}}"#)
        };
        let sign = |keypair: &ring::signature::Ed25519KeyPair, body: &str| data_encoding::BASE64.encode(keypair.sign(body.as_bytes()).as_ref());

        let good_manifest = mk_manifest("2.0.0", 10, &sha);
        let good_sig = sign(&kp, &good_manifest);
        std::fs::write(&src, payload).unwrap();
        std::fs::write(&exe, b"original-exe").unwrap();
        std::fs::write(&other, b"innocent-file").unwrap();
        std::fs::write(&manifest_path, &good_manifest).unwrap();
        std::fs::write(&sig_path, &good_sig).unwrap();

        let policy = ApplyPolicy { current_exe: &exe, public_key: &pub_b64, cur_version: "1.4.0", cur_build: 5 };

        // Refuses overwriting a file other than the running executable.
        assert!(!apply_update_for(&src, &other, &manifest_path, &sig_path, &policy));
        assert_eq!(std::fs::read(&other).unwrap(), b"innocent-file");

        // Refuses forged signature or manifest signed by an untrusted key.
        std::fs::write(&sig_path, "not-a-valid-signature").unwrap();
        assert!(!apply_update_for(&src, &exe, &manifest_path, &sig_path, &policy));
        std::fs::write(&sig_path, sign(&other_kp, &good_manifest)).unwrap();
        assert!(!apply_update_for(&src, &exe, &manifest_path, &sig_path, &policy));
        assert_eq!(std::fs::read(&exe).unwrap(), b"original-exe");

        // Refuses a validly signed downgrade or same-build manifest.
        let old_manifest = mk_manifest("1.0.0", 99, &sha);
        std::fs::write(&manifest_path, &old_manifest).unwrap();
        std::fs::write(&sig_path, sign(&kp, &old_manifest)).unwrap();
        assert!(!apply_update_for(&src, &exe, &manifest_path, &sig_path, &policy));
        let same_manifest = mk_manifest("1.4.0", 5, &sha);
        std::fs::write(&manifest_path, &same_manifest).unwrap();
        std::fs::write(&sig_path, sign(&kp, &same_manifest)).unwrap();
        assert!(!apply_update_for(&src, &exe, &manifest_path, &sig_path, &policy));
        assert_eq!(std::fs::read(&exe).unwrap(), b"original-exe");

        // Refuses tampered staged binary that doesn't match the signed manifest's SHA-256.
        std::fs::write(&manifest_path, &good_manifest).unwrap();
        std::fs::write(&sig_path, &good_sig).unwrap();
        std::fs::write(&src, b"tampered-payload").unwrap();
        assert!(!apply_update_for(&src, &exe, &manifest_path, &sig_path, &policy));
        assert_eq!(std::fs::read(&exe).unwrap(), b"original-exe");

        // Succeeds when dst is current_exe, manifest is validly signed & newer, and src matches.
        std::fs::write(&src, payload).unwrap();
        assert!(apply_update_for(&src, &exe, &manifest_path, &sig_path, &policy));
        assert_eq!(std::fs::read(&exe).unwrap(), payload);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn install_verifies_hash_while_copying() {
        let d = std::env::temp_dir().join(format!("termai-install-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("termai.exe");
        let staged = d.join("staged.exe");
        let good = b"good-interactive-release";
        let sha = data_encoding::HEXLOWER.encode(ring::digest::digest(&ring::digest::SHA256, good).as_ref());
        std::fs::write(&exe, b"old-exe").unwrap();
        std::fs::write(&staged, b"tampered-release").unwrap();

        let how = Install::Binary(exe.clone());
        let mut assets = HashMap::new();
        if let Some(k) = how.asset_key() {
            assets.insert(k.to_string(), Asset { name: "staged.exe".into(), url: String::new(), sha256: sha, size: good.len() as u64 });
        }
        let rel = Release { version: "99.0.0".into(), build: 1, date: String::new(), notes: String::new(), url: String::new(), assets };

        let err = install(&how, &staged, &rel, None).unwrap_err();
        assert!(err.contains("changed since it was checked"), "{err}");
        assert_eq!(std::fs::read(&exe).unwrap(), b"old-exe");

        std::fs::write(&staged, good).unwrap();
        install(&how, &staged, &rel, None).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), good);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn install_on_quit_refuses_tampered_staged_file() {
        let d = std::env::temp_dir().join(format!("termai-quit-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("termai.exe");
        let staged = d.join("staged.exe");
        let fail_file = d.join("update-failed.txt");
        let good = b"good-release";
        let sha = data_encoding::HEXLOWER.encode(ring::digest::digest(&ring::digest::SHA256, good).as_ref());
        std::fs::write(&exe, b"old-exe").unwrap();
        std::fs::write(&staged, b"tampered-release").unwrap();

        let how = Install::Binary(exe.clone());
        let mut assets = HashMap::new();
        if let Some(k) = how.asset_key() {
            assets.insert(k.to_string(), Asset { name: "staged.exe".into(), url: String::new(), sha256: sha.clone(), size: good.len() as u64 });
        }
        let ctx = egui::Context::default();
        let mut u = Updater::with(&ctx, false, Source::default());
        u.quit_failure_path = Some(fail_file.clone());
        u.install = Some(how);
        u.staged = Some(staged.clone());
        u.release = Some(Release { version: "99.0.0".into(), build: 1, date: String::new(), notes: String::new(), url: String::new(), assets });

        // Tampered file is refused and removed; exe is untouched and failure is recorded locally.
        u.install_on_quit();
        assert_eq!(std::fs::read(&exe).unwrap(), b"old-exe");
        assert!(!staged.exists());
        assert!(u.staged.is_none());
        let recorded = std::fs::read_to_string(&fail_file).unwrap();
        assert!(recorded.contains("changed since it was checked"), "{recorded}");

        // Valid staged file installs cleanly on quit.
        std::fs::write(&staged, good).unwrap();
        u.staged = Some(staged.clone());
        u.install_on_quit();
        assert_eq!(std::fs::read(&exe).unwrap(), good);

        let _ = std::fs::remove_dir_all(&d);
    }
}
