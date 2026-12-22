//! What the command line asks for besides the window: `ssh://` links (the protocol
//! handler) and `--purge-data` (the uninstaller).

use std::path::{Path, PathBuf};

use crate::vault::Host;

/// A parsed `ssh://[user@]host[:port][/]` link.
#[derive(Clone, Debug, PartialEq)]
pub struct SshUrl {
    pub user: Option<String>,
    /// A host name, IPv4 address or IPv6 address (without brackets).
    pub host: String,
    pub port: u16,
}

/// Whether a command-line argument is a link (`ssh:…`, `ssh://…` or any other
/// `scheme://…`) rather than an option or a path. Only the start counts, so an option
/// value that merely mentions a URL isn't one, and a scheme needs two or more characters
/// so a drive path (`C:\…`, `C:/…`) isn't one either.
pub fn is_link(arg: &str) -> bool {
    let Some((scheme, rest)) = arg.split_once(':') else { return false };
    let b = scheme.as_bytes();
    let scheme_ok = b.len() >= 2 && b[0].is_ascii_alphabetic() && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'.' | b'-'));
    scheme_ok && (scheme.eq_ignore_ascii_case("ssh") || rest.starts_with("//"))
}

/// Whether this launch is the protocol handler opening a link (`termai.exe "%1"`). The
/// handler always puts the link first; anything after it is refused by `parse_args`.
pub fn is_link_launch(argv: &[String]) -> bool {
    argv.first().is_some_and(|a| is_link(a))
}

/// The `--cwd` value as given. Explorer passes a drive root as `"C:\"`, which Windows
/// argument splitting turns into `C:"` (the `\"` is an escaped quote): the stray quote is
/// dropped and a bare drive (`C:`) means its root.
pub fn cwd_arg(arg: &str) -> PathBuf {
    let s = arg.strip_suffix('"').unwrap_or(arg);
    let b = s.as_bytes();
    if b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        return PathBuf::from(format!("{s}\\"));
    }
    PathBuf::from(s)
}

/// Parses an `ssh://` link. Links come from web pages through the protocol handler, so
/// anything unusual is refused: no passwords or parameters, no paths, no option-like
/// names, only host-name characters.
pub fn parse_ssh_url(s: &str) -> Result<SshUrl, String> {
    if s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("The link contains spaces or control characters.".into());
    }
    let rest = match s.get(..6) {
        Some(scheme) if scheme.eq_ignore_ascii_case("ssh://") => &s[6..],
        _ => return Err("Only ssh:// links are supported.".into()),
    };
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    if rest.contains(['/', '?', '#']) {
        return Err("ssh:// links can't have a path, query or fragment.".into());
    }
    let (user, hostport) = match rest.split_once('@') {
        Some((u, h)) => (Some(parse_user(u)?), h),
        None => (None, rest),
    };
    let (host, port) = if let Some(v6) = hostport.strip_prefix('[') {
        let (addr, after) = v6.split_once(']').ok_or("Missing ] after the IPv6 address.")?;
        addr.parse::<std::net::Ipv6Addr>().map_err(|_| format!("“{addr}” isn't an IPv6 address."))?;
        let port = match after {
            "" => None,
            p => Some(p.strip_prefix(':').ok_or("Unexpected text after the IPv6 address.")?),
        };
        (addr.to_string(), port)
    } else {
        let (h, p) = match hostport.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (hostport, None),
        };
        (parse_host(h)?, p)
    };
    let port = match port {
        None | Some("") => 22,
        Some(p) if p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit()) => match p.parse::<u16>() {
            Ok(n) if n > 0 => n,
            _ => return Err(format!("Port {p} is out of range.")),
        },
        Some(p) => return Err(format!("“{p}” isn't a port number.")),
    };
    Ok(SshUrl { user, host, port })
}

fn parse_host(h: &str) -> Result<String, String> {
    let ok = !h.is_empty()
        && h.len() <= 253
        && !h.starts_with(['-', '.'])
        && h.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'));
    if ok {
        Ok(h.to_string())
    } else {
        Err(format!("“{h}” isn't a host name."))
    }
}

/// The percent-decoded user name: letters, digits and `. _ - @ \ $ +` (so `DOMAIN\user`
/// and `user@domain` work when encoded), not starting with `-`.
fn parse_user(u: &str) -> Result<String, String> {
    let bad = || format!("“{u}” isn't a user name.");
    if u.contains([':', ';']) {
        return Err("ssh:// links can't carry a password or parameters.".into());
    }
    let mut bytes = Vec::with_capacity(u.len());
    let mut it = u.bytes();
    while let Some(b) = it.next() {
        if b == b'%' {
            let hex = [it.next().ok_or_else(bad)?, it.next().ok_or_else(bad)?];
            let hex = std::str::from_utf8(&hex).map_err(|_| bad())?;
            bytes.push(u8::from_str_radix(hex, 16).map_err(|_| bad())?);
        } else {
            bytes.push(b);
        }
    }
    let user = String::from_utf8(bytes).map_err(|_| bad())?;
    let ok = !user.is_empty()
        && user.len() <= 256
        && !user.starts_with('-')
        && user.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '@' | '\\' | '$' | '+'));
    if ok {
        Ok(user)
    } else {
        Err(bad())
    }
}

impl SshUrl {
    /// The saved host this link points at: same address and port, and the same user when
    /// the link names one (one with that user is preferred either way).
    pub fn find_in<'a>(&self, hosts: &'a [Host]) -> Option<&'a Host> {
        let same_addr = |h: &&Host| h.port == self.port && h.address.trim().trim_start_matches('[').trim_end_matches(']').eq_ignore_ascii_case(&self.host);
        match &self.user {
            Some(u) => hosts.iter().filter(same_addr).find(|h| h.username.trim() == u),
            None => hosts.iter().find(same_addr),
        }
    }

    /// An unsaved host for the link (like quick connect).
    pub fn to_host(&self) -> Host {
        Host { label: self.host.clone(), address: self.host.clone(), port: self.port, username: self.user.clone().unwrap_or_default(), ..Default::default() }
    }
}

/// `--purge-data`: deletes every TermAI credential in the system keychain, then TermAI's
/// settings, data and cache folders. Running TermAI windows are closed first, or one would
/// save its vault and threads again afterwards.
pub fn purge_data() {
    #[cfg(windows)]
    crate::winplat::close_other_instances(std::time::Duration::from_secs(10));
    let vault: crate::vault::Vault = std::fs::read_to_string(crate::vault::Vault::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    #[allow(unused_mut)]
    let mut accounts = vault.keyring_accounts();
    // Windows can list them all, including the ones remembered for prompts (credentials.rs).
    #[cfg(windows)]
    accounts.extend(crate::winplat::credential_accounts(crate::vault::KEYRING_SERVICE));
    accounts.sort();
    accounts.dedup();
    for a in &accounts {
        let _ = crate::vault::secret_set(a, "");
    }
    remove_dirs(&data_dirs());
}

/// Everywhere TermAI keeps files: the vault's folders, the updater's staging folder and the
/// window state eframe saves.
fn data_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![];
    if let Some(d) = directories::ProjectDirs::from("org", "TermAI", "TermAI") {
        dirs.extend([d.config_dir(), d.data_dir(), d.data_local_dir(), d.cache_dir(), d.preference_dir()].map(Path::to_path_buf));
        dirs.extend(d.runtime_dir().map(Path::to_path_buf));
    }
    dirs.push(crate::update::stage_dir());
    dirs.extend(eframe::storage_dir("TermAI"));
    dirs
}

/// Removes the folders, then their parents that are left empty and named after TermAI.
fn remove_dirs(dirs: &[PathBuf]) {
    for d in dirs {
        let _ = std::fs::remove_dir_all(d);
    }
    for d in dirs {
        let mut p = d.parent();
        while let Some(dir) = p {
            let ours = dir.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("termai"));
            if !ours || std::fs::remove_dir(dir).is_err() {
                break;
            }
            p = dir.parent();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(s: &str) -> (Option<String>, String, u16) {
        let u = parse_ssh_url(s).unwrap_or_else(|e| panic!("{s}: {e}"));
        (u.user, u.host, u.port)
    }

    #[test]
    fn ssh_links_parse() {
        let u = parse_ssh_url("ssh://deploy@web-01.example.org:2222").unwrap();
        assert_eq!(u, SshUrl { user: Some("deploy".into()), host: "web-01.example.org".into(), port: 2222 });
        assert_eq!(ok("SSH://10.0.0.5/"), (None, "10.0.0.5".into(), 22));
        assert_eq!(ok("ssh://host:"), (None, "host".into(), 22));
        let u = parse_ssh_url("ssh://root@[::1]:2200/").unwrap();
        assert_eq!((u.user.as_deref(), u.host.as_str(), u.port), (Some("root"), "::1", 2200));
        assert_eq!(ok("ssh://[fe80::1]"), (None, "fe80::1".into(), 22));
        assert_eq!(parse_ssh_url("ssh://CORP%5Cmatt@h").unwrap().user.as_deref(), Some("CORP\\matt"));
        assert_eq!(parse_ssh_url("ssh://matt%40corp.example@h").unwrap().user.as_deref(), Some("matt@corp.example"));
    }

    #[test]
    fn hostile_links_are_refused() {
        for bad in [
            "http://example.org",
            "termai://ssh/host",
            "ssh:host",
            "ssh://",
            "ssh://-oProxyCommand=calc",
            "ssh://%2DoProxyCommand=calc@host",
            "ssh://user:secret@host",
            "ssh://user;fingerprint=SHA256-abc@host",
            "ssh://host/some/path",
            "ssh://host?x=1",
            "ssh://host#frag",
            "ssh://a@b@host",
            "ssh://host:0",
            "ssh://host:65536",
            "ssh://host:22x",
            "ssh://host\" --purge-data \"",
            "ssh://host\n--purge-data",
            "ssh://ho%20st",
            "ssh://us%20er@host",
            "ssh://u%zz@host",
            "ssh://u%ff@host",
            "ssh://u%@host",
            "ssh://[::1",
            "ssh://[::1]x",
            "ssh://[not-v6]",
            "ssh://.hidden",
            "ssh://h\u{fffd}st",
        ] {
            assert!(parse_ssh_url(bad).is_err(), "{bad:?} was accepted");
        }
        assert!(is_link("ssh://x") && is_link("SSH:x") && is_link("http://x"));
        assert!(!is_link("--cwd") && !is_link(r"C:\Users\matt"));
    }

    #[test]
    fn only_a_leading_link_is_a_link_launch() {
        let argv = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(is_link_launch(&argv(&["ssh://host"])));
        assert!(is_link_launch(&argv(&["ssh://host", "--purge-data"])));
        assert!(is_link_launch(&argv(&["https://example.com"])));
        assert!(!is_link_launch(&argv(&[])));
        assert!(!is_link_launch(&argv(&["--agent-test", "check https://example.com", "--agent-log", "log.txt"])));
        assert!(!is_link_launch(&argv(&["--cwd", "ssh://host"])));
        for path in [r"C:\Users\matt", "C:/Users/matt", "c:", "C:\"", "d:x", r"\\server\share", "check https://x"] {
            assert!(!is_link(path), "{path:?} counted as a link");
        }
        assert!(is_link("SSH:host") && is_link("svn+ssh://host") && !is_link("ssh-host"));
    }

    #[test]
    fn cwd_drive_roots_from_explorer() {
        assert_eq!(cwd_arg("C:\""), PathBuf::from("C:\\"));
        assert_eq!(cwd_arg("d:"), PathBuf::from("d:\\"));
        assert_eq!(cwd_arg("C:\\"), PathBuf::from("C:\\"));
        assert_eq!(cwd_arg(r"C:\Users\matt\My Projects"), PathBuf::from(r"C:\Users\matt\My Projects"));
        assert_eq!(cwd_arg("/home/matt"), PathBuf::from("/home/matt"));
    }

    #[test]
    fn links_find_saved_hosts() {
        let h = |addr: &str, user: &str, port| Host { address: addr.into(), username: user.into(), port, ..Default::default() };
        let hosts = vec![h("web", "deploy", 22), h("web", "root", 22), h("[::1]", "pi", 2200)];
        let find = |s: &str| parse_ssh_url(s).unwrap().find_in(&hosts).map(|h| h.username.clone());
        assert_eq!(find("ssh://root@WEB").as_deref(), Some("root"));
        assert_eq!(find("ssh://web").as_deref(), Some("deploy"));
        assert_eq!(find("ssh://admin@web"), None);
        assert_eq!(find("ssh://web:2222"), None);
        assert_eq!(find("ssh://[::1]:2200").as_deref(), Some("pi"));
        let adhoc = parse_ssh_url("ssh://admin@web:2222").unwrap().to_host();
        assert_eq!((adhoc.address.as_str(), adhoc.username.as_str(), adhoc.port), ("web", "admin", 2222));
    }

    #[test]
    fn purge_removes_only_termai_folders() {
        let root = std::env::temp_dir().join(format!("termai-purge-{}", uuid::Uuid::new_v4()));
        let config = root.join("TermAI").join("TermAI").join("config");
        let stage = root.join("termai").join("update");
        let keep = root.join("Other");
        std::fs::create_dir_all(config.join("threads")).unwrap();
        std::fs::write(config.join("vault.json"), "{}").unwrap();
        std::fs::create_dir_all(&stage).unwrap();
        std::fs::write(stage.join("termai.exe"), b"staged").unwrap();
        std::fs::create_dir_all(&keep).unwrap();
        remove_dirs(&[config, stage]);
        assert!(!root.join("TermAI").exists());
        assert!(!root.join("termai").exists());
        assert!(keep.exists());
        std::fs::remove_dir_all(&root).unwrap();
        assert!(data_dirs().contains(&crate::update::stage_dir()));
    }
}
