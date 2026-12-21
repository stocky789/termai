//! Tidier output for table commands in the blocks view: `docker ps`, `docker images`,
//! `docker compose ps`, other `docker … ls` lists and `kubectl get`. A finished
//! block's text is parsed into columns once; each frame lays it out for the grid's
//! width in the rows the output already takes (term.rs draws it and hides the rows
//! it doesn't need), so long rows no longer wrap into a jumble. "Raw output" on the
//! block shows the program's own text again.

/// The colour role of a piece of text (term.rs maps them onto the theme).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Fg,
    /// Column headings.
    Head,
    Dim,
    Ok,
    Warn,
    Bad,
}

/// One piece of a laid-out line, at a column of the grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Seg {
    pub col: usize,
    pub text: String,
    pub tone: Tone,
    pub bold: bool,
}

/// One line of the laid-out table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TLine {
    pub segs: Vec<Seg>,
    /// A status dot in the first two columns.
    pub dot: Option<Tone>,
    /// The heading row (a hairline goes under it).
    pub head: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// docker / podman ps, docker compose ps: one container per line, status first.
    Containers,
    /// Any other table: its own columns, fitted to the width.
    Generic,
}

/// A parsed table.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    kind: Kind,
    head: Vec<String>,
    rows: Vec<Vec<String>>,
    /// Blank lines before the heading (each one row of the output).
    pub lead: usize,
}

/// Tables longer than this are left as they are.
const MAX_ROWS: usize = 400;
const GAP: usize = 3;

/// Terminal display width of a single Unicode scalar value (0 for control/combining,
/// 2 for CJK / fullwidth / emoji, 1 otherwise).
pub(crate) fn char_width(ch: char) -> usize {
    let cp = ch as u32;
    if cp < 0x20 || (0x7f..=0x9f).contains(&cp) {
        return 0;
    }
    if cp < 0x7f {
        return 1;
    }
    // Combining marks, zero-width controls, and variation selectors.
    if matches!(
        cp,
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200B..=0x200F
            | 0x202A..=0x202E
            | 0x2060..=0x206F
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
            | 0xFEFF
            | 0xE0100..=0xE01EF
    ) {
        return 0;
    }
    // East Asian Wide / Fullwidth and emoji blocks.
    if matches!(
        cp,
        0x1100..=0x115F
            | 0x231A..=0x231B
            | 0x2329..=0x232A
            | 0x23E9..=0x23F3
            | 0x23F8..=0x23FA
            | 0x25FD..=0x25FE
            | 0x2614..=0x2615
            | 0x2648..=0x2653
            | 0x267F
            | 0x2693
            | 0x26A1
            | 0x26AA..=0x26AB
            | 0x26BD..=0x26BE
            | 0x26C4..=0x26C5
            | 0x26CE
            | 0x26D4
            | 0x26EA
            | 0x26F2..=0x26F3
            | 0x26F5
            | 0x26FA
            | 0x26FD
            | 0x2705
            | 0x270A..=0x270B
            | 0x2728
            | 0x274C
            | 0x274E
            | 0x2753..=0x2755
            | 0x2757
            | 0x2795..=0x2797
            | 0x27B0
            | 0x27BF
            | 0x2B1B..=0x2B1C
            | 0x2B50
            | 0x2B55
            | 0x2E80..=0x303E
            | 0x3040..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0xA4CF
            | 0xA960..=0xA97F
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF01..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
            | 0x20000..=0x3FFFD
    ) {
        return 2;
    }
    1
}

/// Terminal display width of `s` in cells.
pub(crate) fn display_width(s: &str) -> usize {
    s.chars().map(char_width).sum()
}

/// Whether a `sudo` flag takes a separate argument in the next word.
fn sudo_flag_takes_value(flag: &str) -> bool {
    if matches!(
        flag,
        "-u" | "--user"
            | "-g" | "--group"
            | "-h" | "--host"
            | "-p" | "--prompt"
            | "-r" | "--role"
            | "-t" | "--type"
            | "-C" | "--close-from"
            | "-D" | "--chdir"
            | "-R" | "--chroot"
            | "-T" | "--command-timeout"
            | "-U" | "--other-user"
    ) {
        return true;
    }
    // Combined short flags like `-Eu` where the final letter takes a value.
    flag.starts_with('-')
        && !flag.starts_with("--")
        && !flag.contains('=')
        && flag.len() > 2
        && flag
            .chars()
            .last()
            .is_some_and(|c| matches!(c, 'u' | 'g' | 'h' | 'p' | 'r' | 't' | 'C' | 'D' | 'R' | 'T' | 'U'))
}

/// The kind of table a command prints, for the commands this knows.
fn recognize(cmd: &str) -> Option<Kind> {
    let cmd = cmd.trim();
    // One plain command: no chains, pipes or redirections.
    if cmd.contains(['|', ';', '&', '>', '<', '`', '$', '\n']) {
        return None;
    }
    let mut w: Vec<&str> = cmd.split_whitespace().collect();
    if w.first() == Some(&"sudo") {
        w.remove(0);
        while let Some(&flag) = w.first() {
            if flag == "--" {
                w.remove(0);
                break;
            }
            if !flag.starts_with('-') {
                break;
            }
            w.remove(0);
            if sudo_flag_takes_value(flag) && !w.is_empty() {
                w.remove(0);
            }
        }
    }
    // Custom formats and id-only output aren't the default table.
    if w.iter().any(|x| matches!(*x, "-q" | "--quiet" | "--format" | "-o" | "--output" | "-w" | "--watch") || x.starts_with("--format=") || x.starts_with("-o=") || x.starts_with("--output=")) {
        return None;
    }
    let args: Vec<&str> = w.iter().skip(1).copied().filter(|x| !x.starts_with('-')).collect();
    let first = |n: usize| args.get(n).copied().unwrap_or("");
    match w.first().copied()? {
        "docker" | "podman" | "nerdctl" => match (first(0), first(1)) {
            ("ps", _) | ("container", "ls" | "ps" | "list") | ("compose", "ps") => Some(Kind::Containers),
            ("images", _) | ("image", "ls" | "list") => Some(Kind::Generic),
            ("compose", "ls" | "images") | ("volume" | "network" | "context" | "node" | "service" | "stack" | "secret" | "config" | "plugin", "ls") => Some(Kind::Generic),
            _ => None,
        },
        "docker-compose" | "podman-compose" if first(0) == "ps" => Some(Kind::Containers),
        "kubectl" | "oc" if first(0) == "get" => Some(Kind::Generic),
        _ => None,
    }
}

/// Whether `cmd` prints a table this module lays out.
pub fn is_table_command(cmd: &str) -> bool {
    recognize(cmd).is_some()
}

/// Parses a block's output as the table its command prints. None when the command
/// isn't one of these, or the text doesn't line up as a table.
pub fn parse(cmd: &str, text: &str) -> Option<Table> {
    let kind = recognize(cmd)?;
    let lines: Vec<&str> = text.lines().collect();
    let lead = lines.iter().take_while(|l| l.trim().is_empty()).count();
    let head = *lines.get(lead)?;
    let body: Vec<&str> = lines[lead + 1..].iter().copied().filter(|l| !l.trim().is_empty()).collect();
    // Every row must stand for one line of the output (no blank lines in between).
    if body.is_empty() || body.len() > MAX_ROWS || lines[lead + 1..].iter().rev().skip_while(|l| l.trim().is_empty()).any(|l| l.trim().is_empty()) {
        return None;
    }
    // A heading is upper case words; columns start after a run of two or more spaces.
    if !head.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, ' ' | '/' | '-' | '_' | '(' | ')' | '%' | '.')) {
        return None;
    }
    let hc: Vec<char> = head.chars().collect();
    let mut starts = vec![];
    for i in 0..hc.len() {
        if hc[i] != ' ' && (i == 0 || (i >= 2 && hc[i - 1] == ' ' && hc[i - 2] == ' ')) {
            starts.push(i);
        }
    }
    if starts.len() < 2 || starts[0] != 0 {
        return None;
    }
    let cut_head = |chars: &[char], i: usize| -> String {
        let a = starts[i].min(chars.len());
        let b = starts.get(i + 1).copied().unwrap_or(chars.len()).min(chars.len());
        chars[a..b].iter().collect::<String>().trim().to_string()
    };
    let names: Vec<String> = (0..starts.len()).map(|i| cut_head(&hc, i)).collect();
    let mut rows = vec![];
    for l in body {
        let mut cells: Vec<(usize, usize, char)> = Vec::new();
        let mut col = 0usize;
        for ch in l.chars() {
            let w = char_width(ch);
            cells.push((col, w, ch));
            col += w;
        }
        let total_w = col;
        // Each column must start on a column boundary: the cell before it is blank.
        for &s in &starts[1..] {
            if s < total_w {
                let prev = cells.iter().find(|&&(c0, w, _)| c0 < s && s - 1 < c0 + w.max(1));
                if let Some(&(_, _, ch)) = prev {
                    if ch != ' ' {
                        return None;
                    }
                }
            }
        }
        let row = (0..starts.len())
            .map(|i| {
                let a = starts[i];
                let b = starts.get(i + 1).copied().unwrap_or(usize::MAX);
                cells
                    .iter()
                    .filter(|&&(c0, _, _)| c0 >= a && c0 < b)
                    .map(|&(_, _, ch)| ch)
                    .collect::<String>()
                    .trim()
                    .to_string()
            })
            .collect();
        rows.push(row);
    }
    Some(Table { kind, head: names, rows, lead })
}

impl Table {
    fn col(&self, names: &[&str]) -> Option<usize> {
        self.head.iter().position(|h| names.contains(&h.as_str()))
    }

    /// The table laid out for `cols` columns in at most `budget` lines (one per row
    /// and one for the heading; two per container when there is room and its second
    /// line would show what didn't fit).
    pub fn layout(&self, cols: usize, budget: usize) -> Vec<TLine> {
        if budget < self.rows.len() + 1 || cols < 20 {
            return vec![];
        }
        match self.kind {
            Kind::Containers if self.col(&["STATUS"]).is_some() && self.col(&["NAMES", "NAME"]).is_some() => self.containers(cols, budget),
            _ => self.generic(cols),
        }
    }

    fn containers(&self, cols: usize, budget: usize) -> Vec<TLine> {
        let get = |r: &Vec<String>, names: &[&str]| self.col(names).and_then(|i| r.get(i)).cloned().unwrap_or_default();
        struct C {
            name: String,
            status: String,
            image: String,
            ports: String,
            id: String,
            tone: Tone,
        }
        let list: Vec<C> = self
            .rows
            .iter()
            .map(|r| {
                let status = get(r, &["STATUS"]);
                C {
                    name: get(r, &["NAMES", "NAME"]),
                    tone: status_tone(&status),
                    status,
                    image: get(r, &["IMAGE"]),
                    ports: compact_ports(&get(r, &["PORTS"])),
                    id: if self.col(&["SERVICE"]).is_some() { get(r, &["SERVICE"]) } else { get(r, &["CONTAINER ID"]) },
                }
            })
            .collect();
        let id_head = if self.col(&["SERVICE"]).is_some() { "SERVICE" } else { "ID" };
        let width = |f: &dyn Fn(&C) -> &str, head: &str, cap: usize| list.iter().map(|c| display_width(f(c))).chain([display_width(head)]).max().unwrap_or(0).min(cap);
        let x0 = 2; // the dot
        let wn = width(&|c| &c.name, "NAME", 32);
        let ws = width(&|c| &c.status, "STATUS", 30);
        let wi = width(&|c| &c.image, "IMAGE", 44);
        let wp = width(&|c| &c.ports, "PORTS", 60);
        let wd = width(&|c| &c.id, id_head, 14);
        // Columns that fit, in order: name, status, image, ports, id.
        let mut x = x0;
        let mut place = |w: usize| {
            let at = x;
            x += w + GAP;
            at
        };
        let (cn, cs) = (place(wn), place(ws));
        let ci = place(wi);
        let fits = |at: usize, w: usize| at + w <= cols;
        let image_fits = fits(ci, wi.min(16));
        let cp = place(wp);
        let ports_fit = list.iter().all(|c| c.ports.is_empty()) || fits(cp, wp);
        let cd = place(wd);
        let id_fits = fits(cd, wd);
        // Ports that don't fit go on a second line when the rows allow it.
        let two = !ports_fit && budget > 2 * list.len();
        let clip = |s: &str, at: usize, w: usize| fit(s, w.min(cols.saturating_sub(at)));
        let seg = |col: usize, text: String, tone: Tone, bold: bool| Seg { col, text, tone, bold };
        let mut head = TLine { head: true, ..Default::default() };
        head.segs.push(seg(cn, "NAME".into(), Tone::Head, false));
        head.segs.push(seg(cs, "STATUS".into(), Tone::Head, false));
        if image_fits {
            head.segs.push(seg(ci, "IMAGE".into(), Tone::Head, false));
        }
        if ports_fit && !list.iter().all(|c| c.ports.is_empty()) {
            head.segs.push(seg(cp, "PORTS".into(), Tone::Head, false));
        }
        if ports_fit && id_fits {
            head.segs.push(seg(cd, id_head.into(), Tone::Head, false));
        }
        let mut out = vec![head];
        for c in &list {
            let mut l = TLine { dot: Some(c.tone), ..Default::default() };
            l.segs.push(seg(cn, clip(&c.name, cn, wn), Tone::Fg, true));
            l.segs.push(seg(cs, clip(&c.status, cs, ws), c.tone, false));
            if image_fits {
                l.segs.push(seg(ci, clip(&c.image, ci, wi), Tone::Dim, false));
            }
            if ports_fit {
                if cp < cols && !c.ports.is_empty() {
                    l.segs.push(seg(cp, clip(&c.ports, cp, wp), Tone::Fg, false));
                }
                if id_fits && cd < cols {
                    l.segs.push(seg(cd, clip(&c.id, cd, wd), Tone::Dim, false));
                }
            }
            out.push(l);
            if two {
                let mut l2 = TLine::default();
                let text = [c.ports.as_str(), c.id.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ");
                l2.segs.push(seg(cn, clip(&text, cn, cols), Tone::Dim, false));
                out.push(l2);
            }
        }
        out.retain(|l| !l.segs.is_empty() || l.dot.is_some());
        out
    }

    fn generic(&self, cols: usize) -> Vec<TLine> {
        let n = self.head.len();
        let mut w: Vec<usize> = (0..n).map(|i| self.rows.iter().map(|r| display_width(&r[i])).chain([display_width(&self.head[i])]).max().unwrap_or(0)).collect();
        // Narrow the widest columns until the table fits (never below 8 or the heading).
        let total = |w: &[usize]| w.iter().sum::<usize>() + GAP * (n - 1);
        while total(&w) > cols {
            let (i, &m) = w.iter().enumerate().max_by_key(|(_, v)| **v).unwrap();
            let floor = display_width(&self.head[i]).max(8);
            if m <= floor {
                break;
            }
            w[i] = (m - (total(&w) - cols).min(m - floor)).max(floor);
        }
        let mut at = vec![0usize; n];
        for i in 1..n {
            at[i] = at[i - 1] + w[i - 1] + GAP;
        }
        let status = self.col(&["STATUS"]);
        let line = |cells: &[String], head: bool| {
            let mut l = TLine { head, ..Default::default() };
            for i in 0..n {
                if at[i] >= cols {
                    break;
                }
                let text = fit(&cells[i], w[i].min(cols - at[i]));
                let tone = if head {
                    Tone::Head
                } else if Some(i) == status {
                    status_tone(&cells[i])
                } else if cells[i] == "<none>" || i > 0 && cells[i].is_empty() {
                    Tone::Dim
                } else {
                    Tone::Fg
                };
                l.segs.push(Seg { col: at[i], text, tone, bold: !head && i == 0 });
            }
            l
        };
        std::iter::once(line(&self.head, true)).chain(self.rows.iter().map(|r| line(r, false))).collect()
    }
}

/// The colour of a container's or a pod's status.
fn status_tone(s: &str) -> Tone {
    let l = s.to_lowercase();
    if ["unhealthy", "restarting", "paused", "starting", "pending", "creating", "terminating", "removing", "unknown"].iter().any(|k| l.contains(k)) {
        return Tone::Warn;
    }
    if ["dead", "error", "crashloop", "backoff", "failed", "oomkilled", "evicted", "errimage"].iter().any(|k| l.contains(k)) {
        return Tone::Bad;
    }
    if let Some(rest) = l.strip_prefix("exited (") {
        let code: i32 = rest.split(')').next().and_then(|c| c.trim().parse().ok()).unwrap_or(0);
        return if code == 0 || code == 137 || code == 143 { Tone::Dim } else { Tone::Bad };
    }
    if l.starts_with("up") || l.starts_with("running") || l == "ready" || l == "active" || l == "bound" {
        return Tone::Ok;
    }
    Tone::Dim
}

/// "0.0.0.0:8080->80/tcp, [::]:8080->80/tcp, 443/tcp" → "8080→80/tcp, 443/tcp".
fn compact_ports(p: &str) -> String {
    let mut out: Vec<String> = vec![];
    for part in p.split(", ").map(str::trim).filter(|s| !s.is_empty()) {
        let short = match part.split_once("->") {
            Some((host, inner)) => {
                let host = ["0.0.0.0:", "[::]:", ":::"].iter().find_map(|any| host.strip_prefix(any)).unwrap_or(host);
                format!("{host}→{inner}")
            }
            None => part.to_string(),
        };
        if !out.contains(&short) {
            out.push(short);
        }
    }
    out.join(", ")
}

/// `s` in at most `w` display columns (cut with an ellipsis).
fn fit(s: &str, w: usize) -> String {
    if display_width(s) <= w {
        return s.to_string();
    }
    if w == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut used = 0usize;
    let limit = w - 1;
    for ch in s.chars() {
        let cw = char_width(ch);
        if used + cw > limit {
            break;
        }
        out.push(ch);
        used += cw;
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PS: &str = "CONTAINER ID   IMAGE                     COMMAND                  CREATED       STATUS                  PORTS                                                     NAMES
a1b2c3d4e5f6   gitlab/gitlab-ce:latest   \"/assets/wrapper\"        2 hours ago   Up 2 hours (healthy)    0.0.0.0:80->80/tcp, [::]:80->80/tcp, 0.0.0.0:22->22/tcp   gitlab
0f9e8d7c6b5a   postgres:16               \"docker-entrypoint.s…\"   3 days ago    Exited (1) 3 days ago                                                             db
";

    #[test]
    fn recognizes_table_commands() {
        assert_eq!(recognize("docker ps -a"), Some(Kind::Containers));
        assert_eq!(recognize("sudo docker ps"), Some(Kind::Containers));
        assert_eq!(recognize("sudo -E docker container ls --all"), Some(Kind::Containers));
        assert_eq!(recognize("sudo -u root docker ps"), Some(Kind::Containers));
        assert_eq!(recognize("sudo --user root docker ps -a"), Some(Kind::Containers));
        assert_eq!(recognize("sudo --user=root docker images"), Some(Kind::Generic));
        assert_eq!(recognize("sudo -Eu deploy docker compose ps"), Some(Kind::Containers));
        assert_eq!(recognize("sudo -g docker -u root kubectl get pods"), Some(Kind::Generic));
        assert_eq!(recognize("sudo -- docker ps"), Some(Kind::Containers));
        assert_eq!(recognize("docker compose ps"), Some(Kind::Containers));
        assert_eq!(recognize("sudo docker-compose ps"), Some(Kind::Containers));
        assert_eq!(recognize("docker images"), Some(Kind::Generic));
        assert_eq!(recognize("kubectl get pods -A"), Some(Kind::Generic));
        assert_eq!(recognize("docker ps -q"), None);
        assert_eq!(recognize("docker ps --format '{{.Names}}'"), None);
        assert_eq!(recognize("docker ps | grep web"), None);
        assert_eq!(recognize("kubectl get pods -o wide"), None);
        assert_eq!(recognize("docker run -it ubuntu"), None);
    }

    #[test]
    fn parses_docker_ps() {
        let t = parse("docker ps -a", PS).expect("a table");
        assert_eq!(t.head, ["CONTAINER ID", "IMAGE", "COMMAND", "CREATED", "STATUS", "PORTS", "NAMES"]);
        assert_eq!(t.rows.len(), 2);
        assert_eq!(t.rows[0][6], "gitlab");
        assert_eq!(t.rows[1][4], "Exited (1) 3 days ago");
        assert_eq!(t.rows[1][5], "");
        assert!(parse("docker ps", "Cannot connect to the Docker daemon at unix:///var/run/docker.sock.\n").is_none());
        assert!(parse("docker ps", "CONTAINER ID   IMAGE   COMMAND   CREATED   STATUS   PORTS   NAMES\n").is_none(), "no rows: as it is");
    }

    #[test]
    fn lays_out_containers_with_status_tones() {
        let t = parse("docker ps -a", PS).unwrap();
        let wide = t.layout(160, 3);
        assert_eq!(wide.len(), 3);
        assert!(wide[0].head);
        assert_eq!(wide[1].dot, Some(Tone::Ok));
        assert_eq!(wide[2].dot, Some(Tone::Bad));
        let texts: Vec<&str> = wide[1].segs.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, ["gitlab", "Up 2 hours (healthy)", "gitlab/gitlab-ce:latest", "80→80/tcp, 22→22/tcp", "a1b2c3d4e5f6"]);
        // Narrow: ports move to a second line when the output has the rows for it.
        let narrow = t.layout(70, 6);
        assert_eq!(narrow.len(), 5);
        assert!(narrow[2].segs[0].text.starts_with("80→80/tcp"));
        // ...and are left out when it doesn't.
        let tight = t.layout(70, 3);
        assert_eq!(tight.len(), 3);
        assert!(tight.iter().flat_map(|l| &l.segs).all(|s| s.col + s.text.chars().count() <= 70));
    }

    #[test]
    fn lays_out_other_tables_to_fit() {
        let images = "REPOSITORY                TAG       IMAGE ID       CREATED        SIZE
gitlab/gitlab-ce          latest    3c1f3a0b9d2e   2 weeks ago    3.1GB
<none>                    <none>    9a8b7c6d5e4f   5 weeks ago    3.0GB
";
        let t = parse("docker images", images).unwrap();
        let l = t.layout(60, 3);
        assert_eq!(l.len(), 3);
        assert!(l.iter().flat_map(|l| &l.segs).all(|s| s.col + s.text.chars().count() <= 60));
        assert_eq!(l[2].segs[0].tone, Tone::Dim, "<none>");
        let pods = "NAME                     READY   STATUS             RESTARTS   AGE
web-7d4b9c-xk2p9         1/1     Running            0          3d
worker-5f6c7d-abcde      0/1     CrashLoopBackOff   12         1h
";
        let t = parse("kubectl get pods", pods).unwrap();
        let l = t.layout(100, 3);
        assert_eq!(l[1].segs[2].tone, Tone::Ok);
        assert_eq!(l[2].segs[2].tone, Tone::Bad);
    }

    #[test]
    fn unicode_display_width_and_fit() {
        assert_eq!(display_width("abc"), 3);
        assert_eq!(display_width("日本語"), 6);
        assert_eq!(display_width("🚀ok"), 4);
        assert_eq!(display_width("e\u{0301}"), 1);
        assert_eq!(fit("日本語テスト", 5), "日本…");
        assert!(display_width(&fit("日本語テスト", 5)) <= 5);
        assert_eq!(fit("🚀ab", 3), "🚀…");
        assert!(display_width(&fit("🚀ab", 3)) <= 3);
        // Table with CJK names aligns by display columns and never exceeds `cols`.
        let cjk = "NAME          STATUS      IMAGE\n\
                   日本語アプリ  Up 2 hours  nginx:latest\n\
                   🚀web         Running     redis:7\n";
        let t = parse("docker ps", cjk).expect("cjk table");
        assert_eq!(t.rows[0][0], "日本語アプリ");
        assert_eq!(t.rows[0][1], "Up 2 hours");
        assert_eq!(t.rows[1][0], "🚀web");
        let l = t.layout(32, 3);
        assert_eq!(l.len(), 3);
        assert!(l.iter().flat_map(|r| &r.segs).all(|s| s.col + display_width(&s.text) <= 32));
    }
}
