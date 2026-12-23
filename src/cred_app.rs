//! Secure credential prompts, the app side (credentials.rs holds detection and the
//! card model, cred_ui.rs draws the card):
//! - a command waiting at a password / passphrase / username / 2FA prompt gets a card
//!   (`cred_tick`), whoever started it;
//! - the built-in agent's ask_secret / request_credentials / send_secret, and the same
//!   tools served to coding agents over ACP (`AcpEvent::Credential`), share that card
//!   and the session's in-memory secret store;
//! - what the person types goes straight to the program (`SessionCmd::Secret`, the
//!   keystroke path, or a hidden job's stdin) and is zeroed; the agents only read
//!   notes and statuses ("[TermAI: the person entered the password at the 'sudo'
//!   prompt]", {"status":"entered"}).

use eframe::egui;

use crate::app::{App, Capture, ChatItem, ItemKind, Session, Status, StepState, AGENT_SEND_WAIT};
use crate::credentials::{self as cr, Card, Deliver, Ending, Kind, Owner, Saved, Secret};
use crate::session::SessionCmd;

/// What the person did on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredAct {
    Submit,
    Cancel,
    /// "Type in terminal instead".
    Terminal,
    /// "Use saved password for …".
    UseSaved,
    /// "Password needed · Enter" on the bar: show the card and put the keyboard in it.
    Focus,
}

/// After a username was typed, how long the card waits for the next prompt.
const AWAIT_SECS: f64 = 3.0;
/// Rows above the cursor line that detection reads.
const RECENT_ROWS: usize = 6;
/// What a program prints when the value was wrong.
const RETRY_WORDS: &[&str] = &["sorry, try again", "permission denied", "incorrect", "authentication failed", "login failed", "bad passphrase", "access denied", "wrong password", "invalid password", "bad password"];
/// After a card closes, the watched command gets at least this long before the agent
/// hears back (it starts working again).
const AFTER_CARD_WAIT: f64 = 15.0;

/// How a card ended.
pub enum Finish {
    Entered { kind: Kind, username: Option<String> },
    Declined,
    TypedInTerminal,
    /// The program moved on (or ended) before the person answered.
    Gone(String),
    Collected { handles: Vec<(String, String)>, values: Vec<(String, String)> },
}

/// Whether a command is running in the session's terminal (something to type into).
pub fn command_running(s: &Session) -> bool {
    if s.status != Status::Connected || s.paused.is_some() {
        return false;
    }
    if s.agent.as_ref().is_some_and(|a| a.running.is_some()) || s.acp_shell.is_some() {
        return true;
    }
    let t = &s.term;
    if t.integration {
        return t.running_block().is_some();
    }
    // Without shell integration: the last line is not the shell's own prompt.
    let text = t.recent_text(2);
    let last = text.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    !last.is_empty() && !crate::app::is_shell_prompt(last)
}

/// Whether the AI runs the command in the terminal: the built-in agent's or a coding
/// agent's command, or an AI block. The person's own commands get no card: in the
/// plain shell no AI feature watches the terminal.
pub fn ai_command_running(s: &Session) -> bool {
    if s.agent.as_ref().is_some_and(|a| a.running.is_some()) || s.acp_shell.is_some() {
        return true;
    }
    s.term.integration && s.term.running_block().is_some_and(|b| b.ai)
}

/// The command line of what runs (for detection's context).
fn running_command(s: &Session) -> Option<String> {
    if let Some(r) = s.agent.as_ref().and_then(|a| a.running.as_ref()) {
        return Some(r.command.clone());
    }
    if let Some(r) = &s.acp_shell {
        return Some(r.run.line.clone());
    }
    s.term.running_block().map(|b| b.command.clone()).filter(|c| !c.trim().is_empty())
}

/// The credential prompt the cursor sits at, if any (no timing checks).
pub fn prompt_at_cursor(s: &mut Session) -> Option<cr::Detected> {
    let cmd = running_command(s);
    let (line, recent, col) = s.term.cursor_lines(RECENT_ROWS)?;
    if (col as usize) < line.trim_end().chars().count() {
        // The cursor is not after the prompt (the program drew something else).
        return None;
    }
    cr::classify(&line, &recent, cmd.as_deref()).filter(|d| d.confidence >= cr::MIN_CONFIDENCE)
}

/// A prompt waiting for an answer now: a command runs, its output has been quiet for a
/// moment, the person isn't typing into it, and this output wasn't answered yet.
pub fn detect(s: &mut Session, now: f64) -> Option<cr::Detected> {
    let t = &s.term;
    if t.last_output <= 0.0 || now - t.last_output < cr::QUIET_SECS || t.last_input > t.last_output || t.last_output <= s.cred_handled {
        return None;
    }
    if !command_running(s) || !ai_command_running(s) {
        return None;
    }
    prompt_at_cursor(s)
}

/// Whether the rows above the cursor say the last value was wrong.
fn says_retry(s: &mut Session) -> bool {
    let Some((_, recent, _)) = s.term.cursor_lines(3) else { return false };
    recent.iter().any(|l| retry_line(l))
}

fn retry_line(l: &str) -> bool {
    let l = l.to_ascii_lowercase();
    RETRY_WORDS.iter().any(|w| l.contains(w))
}

/// Where a card shows: under the waiting command's prompt line, else where the AI's
/// next card would (the live prompt row is hidden behind the bar's editor).
fn card_anchor(s: &Session) -> crate::term::Anchor {
    if command_running(s) {
        s.term.anchor_at_cursor()
    } else {
        s.term.anchor_now()
    }
}

/// Whether `to` targets a coding agent's hidden channel (not the visible shell).
fn is_hidden(to: &Deliver) -> bool {
    matches!(to, Deliver::Job(j) if !j.in_shell.load(std::sync::atomic::Ordering::SeqCst))
}

/// Why a value must not be typed now, if so. Typing is only safe at a prompt that
/// hides it: the cursor (or a hidden job's open output line) has to sit right after a
/// line read as a credential prompt, and a secret never goes to a username prompt.
/// Anywhere else (the shell's own prompt, a program that echoes) it would show on
/// screen, or run as a command.
/// A prompt that was already answered stays visible until the program prints more,
/// so it doesn't count as waiting: in the meantime the program's stdin may belong to
/// something else (a program whose output never reaches this screen).
pub fn refuse_typing(s: &mut Session, to: &Deliver, kind: Kind) -> Option<Refusal> {
    if let Deliver::Job(j) = to {
        if !j.in_shell.load(std::sync::atomic::Ordering::SeqCst) {
            if j.finished() {
                return Some(Refusal::NoPrompt);
            }
            return match crate::acp::job_prompt(j) {
                Some(_) if j.prompt_answered() => Some(Refusal::Answered),
                Some(d) if !(kind.is_secret() && d.kind == Kind::Username) => None,
                _ => Some(Refusal::NoPrompt),
            };
        }
    }
    if !command_running(s) {
        return Some(Refusal::NoPrompt);
    }
    match prompt_at_cursor(s) {
        Some(_) if prompt_answered(s) => Some(Refusal::Answered),
        Some(d) if !(kind.is_secret() && d.kind == Kind::Username) => None,
        _ => Some(Refusal::NoPrompt),
    }
}

/// Whether the prompt on screen was answered (or dismissed) and nothing printed since.
pub fn prompt_answered(s: &Session) -> bool {
    s.term.last_output <= s.cred_handled
}

/// Why [`refuse_typing`] said no.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    /// No credential prompt at the cursor.
    NoPrompt,
    /// The prompt at the cursor was already answered and nothing printed since.
    Answered,
}

impl Refusal {
    /// The card's line.
    pub fn line(self) -> &'static str {
        match self {
            Refusal::NoPrompt => "Not typed: the terminal isn't waiting at a password prompt.",
            Refusal::Answered => "Not typed: that prompt was already answered and nothing has shown since.",
        }
    }

    /// The tool's result.
    pub fn result(self) -> String {
        match self {
            Refusal::NoPrompt => cr::result_no_prompt(),
            Refusal::Answered => cr::result_prompt_answered(),
        }
    }
}

/// Types bytes into the program the card answers; the buffer is zeroed afterwards.
/// Callers check [`refuse_typing`] first.
pub fn deliver(s: &Session, to: &Deliver, bytes: Vec<u8>) -> bool {
    match to {
        Deliver::Job(j) if !j.in_shell.load(std::sync::atomic::Ordering::SeqCst) => j.send_input(bytes),
        _ => match s.handle.cmd.send(SessionCmd::Secret(bytes)) {
            Ok(()) => true,
            Err(e) => {
                if let SessionCmd::Secret(mut b) = e.0 {
                    cr::wipe_bytes(&mut b);
                }
                false
            }
        },
    }
}

/// Ctrl+C to the program (Cancel).
fn interrupt(s: &Session, to: &Deliver) {
    match to {
        Deliver::Job(j) if !j.in_shell.load(std::sync::atomic::Ordering::SeqCst) => {
            j.send_input(vec![3]);
        }
        _ => {
            let _ = s.handle.cmd.send(SessionCmd::Data(vec![3]));
        }
    }
}

/// The result a credential tool gets for how its card ended (never a secret).
pub fn tool_result(f: &Finish) -> String {
    match f {
        Finish::Entered { kind, username } => cr::result_entered(*kind, username.as_deref()),
        Finish::Declined => cr::result_declined(),
        Finish::TypedInTerminal => cr::result_typed_in_terminal(),
        Finish::Gone(why) => cr::result_error(why),
        Finish::Collected { handles, values } => cr::result_collected(handles, values),
    }
}

/// The coding agent's command a card answers, if it is for one.
fn card_job(s: &Session, to: &Deliver) -> Option<std::sync::Arc<crate::acp::Job>> {
    match to {
        Deliver::Job(j) => Some(j.clone()),
        Deliver::Shell => s.acp_shell.as_ref().map(|r| r.run.job.clone()),
    }
}

/// The built-in agent starts watching the terminal again after a credential step:
/// its result begins with `status`.
fn watch_after(s: &mut Session, item: usize, status: String, mark: usize, now: f64, wait: f64) {
    if let Some(a) = s.agent.as_mut() {
        a.capturing = Some(Capture { mark, began: now, until: now + wait, item });
        a.cred_result = Some((item, status));
        a.cred_closed_at = now;
    }
}

/// Sets a built-in step's state and result.
fn set_step(s: &mut Session, item: usize, state: StepState, result: String) {
    if let Some(ItemKind::Step(st)) = s.chat.get_mut(item).map(|c| &mut c.kind) {
        st.state = state;
        st.result = Some(result);
    }
}

/// Closes the session's card: its owner hears how it ended, the agent watching the
/// command reads a note, and the card's buffers and egui state are gone. Returns
/// whether the built-in agent should be asked again now.
pub fn finish_card(ctx: &egui::Context, s: &mut Session, f: Finish, now: f64) -> bool {
    let Some(mut card) = s.cred.take() else { return false };
    card.wipe();
    if let Some(j) = card_job(s, &card.deliver).filter(|_| !card.collect) {
        // (A typed value marked it when it was typed; the program may have asked again since.)
        if matches!(f, Finish::Declined | Finish::TypedInTerminal) {
            j.mark_answered();
        }
    }
    // The note goes in before the agent's wait for this command goes on.
    let waiting = card_job(s, &card.deliver);
    let ask_again = close_card(ctx, s, card, f, now);
    if let Some(j) = waiting {
        j.card.store(false, std::sync::atomic::Ordering::SeqCst);
    }
    ask_again
}

fn close_card(ctx: &egui::Context, s: &mut Session, mut card: Box<Card>, f: Finish, now: f64) -> bool {
    crate::cred_ui::forget_fields(ctx, s.id, &card);
    // The keyboard leaves the closed card's field.
    if let Some(fid) = ctx.memory(|m| m.focused()) {
        if (0..card.fields.len() + 1).any(|i| crate::cred_ui::field_id(s.id, card.id, i) == fid) {
            ctx.memory_mut(|m| m.surrender_focus(fid));
        }
    }
    let ending = match &f {
        Finish::Entered { .. } | Finish::Collected { .. } => Some(Ending::Entered),
        Finish::Declined => Some(Ending::Declined),
        Finish::TypedInTerminal => Some(Ending::TypedInTerminal),
        Finish::Gone(_) => None,
    };
    let kind = match &f {
        Finish::Entered { kind, .. } => *kind,
        _ => card.current_kind(),
    };
    let mut ask_again = false;
    match std::mem::replace(&mut card.owner, Owner::Person) {
        Owner::Person => {
            let Some(how) = ending else { return false };
            let note = cr::note(kind, &card.what(), how);
            if let Some(j) = card_job(s, &card.deliver) {
                j.note(&note);
            }
            if let Some(a) = s.agent.as_mut() {
                a.cred_closed_at = now;
                if let Some(c) = a.capturing.as_mut() {
                    a.cred_notes.push(note);
                    c.until = c.until.max(now + AFTER_CARD_WAIT);
                } else if let Some(i) = a.resume_after_cred.take() {
                    // The model was told the person was busy with the prompt: now it hears how it went.
                    if let Some(ItemKind::Step(st)) = s.chat.get_mut(i).map(|c| &mut c.kind) {
                        let r = st.result.get_or_insert_with(String::new);
                        r.push('\n');
                        r.push_str(&note);
                    } else {
                        let mut n = ChatItem::of(ItemKind::Nudge);
                        n.role = crate::ai::Role::User;
                        n.text = format!("{note}\nCarry on: call the next tool now.");
                        s.chat.push(n);
                    }
                    ask_again = true;
                }
            }
        }
        Owner::Builtin { item } => {
            let status = tool_result(&f);
            match &f {
                Finish::Collected { .. } => {
                    set_step(s, item, StepState::Done, status);
                    ask_again = true;
                }
                Finish::Gone(_) => {
                    set_step(s, item, StepState::Failed, status);
                    ask_again = true;
                }
                Finish::TypedInTerminal => watch_after(s, item, status, s.term.mark(), now, 60.0),
                _ => watch_after(s, item, status, s.term.mark(), now, AGENT_SEND_WAIT),
            }
        }
        Owner::Acp { reply } => {
            let _ = reply.send(tool_result(&f));
        }
    }
    ask_again
}

impl App {
    /// The card's id, and what the person could be offered from their keychain:
    /// where "Remember for this host" saves, and a saved value for this prompt.
    fn cred_saved(&self, s: &Session, c: &Card) -> (Option<String>, Option<Saved>) {
        let host = cr::host_part(s.host_id.as_deref());
        let kind = c.current_kind();
        if !kind.rememberable() {
            return (None, None);
        }
        let vault_host = s.host_id.as_ref().and_then(|h| self.vault.hosts.iter().find(|x| &x.id == h));
        let mut cands: Vec<(String, String)> = vec![];
        let remember = match &c.detected {
            Some(d) => {
                let acc = cr::account(&host, d.tool, d.user.as_deref(), &d.target_key());
                let user = d.user.clone().or_else(|| vault_host.map(|h| h.username.clone())).unwrap_or_default();
                let who = match d.tool {
                    "sudo" | "su" => format!("{user}@{}", s.title),
                    "ssh" => format!("{user}@{}", d.host.as_deref().unwrap_or("")),
                    "ssh-key" => d.key_file.as_deref().map(|k| k.rsplit(['/', '\\']).next().unwrap_or(k).to_string()).unwrap_or_else(|| "this key".into()),
                    _ => d.url.clone().or(d.host.clone()).unwrap_or_else(|| s.title.clone()),
                };
                cands.push((acc.clone(), format!("Use saved {} for {who}", kind.word())));
                // sudo with the same user as the SSH login: the login password.
                if d.tool == "sudo" {
                    if let Some(h) = vault_host.filter(|h| d.user.as_deref().is_none_or(|u| u == h.username)) {
                        cands.push((format!("host:{}", h.id), format!("Use saved password for {}@{}", h.username, s.title)));
                    }
                }
                if d.tool == "ssh" {
                    if let Some(h) = self.vault.hosts.iter().find(|h| Some(h.address.as_str()) == d.host.as_deref() && d.user.as_deref().is_none_or(|u| u == h.username)) {
                        cands.push((format!("host:{}", h.id), format!("Use saved password for {}@{}", h.username, h.label)));
                    }
                }
                if d.tool == "ssh-key" {
                    let stem = d.key_file.as_deref().map(|k| k.rsplit(['/', '\\']).next().unwrap_or(k).to_string()).unwrap_or_default();
                    if let Some(k) = self.vault.keys.iter().find(|k| !stem.is_empty() && (k.label == stem || k.label.starts_with(&format!("{stem} ")))) {
                        cands.push((format!("key:{}", k.id), format!("Use saved passphrase for {}", k.label)));
                    }
                }
                Some(acc)
            }
            None => {
                let acc = c.target.as_deref().and_then(|t| cr::tool_account(&host, t, kind));
                if let (Some(a), Some(t)) = (&acc, &c.target) {
                    cands.push((a.clone(), format!("Use saved {} for {t}", kind.word())));
                }
                acc
            }
        };
        if self.demo {
            return (remember, None);
        }
        let saved = cands.into_iter().find(|(acc, _)| match crate::vault::secret_get(acc) {
            Ok(Some(mut v)) => {
                let ok = !v.is_empty();
                cr::wipe(&mut v);
                ok
            }
            _ => false,
        });
        (remember, saved.map(|(account, label)| Saved { account, label }))
    }

    /// A new card in session `sid` (keychain offers filled in, placed at the cursor).
    fn cred_open(&mut self, sid: u64, mut card: Card) {
        let Some(s) = self.sessions.iter().find(|s| s.id == sid) else { return };
        let (remember, saved) = self.cred_saved(s, &card);
        card.remember_as = remember;
        card.saved = saved;
        let Some(s) = self.session_mut(sid) else { return };
        card.anchor = Some(card_anchor(s));
        card.focus = true;
        if let Some(j) = card_job(s, &card.deliver).filter(|_| !card.collect) {
            j.card.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        s.term.jump_to_live();
        s.cred = Some(Box::new(card));
    }

    /// Every frame: cards for prompts that appear, the username → password flow, and
    /// cards whose prompt went away. Also forgets collected secrets once the agent's
    /// work is over.
    pub(crate) fn cred_tick(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let on = self.vault.settings.detect_password_prompts;
        let mut ask_again = vec![];
        for idx in 0..self.sessions.len() {
            let s = &mut self.sessions[idx];
            let sid = s.id;
            s.cred_store.expire(now);
            if !crate::ai_bar::busy(s) && !s.cred_store.is_empty() {
                s.cred_store.clear();
            }
            if s.cred.is_none() {
                if !on {
                    continue;
                }
                let mut to = Deliver::Shell;
                let mut found = detect(s, now);
                if found.is_none() {
                    // A coding agent's command on a channel of its own asks just the same.
                    let (any, asks) = s.acp.as_ref().map(|c| c.hidden_prompt()).unwrap_or_default();
                    if let Some((j, d)) = asks {
                        (to, found) = (Deliver::Job(j), Some(d));
                    } else if any || (ai_command_running(s) && command_running(s)) {
                        ctx.request_repaint_after(std::time::Duration::from_millis(150));
                    }
                }
                let Some(d) = found else { continue };
                let retry = s.cred_last.as_ref().is_some_and(|(t, _)| now - t < 30.0)
                    && match &to {
                        Deliver::Shell => says_retry(s),
                        Deliver::Job(j) => {
                            let out = j.output.lock().unwrap_or_else(|e| e.into_inner());
                            out.lines().rev().skip(1).take(3).any(retry_line)
                        }
                    };
                let id = s.cred_next;
                s.cred_next += 1;
                let mut card = Card::from_detected(id, d, now, s.term.last_output);
                card.deliver = to;
                if retry {
                    card.error = Some("That didn't work. Try again.".into());
                }
                self.cred_open(sid, card);
                if retry {
                    if let Some(c) = self.session_mut(sid).and_then(|s| s.cred.as_mut()) {
                        c.saved = None;
                    }
                }
                ctx.request_repaint();
                continue;
            }
            let running = command_running(s);
            let card = s.cred.as_ref().unwrap();
            let (awaiting, collect, is_tool, created, seen) = (card.awaiting, card.collect, card.owner.is_tool(), card.created, card.seen_output);
            let job_done = matches!(&card.deliver, Deliver::Job(j) if j.finished());
            let hidden_job = is_hidden(&card.deliver);
            if collect {
                continue;
            }
            // The person typed into the terminal themselves.
            if !hidden_job && awaiting.is_none() && s.term.last_input > created {
                s.cred_handled = s.term.last_output.max(s.term.last_input);
                if finish_card(ctx, s, Finish::TypedInTerminal, now) {
                    ask_again.push(sid);
                }
                continue;
            }
            if (!running && !hidden_job) || job_done {
                let f = match awaiting {
                    Some(_) => Finish::Entered { kind: Kind::Username, username: None },
                    None => Finish::Gone("The command ended before the person answered.".into()),
                };
                if finish_card(ctx, s, f, now) {
                    ask_again.push(sid);
                }
                continue;
            }
            if let Some(Deliver::Job(j)) = s.cred.as_ref().map(|c| c.deliver.clone()).filter(|_| hidden_job) {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
                let quiet = j.quiet().as_secs_f64();
                let asks = crate::acp::job_prompt(&j).filter(|_| quiet > cr::QUIET_SECS && !j.prompt_answered());
                let end = match (awaiting, asks) {
                    // Username typed: the same card asks for the password that follows.
                    (Some(_), Some(d)) if d.kind != Kind::Username => {
                        s.cred.as_mut().unwrap().advance(d, now, 0.0);
                        let (remember, saved) = {
                            let s = &self.sessions[idx];
                            self.cred_saved(s, s.cred.as_ref().unwrap())
                        };
                        let c = self.sessions[idx].cred.as_mut().unwrap();
                        c.remember_as = remember;
                        c.saved = saved;
                        continue;
                    }
                    (Some(t), _) if now - t > AWAIT_SECS && quiet > cr::QUIET_SECS => {
                        Finish::Entered { kind: Kind::Username, username: s.cred.as_ref().and_then(|c| c.typed_user.clone()) }
                    }
                    // A detected prompt that went away (it timed out, or the command moved on).
                    (None, None) if !is_tool && quiet > 1.0 && !j.prompt_answered() => Finish::Gone("The prompt went away before the person answered.".into()),
                    _ => continue,
                };
                if finish_card(ctx, s, end, now) {
                    ask_again.push(sid);
                }
                continue;
            }
            if let Some(t) = awaiting {
                // Username typed: the same card asks for the password that follows.
                if let Some(d) = detect(s, now).filter(|d| d.kind != Kind::Username) {
                    let last = s.term.last_output;
                    let c = s.cred.as_mut().unwrap();
                    c.advance(d, now, last);
                    let (remember, saved) = {
                        let s = &self.sessions[idx];
                        self.cred_saved(s, s.cred.as_ref().unwrap())
                    };
                    let c = self.sessions[idx].cred.as_mut().unwrap();
                    c.remember_as = remember;
                    c.saved = saved;
                    ctx.request_repaint();
                } else if now - t > AWAIT_SECS && now - s.term.last_output > cr::QUIET_SECS {
                    // No password prompt came (a username alone was enough).
                    let user = s.cred.as_ref().and_then(|c| c.typed_user.clone());
                    if finish_card(ctx, s, Finish::Entered { kind: Kind::Username, username: user }, now) {
                        ask_again.push(sid);
                    }
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                continue;
            }
            // A tool's card learns the prompt line once it shows.
            if is_tool && s.cred.as_ref().is_some_and(|c| c.prompt.is_empty()) && now - s.term.last_output > cr::QUIET_SECS {
                if let Some(d) = prompt_at_cursor(s) {
                    let last = s.term.last_output;
                    let c = s.cred.as_mut().unwrap();
                    c.prompt = d.prompt.clone();
                    c.seen_output = last;
                }
            }
            // A prompt that went away (the program printed more: it timed out, ended, or
            // the answer came from elsewhere). A tool's card too, once it had its prompt.
            let known = !is_tool || s.cred.as_ref().is_some_and(|c| !c.prompt.is_empty());
            if known && s.term.last_output > seen + 0.05 && now - s.term.last_output > cr::QUIET_SECS && prompt_at_cursor(s).is_none() {
                s.cred_handled = s.term.last_output;
                if finish_card(ctx, s, Finish::Gone("The prompt went away before the person answered.".into()), now) {
                    ask_again.push(sid);
                }
            }
        }
        for sid in ask_again {
            self.agent_continue(sid, ctx);
        }
    }

    /// The person's answer on the card.
    pub(crate) fn cred_act(&mut self, sid: u64, act: CredAct, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let demo = self.demo;
        match act {
            CredAct::Focus => {
                if let Some(s) = self.session_mut(sid) {
                    s.term.jump_to_live();
                    if let Some(c) = s.cred.as_mut() {
                        c.focus = true;
                    }
                }
            }
            CredAct::UseSaved => {
                let Some(acc) = self.sessions.iter().find(|s| s.id == sid).and_then(|s| s.cred.as_ref()).and_then(|c| c.saved.as_ref()).map(|x| x.account.clone()) else { return };
                let value: Result<Option<String>, String> = if demo { Ok(None) } else { crate::vault::secret_get(&acc) };
                let Some(s) = self.session_mut(sid) else { return };
                let Some(c) = s.cred.as_mut() else { return };
                match value {
                    // The keychain couldn't be read: the saved value may still be there.
                    Err(e) => c.error = Some(e),
                    Ok(Some(v)) if !v.is_empty() => {
                        let step = c.step;
                        if let Some(f) = c.fields.get_mut(step) {
                            f.value = Secret::from_string(v);
                        }
                        c.remember = false;
                        self.cred_act(sid, CredAct::Submit, ctx);
                    }
                    Ok(other) => {
                        if let Some(mut v) = other {
                            cr::wipe(&mut v);
                        }
                        c.saved = None;
                        c.error = Some("That saved value is no longer in your keychain.".into());
                    }
                }
            }
            CredAct::Cancel => {
                let Some(s) = self.session_mut(sid) else { return };
                let Some(c) = s.cred.as_ref() else { return };
                let hidden = is_hidden(&c.deliver);
                if !c.collect {
                    interrupt(s, &c.deliver);
                }
                if !hidden {
                    s.cred_handled = s.term.last_output;
                }
                if finish_card(ctx, s, Finish::Declined, now) {
                    self.agent_continue(sid, ctx);
                }
            }
            CredAct::Terminal => {
                let Some(s) = self.session_mut(sid) else { return };
                let hidden = s.cred.as_ref().is_some_and(|c| is_hidden(&c.deliver));
                if !hidden {
                    s.cred_handled = s.term.last_output;
                }
                let ask = finish_card(ctx, s, Finish::TypedInTerminal, now);
                if let Some(f) = ctx.memory(|m| m.focused()) {
                    ctx.memory_mut(|m| m.surrender_focus(f));
                }
                crate::ai_bar::focus_shell(s);
                if ask {
                    self.agent_continue(sid, ctx);
                }
            }
            CredAct::Submit => self.cred_submit(sid, ctx),
        }
    }

    fn cred_submit(&mut self, sid: u64, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let demo = self.demo;
        let Some(s) = self.session_mut(sid) else { return };
        let Some(c) = s.cred.as_ref() else { return };
        if !c.ready() {
            return;
        }
        if !c.collect {
            let (to, kind) = (c.deliver.clone(), c.current_kind());
            if let Some(why) = refuse_typing(s, &to, kind) {
                if let Some(c) = s.cred.as_mut() {
                    c.error = Some(why.line().into());
                    c.focus = true;
                }
                ctx.request_repaint();
                return;
            }
        }
        let Some(c) = s.cred.as_mut() else { return };
        if c.collect {
            let Some(values) = c.take_all() else { return };
            let mut handles = vec![];
            let mut plain = vec![];
            for (id, kind, v) in values {
                if kind == Kind::Username {
                    plain.push((id.clone(), v.expose().trim().to_string()));
                }
                let h = s.cred_store.put(&id, kind, v, now);
                handles.push((id, h));
            }
            if finish_card(ctx, s, Finish::Collected { handles, values: plain }, now) {
                self.agent_continue(sid, ctx);
            }
            return;
        }
        let Some((kind, secret)) = c.take_typed() else { return };
        let (submit, to, remember) = (c.submit, c.deliver.clone(), c.remember.then(|| c.remember_as.clone()).flatten());
        if kind.is_secret() {
            cr::fingerprint(secret.expose());
        }
        let mut saved_ok: Option<Result<(), String>> = None;
        if let Some(acc) = remember.filter(|_| kind.rememberable() && !demo) {
            saved_ok = Some(crate::vault::secret_set(&acc, secret.expose().trim_end_matches(['\r', '\n'])));
        }
        let username = (kind == Kind::Username).then(|| secret.expose().trim().to_string());
        let what = c.what();
        // (Before it is typed: the program may ask again at once.)
        if let Some(j) = card_job(s, &to) {
            j.mark_answered();
        }
        let sent = deliver(s, &to, secret.typed_bytes(submit));
        drop(secret);
        if !is_hidden(&to) {
            s.cred_handled = s.term.last_output;
        }
        s.cred_last = Some((now, what));
        let c = s.cred.as_mut().unwrap();
        if !sent {
            c.error = Some("Couldn't type it: the program is no longer running.".into());
            return;
        }
        let done = c.after_typed(kind, username.clone(), now);
        if done
            && finish_card(ctx, s, Finish::Entered { kind, username }, now) {
                self.agent_continue(sid, ctx);
            }
        match saved_ok {
            Some(Ok(())) => self.toast_success(ctx, "Saved in your system keychain"),
            Some(Err(e)) => self.toast_error(ctx, format!("Couldn't save it in the system keychain: {e}")),
            None => {}
        }
    }

    /// The built-in agent's ask_secret / request_credentials / send_secret (its step
    /// item `idx` is already in the chat, Working).
    pub(crate) fn builtin_cred_tool(&mut self, sid: u64, idx: usize, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let Some(s) = self.session_mut(sid) else { return };
        let Some(call) = s.chat.get(idx).and_then(|c| match &c.kind {
            ItemKind::Step(st) => Some(st.call.clone()),
            _ => None,
        }) else {
            return;
        };
        let fail = |app: &mut App, msg: String| {
            if let Some(s) = app.session_mut(sid) {
                set_step(s, idx, StepState::Failed, msg);
            }
            app.agent_continue(sid, ctx);
        };
        match call.name.as_str() {
            "ask_secret" => {
                let spec = match cr::parse_ask(&call.args) {
                    Ok(x) => x,
                    Err(e) => return fail(self, cr::result_error(&e)),
                };
                if !command_running(s) {
                    return fail(self, cr::result_no_running());
                }
                if s.cred.is_none() && prompt_answered(s) && prompt_at_cursor(s).is_some() {
                    return fail(self, Refusal::Answered.result());
                }
                if let Some(c) = s.cred.as_mut() {
                    if c.owner.is_tool() || c.collect {
                        return fail(self, cr::result_error("Another secure prompt is already open."));
                    }
                    // The prompt already has its card: the same card answers the tool.
                    c.owner = Owner::Builtin { item: idx };
                    c.submit = spec.submit;
                    c.target = spec.target.clone().or(c.target.take());
                    return;
                }
                let id = s.cred_next;
                s.cred_next += 1;
                let mut card = Card::from_ask(id, &spec, now);
                card.owner = Owner::Builtin { item: idx };
                if let Some(d) = prompt_at_cursor(s) {
                    card.prompt = d.prompt.clone();
                    card.seen_output = s.term.last_output;
                    card.tool = d.tool.to_string();
                }
                self.cred_open(sid, card);
            }
            "request_credentials" => {
                let spec = match cr::parse_request(&call.args) {
                    Ok(x) => x,
                    Err(e) => return fail(self, cr::result_error(&e)),
                };
                if s.cred.is_some() {
                    return fail(self, cr::result_error("A secure prompt is already open for the running command: answer it with ask_secret instead."));
                }
                let id = s.cred_next;
                s.cred_next += 1;
                let mut card = Card::from_request(id, &spec, now);
                card.owner = Owner::Builtin { item: idx };
                self.cred_open(sid, card);
            }
            "send_secret" => {
                let handle = call.str("handle");
                let submit = match cr::Submit::parse(&call.str("submit")) {
                    Some(x) => x,
                    None => return fail(self, cr::result_error("Unknown submit: use enter, none or eof.")),
                };
                let Some(entry) = s.cred_store.get(&handle, now) else {
                    return fail(self, cr::result_error(&format!("Unknown or expired handle \"{}\". Collect it again with request_credentials.", cr::redact(&handle))));
                };
                if !command_running(s) {
                    return fail(self, cr::result_no_running());
                }
                let kind = entry.kind;
                if let Some(why) = refuse_typing(s, &Deliver::Shell, kind) {
                    return fail(self, why.result());
                }
                let Some(entry) = s.cred_store.get(&handle, now) else { return };
                let bytes = entry.value.typed_bytes(submit);
                let mark = s.term.mark();
                // A detected prompt's card is answered by this.
                if s.cred.as_ref().is_some_and(|c| !c.owner.is_tool() && !c.collect) {
                    finish_card(ctx, s, Finish::Gone(String::new()), now);
                }
                if !deliver(s, &Deliver::Shell, bytes) {
                    return fail(self, cr::result_no_running());
                }
                s.cred_handled = s.term.last_output;
                s.cred_last = Some((now, "send_secret".into()));
                watch_after(s, idx, cr::result_sent(), mark, now, AGENT_SEND_WAIT);
            }
            _ => {}
        }
        ctx.request_repaint();
    }

    /// A coding agent's credential tool (ACP): the same card and store; the tool's
    /// thread waits for `reply`.
    pub(crate) fn acp_cred_call(&mut self, sid: u64, call: crate::acp::CredCall, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let Some(s) = self.session_mut(sid) else {
            let _ = call.reply.send(cr::result_error("The session is closed."));
            return;
        };
        // Where a value goes: the agent's command in the visible shell, its hidden
        // channel, or (no job named) whatever runs in the terminal.
        let target = |s: &Session| -> Option<Deliver> {
            match &call.job {
                Some((_, job)) if job.finished() => None,
                Some((_, job)) if job.in_shell.load(std::sync::atomic::Ordering::SeqCst) => s.acp_shell.as_ref().filter(|r| std::sync::Arc::ptr_eq(&r.run.job, job)).map(|_| Deliver::Shell),
                Some((_, job)) if job.takes_input() => Some(Deliver::Job(job.clone())),
                Some(_) => None,
                None => command_running(s).then_some(Deliver::Shell),
            }
        };
        match call.tool.as_str() {
            "ask_user" => {
                let question = call.args["question"].as_str().unwrap_or("").trim().to_string();
                if question.is_empty() {
                    return;
                }
                // The same card as for the built-in agent's question.
                let mut st = crate::app::Step::new(crate::ai::ToolCall { id: String::new(), name: "ask_user".into(), args: serde_json::json!({ "question": question }) });
                st.state = StepState::Asked;
                let said = "Shown to the person. Their answer comes as the next message.";
                st.result = Some(said.into());
                s.chat.push(ChatItem::of(ItemKind::Step(Box::new(st))));
                s.acp_open_msg = false;
                let _ = call.reply.send(format!("{said} End your turn now."));
            }
            "send_input" => {
                let to = target(s);
                let _ = match type_input(s, to, &call) {
                    Ok(true) => call.reply.send("sent".into()),
                    // Not the agent's own command: what the terminal shows next is the answer.
                    Ok(false) => {
                        s.acp_typed.push(crate::app::AcpTyped { mark: s.term.mark(), began: now, reply: call.reply });
                        Ok(())
                    }
                    Err(e) => call.reply.send(format!("{} {e}", crate::acp::NOT_SENT)),
                };
            }
            "ask_secret" => {
                let spec = match cr::parse_ask(&call.args) {
                    Ok(x) => x,
                    Err(e) => {
                        let _ = call.reply.send(cr::result_error(&e));
                        return;
                    }
                };
                let Some(to) = target(s) else {
                    let _ = call.reply.send(cr::result_no_running());
                    return;
                };
                if s.cred.is_none() {
                    match &to {
                        Deliver::Job(j) if !j.in_shell.load(std::sync::atomic::Ordering::SeqCst) => {
                            if j.prompt_answered() && crate::acp::job_prompt(j).is_some() {
                                let _ = call.reply.send(Refusal::Answered.result());
                                return;
                            }
                        }
                        _ => {
                            if prompt_answered(s) && prompt_at_cursor(s).is_some() {
                                let _ = call.reply.send(Refusal::Answered.result());
                                return;
                            }
                        }
                    }
                }
                if let Some(c) = s.cred.as_mut() {
                    let same = match (&c.deliver, &to) {
                        (Deliver::Shell, Deliver::Shell) => true,
                        (Deliver::Job(a), Deliver::Job(b)) => std::sync::Arc::ptr_eq(a, b),
                        _ => false,
                    };
                    if c.owner.is_tool() || c.collect || !same {
                        let _ = call.reply.send(cr::result_error("Another secure prompt is already open."));
                        return;
                    }
                    c.owner = Owner::Acp { reply: call.reply };
                    c.submit = spec.submit;
                    c.target = spec.target.clone().or(c.target.take());
                    return;
                }
                let id = s.cred_next;
                s.cred_next += 1;
                let mut card = Card::from_ask(id, &spec, now);
                card.owner = Owner::Acp { reply: call.reply };
                let prompt = match &to {
                    Deliver::Job(j) => crate::acp::job_prompt(j),
                    Deliver::Shell => prompt_at_cursor(s),
                };
                if let Some(d) = prompt {
                    card.prompt = d.prompt.clone();
                    card.tool = d.tool.to_string();
                }
                card.seen_output = s.term.last_output;
                card.deliver = to;
                self.cred_open(sid, card);
            }
            "request_credentials" => {
                let spec = match cr::parse_request(&call.args) {
                    Ok(x) => x,
                    Err(e) => {
                        let _ = call.reply.send(cr::result_error(&e));
                        return;
                    }
                };
                if s.cred.is_some() {
                    let _ = call.reply.send(cr::result_error("A secure prompt is already open: answer the waiting command with ask_secret instead."));
                    return;
                }
                let id = s.cred_next;
                s.cred_next += 1;
                let mut card = Card::from_request(id, &spec, now);
                card.owner = Owner::Acp { reply: call.reply };
                self.cred_open(sid, card);
            }
            "send_secret" => {
                let Some(submit) = cr::Submit::parse(call.args["submit"].as_str().unwrap_or("")) else {
                    let _ = call.reply.send(cr::result_error("Unknown submit: use enter, none or eof."));
                    return;
                };
                let handle = call.args["handle"].as_str().unwrap_or("").to_string();
                let Some(entry) = s.cred_store.get(&handle, now) else {
                    let _ = call.reply.send(cr::result_error("Unknown or expired handle. Collect it again with request_credentials."));
                    return;
                };
                let kind = entry.kind;
                let Some(to) = target(s) else {
                    let _ = call.reply.send(cr::result_no_running());
                    return;
                };
                if let Some(why) = refuse_typing(s, &to, kind) {
                    let _ = call.reply.send(why.result());
                    return;
                }
                let Some(entry) = s.cred_store.get(&handle, now) else { return };
                let bytes = entry.value.typed_bytes(submit);
                let same = s.cred.as_ref().is_some_and(|c| {
                    !c.owner.is_tool()
                        && !c.collect
                        && match (&c.deliver, &to) {
                            (Deliver::Shell, Deliver::Shell) => true,
                            (Deliver::Job(a), Deliver::Job(b)) => std::sync::Arc::ptr_eq(a, b),
                            _ => false,
                        }
                });
                if same {
                    finish_card(ctx, s, Finish::Gone(String::new()), now);
                }
                if let Some(j) = card_job(s, &to) {
                    j.mark_answered();
                }
                let ok = deliver(s, &to, bytes);
                if !is_hidden(&to) {
                    s.cred_handled = s.term.last_output;
                }
                s.cred_last = Some((now, "send_secret".into()));
                let _ = call.reply.send(if ok { cr::result_sent() } else { cr::result_no_running() });
            }
            other => {
                let _ = call.reply.send(cr::result_error(&format!("There is no tool called {other}.")));
            }
        }
        ctx.request_repaint();
    }

    /// The AI input's Send: a password typed there while a card waits goes into the
    /// card instead (never to the AI); obvious secrets in a message are redacted.
    pub(crate) fn send_chat_input(&mut self, sid: u64, mut text: String, ctx: &egui::Context) {
        let Some(s) = self.session_mut(sid) else { return };
        let into_card = s.cred.as_ref().is_some_and(|c| !c.collect && c.awaiting.is_none() && c.current().is_some_and(|f| f.kind.is_secret())) && cr::looks_like_secret_input(&text);
        if into_card {
            let c = s.cred.as_mut().unwrap();
            let step = c.step;
            c.fields[step].value = Secret::from_string(std::mem::take(&mut text));
            c.focus = true;
            forget_composer_history(ctx, sid);
            s.term.jump_to_live();
            self.toast_info(ctx, "Moved to the password field. It was not sent to the AI.");
            return;
        }
        let trimmed = text.trim().to_string();
        let out = match cr::redact_typed(&trimmed) {
            Some(red) => {
                cr::wipe(&mut text);
                forget_composer_history(ctx, sid);
                self.toast_info(ctx, "Left out what looked like a password or token. Secrets are asked for in a secure field instead.");
                red
            }
            None => trimmed,
        };
        self.send_chat(sid, out, ctx);
    }
}

/// A coding agent's send_input, with the built-in agent's rules. Ok(true): into its own
/// command; Ok(false): into something else that runs in the terminal.
fn type_input(s: &mut Session, to: Option<Deliver>, call: &crate::acp::CredCall) -> Result<bool, String> {
    let (text, key) = (call.args["text"].as_str().unwrap_or(""), call.args["key"].as_str().unwrap_or(""));
    if s.cred.is_some() {
        return Err("the person is entering credentials in TermAI's secure prompt for the running command. Wait for it with command_output.".into());
    }
    if cr::contains_secret(text) || s.cred_store.holds_value_in(text) {
        return Err("that text is a secret the person entered. Use send_secret with its handle (or ask_secret); never type secrets with send_input.".into());
    }
    let bytes = if !key.is_empty() {
        crate::app::key_bytes(key).ok_or_else(|| format!("unknown key {key}. Keys: ctrl_c, ctrl_d, ctrl_z, enter, escape, tab, up, down, q, y, n, space."))?.to_vec()
    } else if !text.is_empty() {
        if text.chars().any(|c| c.is_control() && c != '\t') {
            return Err("text cannot contain newlines or control characters; send one line at a time or use key for control keys (ctrl_c, ctrl_d, ctrl_z, enter, escape, tab).".into());
        }
        let mut b = text.as_bytes().to_vec();
        if call.args["enter"].as_bool() != Some(false) {
            b.push(b'\r');
        }
        b
    } else {
        return Err("give text or a key.".into());
    };
    let to = to.ok_or("nothing is running to type into. Start a command with run_command.")?;
    let sent = match &to {
        Deliver::Job(j) if !j.in_shell.load(std::sync::atomic::Ordering::SeqCst) => j.send_input(bytes),
        _ => s.handle.cmd.send(SessionCmd::Data(bytes)).is_ok(),
    };
    if sent { Ok(call.job.is_some()) } else { Err("the program is no longer running.".into()) }
}

/// Clears the AI input's undo history (it holds copies of what was typed).
fn forget_composer_history(ctx: &egui::Context, sid: u64) {
    let id = crate::ai_bar::chat_id(sid);
    if let Some(mut st) = egui::TextEdit::load_state(ctx, id) {
        st.clear_undoer();
        st.store(ctx, id);
    }
}

/// `--demo cred-sudo | cred-git | cred-passphrase | cred-tool | cred-multi`: a command
/// waiting at a credential prompt, with the secure card.
pub fn demo(app: &mut App, ctx: &egui::Context, which: &str) {
    use crate::ai::ToolCall;
    use crate::ai_panel::DemoTerm;
    use crate::app::{AgentRun, Running, Step};
    use crate::term::Anchor;
    use serde_json::json;
    app.open_demo_session(ctx);
    app.vault.settings.ai.agent_engine = "builtin".into();
    app.vault.settings.ai.openai_model = "claude-opus-5-5".into();
    app.vault.settings.ai.autonomy = "safe".into();
    let now = ctx.input(|i| i.time);
    let host_id = app.sessions.last().and_then(|s| s.host_id.clone()).unwrap_or_default();
    let Some(s) = app.sessions.last_mut() else { return };
    s.error_hint = None;
    s.suggestion = None;
    s.chat.clear();
    s.acp = None;
    s.acp_name.clear();
    let history = std::mem::take(&mut s.term.view.history);
    s.term = crate::term::Terminal::new(120, 32, 1000);
    s.term.view.history = history;
    let mut d = DemoTerm { t: &mut s.term, clock: 1.0 };
    d.t.feed(b"Welcome to Ubuntu 24.04.1 LTS (GNU/Linux 6.8.0-45-generic x86_64)\r\n\r\n  System load:  0.42               Processes:             141\r\n  Memory usage: 61%                IPv4 address for eth0: 10.0.1.11\r\n\r\n", 0.0);
    let df = d.run("df -h /", "Filesystem      Size  Used Avail Use% Mounted on\n/dev/sda1        39G   34G  5.0G  87% /\n", 0, 0.04, false);
    let at = |item: ChatItem, b: u64| ChatItem { anchor: Some(Anchor::Block(b)), ..item };
    let step = |id: &str, name: &str, args: serde_json::Value, state: StepState, exit: Option<i32>, secs: f64, result: &str| {
        let mut st = Step::new(ToolCall { id: id.into(), name: name.into(), args });
        st.state = state;
        st.exit = exit;
        st.secs = secs;
        st.result = (!result.is_empty()).then(|| result.to_string());
        ChatItem::of(ItemKind::Step(Box::new(st)))
    };
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(40);
    let mut card: Option<Card> = None;
    match which {
        "cred-sudo" => {
            // The agent's `sudo apt` waits at sudo's prompt: paused, the card asks.
            s.agent_mode = true;
            s.chat.push(at(ChatItem::user("Install the pending security updates on web-01".into()), df));
            let cmd = "sudo apt-get update && sudo apt-get upgrade -y --only-upgrade";
            let mut d = DemoTerm { t: &mut s.term, clock: now - 3.0 };
            let b = d.start(cmd, "[sudo] password for deploy: ", true);
            let mut item = at(step("s1", "run_command", json!({"command": cmd, "wait_seconds": 300, "description": "Install pending updates"}), StepState::Working, None, 0.0, ""), df);
            item.text = "I'll refresh the package lists and install what's pending.".into();
            item.block = Some(b);
            s.chat.push(item);
            let idx = s.chat.len() - 1;
            s.agent = Some(AgentRun {
                steps: 1,
                capturing: Some(Capture { mark: s.term.mark(), began: now - 3.0, until: now + 297.0, item: idx }),
                running: Some(Running { command: cmd.into(), exits: s.term.exits, marker: true, began: now - 3.0 }),
                ..AgentRun::new(String::new())
            });
            if let Some(det) = prompt_at_cursor(s) {
                let mut c = Card::from_detected(1, det, now, s.term.last_output);
                c.remember_as = Some(cr::account(&host_id, "sudo", Some("deploy"), "sudo"));
                c.saved = Some(Saved { account: format!("host:{host_id}"), label: "Use saved password for deploy@web-01".into() });
                card = Some(c);
            }
            crate::ai_bar::focus_shell(s);
            crate::ai_bar::demo_busy_for(ctx, s.id, 3.0);
        }
        "cred-git" => {
            // The person's own `git push` asks for the GitHub username (plain field).
            s.agent_mode = false;
            let mut d = DemoTerm { t: &mut s.term, clock: 3.0 };
            let st = d.run("cd /srv/app && git status -sb", "## main...origin/main [ahead 2]\n", 0, 0.1, false);
            let _ = st;
            let mut d = DemoTerm { t: &mut s.term, clock: now - 2.0 };
            d.start("git push origin main", "Username for 'https://github.com': ", false);
            if let Some(det) = prompt_at_cursor(s) {
                let mut c = Card::from_detected(1, det, now, s.term.last_output);
                c.remember_as = Some(cr::account(&host_id, "git", None, "git:https://github.com:username"));
                c.fields[0].value = Secret::from_string("deploy-bot".into());
                card = Some(c);
            }
            crate::ai_bar::focus_shell(s);
        }
        "cred-passphrase" => {
            // An SSH key's passphrase: masked, "Remember" switched on.
            s.agent_mode = false;
            let mut d = DemoTerm { t: &mut s.term, clock: now - 2.0 };
            d.start("ssh -i ~/.ssh/id_ed25519 backup@db-primary 'pg_dumpall | gzip > /backups/all.sql.gz'", "Enter passphrase for key '/home/deploy/.ssh/id_ed25519': ", false);
            if let Some(det) = prompt_at_cursor(s) {
                let mut c = Card::from_detected(1, det, now, s.term.last_output);
                c.remember_as = Some(cr::account(&host_id, "ssh-key", None, "key:/home/deploy/.ssh/id_ed25519"));
                c.remember = true;
                c.fields[0].value = Secret::from_string("correct horse battery".into());
                card = Some(c);
            }
            crate::ai_bar::focus_shell(s);
        }
        "cred-tool" => {
            // The agent asked for the sudo password with ask_secret earlier (a compact
            // row), and now asks for a MySQL password the same way.
            s.agent_mode = true;
            s.chat.push(at(ChatItem::user("Check that the app's database on db-primary is reachable and list its databases".into()), df));
            let mut d = DemoTerm { t: &mut s.term, clock: 3.0 };
            let b1 = d.run("sudo systemctl is-active mysql", "[sudo] password for deploy: \nactive\n", 0, 2.4, true);
            let mut i1 = at(step("t1", "run_command", json!({"command": "sudo systemctl is-active mysql"}), StepState::Done, Some(0), 2.4, "Finished, exit code 0"), df);
            i1.block = Some(b1);
            s.chat.push(i1);
            s.chat.push(at(step("t2", "ask_secret", json!({"kind": "password", "label": "the sudo password for deploy", "target": "deploy@web-01"}), StepState::Done, None, 4.1, "{\"status\":\"entered\"}\nFinished, exit code 0"), b1));
            let cmd = "mysql -u admin -p -h db-primary -e 'SHOW DATABASES'";
            let mut d = DemoTerm { t: &mut s.term, clock: now - 2.0 };
            let b2 = d.start(cmd, "Enter password: ", true);
            let mut i3 = at(step("t3", "run_command", json!({"command": cmd}), StepState::StillRunning, None, 1.2, "Still running"), b1);
            i3.text = "MySQL is up. Connecting as admin to list the databases.".into();
            i3.block = Some(b2);
            s.chat.push(i3);
            s.chat.push(at(step("t4", "ask_secret", json!({"kind": "password", "label": "MySQL password for admin on db-primary", "target": "mysql:admin@db-primary"}), StepState::Working, None, 0.0, ""), b2));
            let idx = s.chat.len() - 1;
            s.agent = Some(AgentRun { steps: 2, running: Some(Running { command: cmd.into(), exits: s.term.exits, marker: true, began: now - 2.0 }), ..AgentRun::new(String::new()) });
            let spec = cr::parse_ask(&json!({"kind": "password", "label": "MySQL password for admin on db-primary", "target": "mysql:admin@db-primary"})).unwrap();
            let mut c = Card::from_ask(1, &spec, now);
            c.owner = Owner::Builtin { item: idx };
            c.prompt = "Enter password:".into();
            c.remember_as = cr::tool_account(&host_id, "mysql:admin@db-primary", Kind::Password);
            card = Some(c);
            crate::ai_bar::focus_shell(s);
            crate::ai_bar::demo_busy_for(ctx, s.id, 9.0);
        }
        "cred-multi" => {
            // request_credentials: username and token in one card, before `docker login`.
            s.agent_mode = true;
            s.chat.push(at(ChatItem::user("Push the new app image to ghcr.io/acme/app".into()), df));
            let mut d = DemoTerm { t: &mut s.term, clock: 3.0 };
            let b1 = d.run("docker build -t ghcr.io/acme/app:1.8.2 .", "Successfully built 3f2c1a9e5b7d\nSuccessfully tagged ghcr.io/acme/app:1.8.2\n", 0, 41.0, true);
            let mut i1 = at(step("m1", "run_command", json!({"command": "docker build -t ghcr.io/acme/app:1.8.2 ."}), StepState::Done, Some(0), 41.0, "Finished"), df);
            i1.block = Some(b1);
            s.chat.push(i1);
            DemoTerm { t: &mut s.term, clock: 50.0 }.prompt();
            let args = json!({"label": "Sign in to the GitHub container registry", "target": "ghcr.io", "fields": [
                {"id": "user", "kind": "username", "label": "GitHub username"},
                {"id": "token", "kind": "token", "label": "Personal access token (write:packages)"}
            ]});
            let mut i2 = at(step("m2", "request_credentials", args.clone(), StepState::Working, None, 0.0, ""), b1);
            i2.text = "Built. Pushing needs a registry login first.".into();
            s.chat.push(i2);
            let idx = s.chat.len() - 1;
            s.agent = Some(AgentRun { steps: 1, ..AgentRun::new(String::new()) });
            let spec = cr::parse_request(&args).unwrap();
            let mut c = Card::from_request(1, &spec, now);
            c.owner = Owner::Builtin { item: idx };
            c.fields[0].value = Secret::from_string("deploy-bot".into());
            card = Some(c);
            crate::ai_bar::focus_shell(s);
            crate::ai_bar::demo_busy_for(ctx, s.id, 5.0);
        }
        _ => {}
    }
    for c in &mut s.chat {
        c.at = Some(then);
    }
    if let Some(mut c) = card {
        c.anchor = Some(card_anchor(s));
        c.focus = true;
        s.cred_next = 2;
        s.cred_handled = -1.0;
        s.cred = Some(Box::new(c));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{self, ToolCall};
    use crate::app::{AgentRun, AiPurpose};
    use crate::workspace::Act;
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    const PROMPT: &str = "\x1b]133;A\x07deploy@web-01:~$ \x1b]133;B\x07";

    /// A test window: one connected SSH-like session whose keystrokes can be read, an
    /// AI service on a local port that records every request body and answers "Done.".
    struct T {
        app: App,
        ctx: egui::Context,
        sid: u64,
        rx: tokio::sync::mpsc::UnboundedReceiver<SessionCmd>,
        t: f64,
        bodies: Arc<Mutex<Vec<String>>>,
    }

    fn fake_ai() -> (String, Arc<Mutex<Vec<String>>>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let bodies = Arc::new(Mutex::new(vec![]));
        let b2 = bodies.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { break };
                let mut req = Vec::new();
                let mut buf = [0u8; 8192];
                s.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
                loop {
                    let text = String::from_utf8_lossy(&req).to_string();
                    if let Some(end) = text.find("\r\n\r\n") {
                        let len = text[..end].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                        if req.len() >= end + 4 + len {
                            break;
                        }
                    }
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => req.extend_from_slice(&buf[..n]),
                    }
                }
                let body = r#"{"choices":[{"finish_reason":"stop","message":{"content":"Done."}}]}"#;
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                let text = String::from_utf8_lossy(&req).to_string();
                b2.lock().unwrap().push(text.split_once("\r\n\r\n").map(|x| x.1.to_string()).unwrap_or_default());
            }
        });
        (format!("http://127.0.0.1:{port}/v1"), bodies)
    }

    impl T {
        fn new() -> T {
            let ctx = egui::Context::default();
            let opts = crate::Options { demo: Some("test".into()), ..Default::default() };
            let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), opts);
            let (url, bodies) = fake_ai();
            app.vault.settings.ai.openai_base_url = url;
            app.vault.settings.ai.autonomy = "full".into();
            app.vault.settings.ai.agent_engine = "builtin".into();
            let (cmd, rx) = tokio::sync::mpsc::unbounded_channel();
            let (_tx, events) = std::sync::mpsc::channel();
            let handle = crate::session::SessionHandle { cmd, events, ssh: Arc::new(Mutex::new(None)), remote_forwards: Arc::new(Mutex::new(std::collections::HashMap::new())) };
            let sid = app.new_id();
            let host = app.vault.hosts[0].id.clone();
            let mut s = Session::new(sid, "web-01".into(), Some(host), "ubuntu".into(), false, handle, 1000);
            s.status = Status::Connected;
            s.agent_mode = true;
            app.sessions.push(s);
            let mut t = T { app, ctx, sid, rx, t: 0.0, bodies };
            t.frame(0.5);
            t.feed(PROMPT);
            t
        }
        fn s(&mut self) -> &mut Session {
            let sid = self.sid;
            self.app.session_mut(sid).unwrap()
        }
        fn feed(&mut self, text: &str) {
            let t = self.t;
            self.s().term.feed(text.as_bytes(), t);
        }
        /// One frame at app time `t`: detection, then the agent loop.
        fn frame(&mut self, t: f64) {
            self.t = t;
            let mut out = self.ctx.run_ui(egui::RawInput { time: Some(t), ..Default::default() }, |_| {});
            out.textures_delta.clear();
            self.app.cred_tick(&self.ctx);
            self.app.agent_tick(&self.ctx);
        }
        /// Frames every 0.25 s up to `until`.
        fn run_to(&mut self, until: f64) {
            while self.t + 0.25 <= until {
                let t = self.t + 0.25;
                self.frame(t);
            }
        }
        /// What reached the program: ("secret" | "data", bytes).
        fn typed(&mut self) -> Vec<(&'static str, Vec<u8>)> {
            let mut out = vec![];
            while let Ok(c) = self.rx.try_recv() {
                match c {
                    SessionCmd::Secret(b) => out.push(("secret", b)),
                    SessionCmd::Data(b) => out.push(("data", b)),
                    _ => {}
                }
            }
            out
        }
        /// The person types into the card's current field (or field `i` when collecting).
        fn fill(&mut self, i: usize, v: &str) {
            let c = self.s().cred.as_mut().expect("a card");
            c.fields[i].value = Secret::from_string(v.to_string());
        }
        fn act(&mut self, a: CredAct) {
            let (sid, ctx) = (self.sid, self.ctx.clone());
            self.app.cred_act(sid, a, &ctx);
        }
        fn tool(&mut self, name: &str, args: serde_json::Value) -> usize {
            let (sid, ctx) = (self.sid, self.ctx.clone());
            self.app.agent_act(sid, String::new(), ToolCall { id: format!("call-{name}-{}", self.t), name: name.into(), args }, &ctx);
            self.s().chat.len() - 1
        }
        fn step(&mut self, i: usize) -> crate::app::Step {
            match &self.s().chat[i].kind {
                ItemKind::Step(st) => (**st).clone(),
                _ => panic!("not a step"),
            }
        }
        /// A command the AI runs in the terminal, still running, its output so far.
        fn start(&mut self, cmd: &str, out: &str) {
            self.start_own(cmd, out);
            if let Some(b) = self.s().term.blocks.last_mut().filter(|b| b.running()) {
                b.ai = true;
            }
        }
        /// The person's own command, typed in the shell.
        fn start_own(&mut self, cmd: &str, out: &str) {
            self.feed(&format!("{cmd}\r\n\x1b]133;C\x07{out}"));
        }
        fn agent(&mut self) {
            self.s().agent = Some(AgentRun::new(String::new()));
        }
        fn everything_the_ai_could_read(&mut self) -> String {
            let s = self.s();
            let mut all: Vec<String> = s.chat.iter().map(|c| format!("{} {}", c.text, match &c.kind {
                ItemKind::Step(st) => format!("{} {} {}", st.result.clone().unwrap_or_default(), st.output, st.call.args),
                _ => String::new(),
            })).collect();
            all.extend(App::chat_history_items(&s.chat, true).into_iter().map(|m| m.text));
            // What goes to the AI of the screen (App::ai_context, the ACP preamble).
            all.push(cr::redact(&s.term.context_text(200, 100_000)).into_owned());
            all.join("\n")
        }
    }

    /// An attachment the service refused is struck from its prompt and never sent again,
    /// so the conversation carries on (attach.rs).
    #[test]
    fn an_attachment_the_model_refused_leaves_the_conversation() {
        let mut t = T::new();
        let a = crate::attach::Attachment::build("scan.bin".into(), vec![0, 1, 2, 3], false);
        let id = a.id.clone();
        let mut prompt = crate::app::ChatItem::user("what is this?".into());
        prompt.files = vec![a];
        t.s().chat.push(prompt);
        assert_eq!(App::chat_history(t.s())[0].media.len(), 1);
        t.app.ai_jobs.insert(99, (t.sid, AiPurpose::Chat));
        let reply = ai::Reply { ticket: 99, result: Ok(ai::Answer { text: "I couldn't read that file.".into(), dropped: vec![id], ..Default::default() }) };
        let ctx = t.ctx.clone();
        t.app.handle_ai_reply(reply, &ctx);
        let s = t.s();
        assert_eq!(s.chat[0].files[0].dropped.as_deref(), Some(crate::attach::UNREADABLE));
        assert!(s.chat.iter().any(|c| matches!(c.kind, ItemKind::Notice) && c.text.starts_with("scan.bin couldn't be read by ")));
        let h = App::chat_history(s);
        assert!(h[0].media.is_empty() && h[0].text.contains("[Attachment \"scan.bin\" (application/octet-stream) was removed"), "{}", h[0].text);
    }

    /// A coding agent that fails on an attachment is ended with the attachment taken
    /// out: its own history still holds it, so only a new agent can carry on.
    #[test]
    fn a_coding_agent_restarts_without_the_attachment_it_could_not_read() {
        let mut t = T::new();
        let a = crate::attach::Attachment::build("scan.bin".into(), vec![0, 1, 2, 3], false);
        let s = t.s();
        s.acp_media = vec![a.id.clone()];
        s.acp_name = "Claude Code".into();
        s.acp_prompted = true;
        s.thinking = true;
        let mut prompt = crate::app::ChatItem::user("what is this?".into());
        prompt.files = vec![a];
        s.chat.push(prompt);
        crate::app::acp_scrub(s);
        assert!(s.chat[0].files[0].dropped.is_some());
        assert!(s.acp.is_none() && !s.acp_prompted && !s.thinking && s.acp_media.is_empty());
        assert_eq!(s.chat.last().unwrap().text, "scan.bin couldn't be read by Claude Code and was removed from this conversation.");
        // The new agent's recap says it was never read.
        assert!(crate::threads::recap(&s.chat, 4000).contains("scan.bin (removed, not read)"));
    }

    #[test]
    fn agent_pauses_at_a_password_prompt_and_never_sees_the_password() {
        let mut t = T::new();
        t.agent();
        let i = t.tool("run_command", json!({"command": "sudo apt update", "wait_seconds": 5}));
        assert_eq!(t.typed(), vec![("data", b" sudo apt update\r".to_vec())]);
        t.frame(1.0);
        t.start("sudo apt update", "[sudo] password for deploy: ");
        t.run_to(1.6);
        let c = t.s().cred.as_ref().expect("the card is up");
        assert_eq!(c.title, "sudo needs your password");
        assert!(!c.owner.is_tool());
        // Long past the step's 5 s: no "still running" report, no request to the AI.
        t.run_to(30.0);
        assert_eq!(t.step(i).state, StepState::Working);
        assert!(t.app.ai_jobs.is_empty(), "the agent waits while the person answers");
        // A model reply meanwhile ("Let me check:") is not nudged.
        t.app.ai_jobs.insert(99, (t.sid, AiPurpose::Chat));
        let reply = ai::Reply { ticket: 99, result: Ok(ai::Answer { text: "Let me check the output:".into(), thinking: String::new(), usage: None, notes: vec![], secs: 0.0, calls: vec![], dropped: vec![] }) };
        let ctx = t.ctx.clone();
        t.app.handle_ai_reply(reply, &ctx);
        assert!(!t.s().chat.iter().any(|c| matches!(c.kind, ItemKind::Nudge)));
        t.s().agent.as_mut().unwrap().resume_after_cred = None;
        // The person enters it: straight to the program, then the agent hears a note.
        t.fill(0, "Hunter2-Secret!");
        t.act(CredAct::Submit);
        assert_eq!(t.typed(), vec![("secret", b"Hunter2-Secret!\r".to_vec())]);
        assert!(t.s().cred.is_none());
        // The program echoes it by mistake, finishes, the prompt comes back.
        t.feed("\r\nHit:1 http://archive.ubuntu.com noble InRelease Hunter2-Secret!\r\n\x1b]133;D;0\x07");
        t.feed(PROMPT);
        t.run_to(31.5);
        let st = t.step(i);
        assert_eq!(st.state, StepState::Done);
        let r = st.result.unwrap();
        assert!(r.contains("[TermAI: the person entered the password at the 'sudo' prompt]"), "{r}");
        assert!(!r.contains("Hunter2-Secret!") && r.contains(cr::REDACTED), "{r}");
        assert!(!t.everything_the_ai_could_read().contains("Hunter2-Secret!"));
        // The request that went to the AI service.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while t.bodies.lock().unwrap().is_empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let bodies = t.bodies.lock().unwrap().clone();
        assert!(!bodies.is_empty(), "the agent carried on");
        assert!(bodies.iter().all(|b| !b.contains("Hunter2-Secret!")));
        assert!(bodies.iter().any(|b| b.contains("the person entered the password")));
    }

    /// A coding agent in the session, with a command on a channel of its own.
    fn hidden(t: &mut T, command: &str, output: &str) -> (Arc<crate::acp::Job>, tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>) {
        let c = crate::acp::AcpClient::idle();
        let (job, rx) = c.add_hidden_job(command, output);
        t.s().acp = Some(c);
        (job, rx)
    }

    fn pause(ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }

    /// A coding agent's hidden command gets the card too, without the agent asking: the
    /// password goes to that command, a wrong one asks again, and the terminal gets nothing.
    #[test]
    fn hidden_commands_get_the_card_by_themselves() {
        let mut t = T::new();
        let (job, mut rx) = hidden(&mut t, "sudo apt update", "[sudo] password for deploy: ");
        pause(500);
        t.run_to(1.0);
        let c = t.s().cred.as_ref().expect("a card");
        assert_eq!(c.prompt.trim(), "[sudo] password for deploy:");
        assert!(matches!(&c.deliver, Deliver::Job(j) if Arc::ptr_eq(j, &job)));
        assert!(job.card.load(std::sync::atomic::Ordering::SeqCst));
        t.s().cred.as_mut().unwrap().fields[0].value = Secret::from_string("wrong-Pw1".into());
        t.act(CredAct::Submit);
        assert_eq!(rx.try_recv().unwrap(), b"wrong-Pw1\r");
        assert!(t.s().cred.is_none() && !job.card.load(std::sync::atomic::Ordering::SeqCst));
        pause(500);
        t.run_to(2.0);
        assert!(t.s().cred.is_none(), "the same prompt isn't asked twice");
        job.push("\nSorry, try again.\n[sudo] password for deploy: ");
        pause(500);
        t.run_to(3.0);
        assert!(t.s().cred.as_ref().unwrap().error.is_some());
        t.act(CredAct::Cancel);
        assert_eq!(rx.try_recv().unwrap(), [3]);
        assert!(t.typed().is_empty(), "nothing reached the terminal");
        let said = job.output_for_agent();
        assert!(said.contains("the person entered the password") && said.contains("declined") && !said.contains("wrong-Pw1"), "{said}");
        // Switched off in the settings: no card.
        job.push("\n[sudo] password for deploy: ");
        t.app.vault.settings.detect_password_prompts = false;
        pause(500);
        t.run_to(4.0);
        assert!(t.s().cred.is_none());
    }

    #[test]
    fn coding_agents_type_and_ask_by_the_same_rules() {
        let mut t = T::new();
        let (job, mut rx) = hidden(&mut t, "apt install x", "Continue? [Y/n] ");
        let call = |t: &mut T, tool: &str, args: serde_json::Value| {
            let (tx, back) = std::sync::mpsc::channel();
            let (sid, ctx) = (t.sid, t.ctx.clone());
            t.app.acp_cred_call(sid, crate::acp::CredCall { tool: tool.into(), args, job: Some(("term-1".into(), job.clone())), reply: tx }, &ctx);
            back.try_recv().ok()
        };
        assert_eq!(call(&mut t, "send_input", json!({"text": "y"})).unwrap(), "sent");
        assert_eq!(rx.try_recv().unwrap(), b"y\r");
        call(&mut t, "send_input", json!({"key": "down"}));
        assert_eq!(rx.try_recv().unwrap(), b"\x1b[B");
        for bad in [json!({}), json!({"key": "f13"})] {
            assert!(call(&mut t, "send_input", bad).unwrap().starts_with(crate::acp::NOT_SENT));
        }
        // Never a secret, and never past an open card.
        let now = t.t;
        t.s().cred_store.put("pass", Kind::Password, Secret::from_string("pw-Store-78".into()), now);
        assert!(call(&mut t, "send_input", json!({"text": "echo pw-Store-78"})).unwrap().contains("is a secret"));
        call(&mut t, "ask_secret", json!({"label": "x"}));
        assert!(t.s().cred.is_some());
        assert!(call(&mut t, "send_input", json!({"text": "y"})).unwrap().contains("entering credentials"));
        assert!(rx.try_recv().is_err());
        // A question waits for the person like the built-in agent's.
        assert!(call(&mut t, "ask_user", json!({"question": "Which site?"})).unwrap().contains("next message"));
        let i = t.s().chat.len() - 1;
        assert_eq!(t.step(i).state, StepState::Asked);
        assert_eq!(crate::ai_bar::pending_approval(t.s()), Some(i));
        assert_eq!(call(&mut t, "ask_user", json!({"question": " "})), None);
    }

    #[test]
    fn send_input_is_refused_while_a_card_waits_and_for_secrets() {
        let mut t = T::new();
        t.start("sudo -v", "[sudo] password for deploy: ");
        t.run_to(1.0);
        assert!(t.s().cred.is_some());
        t.agent();
        let i = t.tool("send_input", json!({"text": "hunter2"}));
        let st = t.step(i);
        assert_eq!(st.state, StepState::Failed);
        assert!(st.result.unwrap().contains("entering credentials"));
        assert!(t.typed().is_empty(), "nothing typed");
        assert!(t.app.ai_jobs.is_empty(), "held until the card closes");
        // Cancel: Ctrl+C to the program; the held step learns it and the agent carries on.
        t.act(CredAct::Cancel);
        assert_eq!(t.typed(), vec![("data", vec![3])]);
        assert!(t.step(i).result.unwrap().contains("declined"));
        assert_eq!(t.app.ai_jobs.len(), 1);
        // A value the person entered never goes out with send_input.
        let now = t.t;
        t.s().cred_store.put("pass", Kind::Password, Secret::from_string("pw-Store-77".into()), now);
        let i = t.tool("send_input", json!({"text": "echo pw-Store-77"}));
        assert!(t.step(i).result.unwrap().contains("Not sent: that text is a secret"));
        assert!(t.typed().is_empty());
    }

    #[test]
    fn ask_secret_types_the_value_and_reports_only_a_status() {
        let mut t = T::new();
        t.agent();
        // Nothing runs: an error, no card.
        let i = t.tool("ask_secret", json!({"kind": "password", "label": "sudo password"}));
        assert_eq!(t.step(i).state, StepState::Failed);
        assert!(t.step(i).result.unwrap().contains("no_running_command"));
        assert!(t.s().cred.is_none());
        t.start("docker login -u bot ghcr.io", "Password: ");
        t.run_to(1.0);
        let i = t.tool("ask_secret", json!({"kind": "token", "label": "GHCR token", "target": "ghcr.io"}));
        assert!(t.s().cred.as_ref().is_some_and(|c| c.owner.is_tool()));
        t.fill(0, "ghp_tok3n-Value");
        t.act(CredAct::Submit);
        assert_eq!(t.typed(), vec![("secret", b"ghp_tok3n-Value\r".to_vec())]);
        t.feed("\r\nLogin Succeeded\r\n");
        t.run_to(3.0);
        let r = t.step(i).result.unwrap();
        assert!(r.starts_with("{\"status\":\"entered\"}"), "{r}");
        assert!(!r.contains("ghp_tok3n-Value"));
        // Declined: Ctrl+C, and the model hears so.
        t.start("", "Password: ");
        t.run_to(4.0);
        let had = t.s().cred.as_ref().map(|c| c.id);
        let i = t.tool("ask_secret", json!({"label": "the password"}));
        assert_eq!(t.s().cred.as_ref().map(|c| c.id), had, "joined the card already showing");
        t.act(CredAct::Cancel);
        assert_eq!(t.typed(), vec![("data", vec![3])]);
        t.run_to(6.0);
        assert!(t.step(i).result.unwrap().contains("\"declined\""));
    }

    /// A secret is typed only at a prompt that hides it: never at the shell's own
    /// prompt (it would show, and run as a command), never where nothing asks, and
    /// never at a username prompt.
    #[test]
    fn a_secret_is_never_typed_without_a_password_prompt() {
        // The agent's command left a shell prompt on screen (a nested ssh shell).
        let mut t = T::new();
        t.agent();
        t.start("ssh xo", "matt@xo:~$ ");
        t.run_to(1.0);
        let i = t.tool("ask_secret", json!({"kind": "password", "label": "sudo password for matt on xo"}));
        assert!(t.s().cred.is_some());
        t.fill(0, "Sup3r-Secret-9");
        t.act(CredAct::Submit);
        assert!(t.typed().is_empty(), "nothing reaches the terminal");
        let c = t.s().cred.as_ref().expect("the card stays");
        assert!(c.error.as_deref().is_some_and(|e| e.starts_with("Not typed")));
        assert_eq!(t.step(i).state, StepState::Working);
        // The prompt shows: now it goes.
        t.feed("sudo -v\r\n[sudo] password for matt: ");
        t.run_to(2.0);
        t.act(CredAct::Submit);
        assert_eq!(t.typed(), vec![("secret", b"Sup3r-Secret-9\r".to_vec())]);
        // The prompt ends before the answer (sudo timed out): the tool's card goes.
        let mut t = T::new();
        t.agent();
        t.start("sudo -v", "[sudo] password for matt: ");
        t.run_to(1.0);
        let i = t.tool("ask_secret", json!({"kind": "password", "label": "sudo password"}));
        t.feed("\r\nsudo: timed out reading password\r\nmatt@xo:~$ ");
        t.run_to(2.0);
        assert!(t.s().cred.is_none());
        assert_eq!(t.step(i).state, StepState::Failed);
        // A program reading with typing shown (no prompt): refused.
        let mut t = T::new();
        t.agent();
        t.start("docker login -u bot --password-stdin ghcr.io", "");
        t.run_to(1.0);
        t.tool("ask_secret", json!({"kind": "token", "label": "GHCR token", "submit": "eof"}));
        t.fill(0, "ghp_tok3n-Value");
        t.act(CredAct::Submit);
        assert!(t.typed().is_empty());
        // A password never goes to a username prompt (it would show), nor a collected one.
        let mut t = T::new();
        t.agent();
        t.start("git push", "Username for 'https://github.com': ");
        t.run_to(1.0);
        let now = t.t;
        let h = t.s().cred_store.put("pass", Kind::Password, Secret::from_string("pw-Store-77".into()), now);
        let i = t.tool("send_secret", json!({"handle": h}));
        assert!(t.step(i).result.unwrap().contains("no_password_prompt"));
        assert!(t.typed().is_empty());
    }

    /// A prompt that was answered and then nothing printed (here: ssh started a
    /// full-screen program whose output went into `| head`) is not a password prompt
    /// any more, though it still shows: nothing else is typed there, and the agent is
    /// told so instead of being asked to call ask_secret.
    #[test]
    fn an_answered_prompt_does_not_take_a_second_secret() {
        let mut t = T::new();
        t.agent();
        t.start("hermes --version 2>&1 | head", "matt@172.16.0.4's password: ");
        t.run_to(1.0);
        t.tool("ask_secret", json!({"kind": "password", "label": "SSH password"}));
        t.fill(0, "Fir5t-Answer");
        t.act(CredAct::Submit);
        assert_eq!(t.typed(), vec![("secret", b"Fir5t-Answer\r".to_vec())]);
        // Nothing prints. No new card opens for the same prompt line.
        t.run_to(20.0);
        assert!(t.s().cred.is_none());
        assert!(super::prompt_answered(t.s()));
        // ask_secret again: refused before the person is asked.
        let i = t.tool("ask_secret", json!({"kind": "password", "label": "SSH password"}));
        assert_eq!(t.step(i).state, StepState::Failed);
        assert!(t.step(i).result.unwrap().contains("prompt_already_answered"));
        assert!(t.s().cred.is_none());
        // send_secret too.
        let now = t.t;
        let h = t.s().cred_store.put("pass", Kind::Password, Secret::from_string("Sec0nd-Try".into()), now);
        let i = t.tool("send_secret", json!({"handle": h}));
        assert!(t.step(i).result.unwrap().contains("prompt_already_answered"));
        assert!(t.typed().is_empty());
        // The program asks again (new output): typing is allowed again.
        t.feed("\r\nPermission denied, please try again.\r\nmatt@172.16.0.4's password: ");
        t.run_to(22.0);
        assert!(!super::prompt_answered(t.s()));
        assert!(super::refuse_typing(t.s(), &Deliver::Shell, Kind::Password).is_none());
    }

    /// sudo-rs words its prompt differently from classic sudo.
    #[test]
    fn a_sudo_rs_prompt_takes_the_password() {
        let mut t = T::new();
        t.agent();
        t.start("sudo apt install -y openjdk-21-jre-headless", "[sudo: authenticate] Password: ");
        t.run_to(1.0);
        assert_eq!(t.s().cred.as_ref().expect("the card is up").title, "sudo needs your password");
        t.tool("ask_secret", json!({"kind": "password", "label": "sudo password for matt on matchamon"}));
        t.fill(0, "Sud0-Rs-Pass");
        t.act(CredAct::Submit);
        assert_eq!(t.typed(), vec![("secret", b"Sud0-Rs-Pass\r".to_vec())]);
    }

    #[test]
    fn the_persons_own_commands_get_no_card() {
        let mut t = T::new();
        t.start_own("ssh admin@10.0.0.5", "admin@10.0.0.5's password: ");
        t.run_to(2.0);
        assert!(t.s().cred.is_none(), "plain shell: no AI card");
        t.start_own("sudo -v", "[sudo] password for deploy: ");
        t.run_to(4.0);
        assert!(t.s().cred.is_none());
    }

    #[test]
    fn heuristic_and_tool_share_one_card() {
        let mut t = T::new();
        t.start("sudo systemctl restart nginx", "[sudo] password for deploy: ");
        t.run_to(1.0);
        let id = t.s().cred.as_ref().unwrap().id;
        t.agent();
        let i = t.tool("ask_secret", json!({"kind": "password", "label": "sudo password for deploy", "target": "deploy@web-01"}));
        let c = t.s().cred.as_ref().unwrap();
        assert_eq!(c.id, id, "the same card, now answering the tool");
        assert!(matches!(c.owner, Owner::Builtin { item } if item == i));
        assert_eq!(c.title, "sudo needs your password");
        t.run_to(3.0);
        assert_eq!(t.s().cred.as_ref().map(|c| c.id), Some(id), "detection made no second card");
        t.fill(0, "s3cret-Sudo");
        t.act(CredAct::Submit);
        assert_eq!(t.typed(), vec![("secret", b"s3cret-Sudo\r".to_vec())]);
    }

    #[test]
    fn collected_credentials_give_handles_and_expire() {
        let mut t = T::new();
        t.agent();
        let i = t.tool("request_credentials", json!({"label": "Sign in to GHCR", "target": "ghcr.io", "fields": [
            {"id": "user", "kind": "username", "label": "GitHub username"},
            {"id": "pass", "kind": "token", "label": "Token"}
        ]}));
        assert!(t.s().cred.as_ref().is_some_and(|c| c.collect));
        t.fill(0, "deploy-bot");
        t.fill(1, "tok-Collected-42");
        t.act(CredAct::Submit);
        assert!(t.typed().is_empty(), "nothing is typed when collecting");
        let st = t.step(i);
        assert_eq!(st.state, StepState::Done);
        let r: serde_json::Value = serde_json::from_str(&st.result.unwrap()).unwrap();
        assert_eq!(r["values"]["user"], "deploy-bot");
        assert!(r["values"].get("pass").is_none());
        let handle = r["handles"]["pass"].as_str().unwrap().to_string();
        assert!(!r.to_string().contains("tok-Collected-42"));
        // The prompt appears; send_secret answers it (and the detected card goes away).
        t.start("docker login ghcr.io -u deploy-bot", "Password: ");
        t.run_to(1.0);
        assert!(t.s().cred.is_some());
        let i = t.tool("send_secret", json!({"handle": handle}));
        assert_eq!(t.typed(), vec![("secret", b"tok-Collected-42\r".to_vec())]);
        assert!(t.s().cred.is_none());
        t.run_to(3.0);
        let r = t.step(i).result.unwrap();
        assert!(r.starts_with("{\"status\":\"sent\"}") && !r.contains("tok-Collected-42"), "{r}");
        // A handle from another session or made up: refused.
        let i = t.tool("send_secret", json!({"handle": "cred-0000000000-pass"}));
        assert!(t.step(i).result.unwrap().contains("Unknown or expired"));
        // 15 minutes later the value is gone.
        t.feed("\r\nPassword: ");
        t.frame(t.t + cr::STORE_TTL + 1.0);
        let i = t.tool("send_secret", json!({"handle": handle}));
        assert!(t.step(i).result.unwrap().contains("Unknown or expired"));
        // New chat forgets collected values.
        let now = t.t;
        t.s().cred_store.put("x", Kind::Password, Secret::from_string("another-One".into()), now);
        let sid = t.sid;
        t.app.new_chat(sid);
        assert!(t.s().cred_store.is_empty());
    }

    #[test]
    fn username_then_password_keeps_one_card() {
        let mut t = T::new();
        t.start("git push origin main", "Username for 'https://github.com': ");
        t.run_to(1.0);
        let id = t.s().cred.as_ref().unwrap().id;
        assert_eq!(t.s().cred.as_ref().unwrap().current_kind(), Kind::Username);
        t.fill(0, "deploy-bot");
        t.act(CredAct::Submit);
        assert_eq!(t.typed(), vec![("secret", b"deploy-bot\r".to_vec())]);
        assert!(t.s().cred.as_ref().unwrap().awaiting.is_some());
        t.feed("\r\nPassword for 'https://deploy-bot@github.com': ");
        t.run_to(2.0);
        let c = t.s().cred.as_ref().unwrap();
        assert_eq!(c.id, id, "the same card asks for the password");
        assert_eq!(c.current_kind(), Kind::Password);
        assert!(c.awaiting.is_none());
        t.fill(1, "ghp_pass-Word-1");
        t.act(CredAct::Submit);
        assert_eq!(t.typed(), vec![("secret", b"ghp_pass-Word-1\r".to_vec())]);
        assert!(t.s().cred.is_none());
    }

    #[test]
    fn typing_in_the_terminal_closes_the_card_and_the_setting_turns_it_off() {
        let mut t = T::new();
        t.start("su -", "Password: ");
        t.run_to(1.0);
        assert!(t.s().cred.is_some());
        let now = t.t + 0.1;
        t.s().term.last_input = now;
        t.run_to(1.5);
        assert!(t.s().cred.is_none());
        // Not asked again for the same prompt.
        t.run_to(3.0);
        assert!(t.s().cred.is_none());
        let mut t = T::new();
        t.app.vault.settings.detect_password_prompts = false;
        t.start("su -", "Password: ");
        t.run_to(2.0);
        assert!(t.s().cred.is_none());
    }

    #[test]
    fn coding_agents_get_the_same_card() {
        let mut t = T::new();
        t.start("sudo nginx -t", "[sudo] password for deploy: ");
        t.run_to(1.0);
        let id = t.s().cred.as_ref().unwrap().id;
        let (tx, rx) = std::sync::mpsc::channel();
        let call = crate::acp::CredCall { tool: "ask_secret".into(), args: json!({"label": "sudo password"}), job: None, reply: tx };
        let (sid, ctx) = (t.sid, t.ctx.clone());
        t.app.acp_cred_call(sid, call, &ctx);
        assert_eq!(t.s().cred.as_ref().map(|c| c.id), Some(id));
        t.fill(0, "acp-Secret-5");
        t.act(CredAct::Submit);
        assert_eq!(t.typed(), vec![("secret", b"acp-Secret-5\r".to_vec())]);
        assert_eq!(rx.try_recv().unwrap(), r#"{"status":"entered"}"#);
        // A finished job: nothing to type into.
        let job = Arc::new(crate::acp::Job::default());
        job.finish(Some(0), None);
        let (tx, rx) = std::sync::mpsc::channel();
        t.app.acp_cred_call(sid, crate::acp::CredCall { tool: "ask_secret".into(), args: json!({"label": "x"}), job: Some(("term-1".into(), job)), reply: tx }, &ctx);
        assert!(rx.try_recv().unwrap().contains("no_running_command"));
        // An agent command in the shell: a detected prompt's answer becomes a note in
        // its output, and an echoed secret is redacted there.
        let job = Arc::new(crate::acp::Job::default());
        job.set_output("Hit:1 acp-Secret-5\n[sudo] password for deploy: ");
        job.note(&cr::note(Kind::Password, "sudo", Ending::Entered));
        let out = job.output_for_agent();
        assert!(!out.contains("acp-Secret-5") && out.contains("[TermAI: the person entered the password at the 'sudo' prompt]"), "{out}");
    }

    /// Typed into the card's field (real egui frames), Enter: the program gets exactly
    /// the value and Enter, and egui keeps no state for the field afterwards.
    #[test]
    fn typing_into_the_card_reaches_the_program() {
        let mut t = T::new();
        t.start("sudo -v", "[sudo] password for deploy: ");
        t.run_to(1.0);
        crate::style::apply(&t.ctx);
        let (sid, cid) = (t.sid, t.s().cred.as_ref().unwrap().id);
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1000.0, 700.0));
        let draw = |t: &mut T, events: Vec<egui::Event>, at: f64| -> Vec<Act> {
            let mut acts = vec![];
            let ctx = t.ctx.clone();
            let mut card = t.s().cred.take();
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(at), events, ..Default::default() }, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    if let Some(c) = card.as_deref_mut() {
                        crate::cred_ui::card(ui, sid, c, true, &mut acts);
                    }
                });
            });
            t.s().cred = card;
            out.textures_delta.clear();
            acts
        };
        for k in 0..3 {
            draw(&mut t, vec![], 1.1 + k as f64 * 0.05);
        }
        let id = crate::cred_ui::field_id(sid, cid, 0);
        assert!(t.ctx.memory(|m| m.has_focus(id)), "the field has the keyboard");
        draw(&mut t, vec![egui::Event::Text("Typ3d-In-Card".into())], 1.3);
        let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        let acts = draw(&mut t, vec![enter], 1.35);
        assert!(acts.iter().any(|a| matches!(a, Act::Cred(CredAct::Submit))));
        t.act(CredAct::Submit);
        assert_eq!(t.typed(), vec![("secret", b"Typ3d-In-Card\r".to_vec())]);
        assert!(egui::TextEdit::load_state(&t.ctx, id).is_none(), "the field's egui state is gone");
        assert!(!t.ctx.memory(|m| m.has_focus(id)));
    }

    #[test]
    fn hidden_job_refuse_typing_checks_prompt_state() {
        let mut t = T::new();
        // Waiting at a password prompt: allowed.
        let (job, _rx) = hidden(&mut t, "sudo apt update", "[sudo] password for deploy: ");
        let to = Deliver::Job(job.clone());
        assert_eq!(super::refuse_typing(t.s(), &to, Kind::Password), None);

        // Already answered without new output: refused (both refuse_typing and ask_secret).
        job.mark_answered();
        assert_eq!(super::refuse_typing(t.s(), &to, Kind::Password), Some(Refusal::Answered));
        let (tx, back) = std::sync::mpsc::channel();
        let (sid, ctx) = (t.sid, t.ctx.clone());
        t.app.acp_cred_call(
            sid,
            crate::acp::CredCall { tool: "ask_secret".into(), args: json!({"label": "sudo password"}), job: Some(("term-1".into(), job.clone())), reply: tx },
            &ctx,
        );
        assert!(back.try_recv().unwrap().contains("prompt_already_answered"));
        assert!(t.s().cred.is_none());

        // New output with a fresh password prompt: allowed again.
        job.push("\nSorry, try again.\n[sudo] password for deploy: ");
        assert_eq!(super::refuse_typing(t.s(), &to, Kind::Password), None);

        // Finished job: refused even though output still ends with a prompt.
        job.finish(Some(1), None);
        assert_eq!(super::refuse_typing(t.s(), &to, Kind::Password), Some(Refusal::NoPrompt));

        // Non-prompt output: refused.
        let (job2, _rx2) = hidden(&mut t, "apt install x", "Continue? [Y/n] ");
        assert_eq!(super::refuse_typing(t.s(), &Deliver::Job(job2), Kind::Password), Some(Refusal::NoPrompt));

        // Username prompt: rejects a secret, allows a username.
        let (job3, _rx3) = hidden(&mut t, "git push", "Username for 'https://github.com': ");
        let to3 = Deliver::Job(job3);
        assert_eq!(super::refuse_typing(t.s(), &to3, Kind::Password), Some(Refusal::NoPrompt));
        assert_eq!(super::refuse_typing(t.s(), &to3, Kind::Username), None);
    }

    #[test]
    fn hidden_job_send_secret_closes_card_and_preserves_shell_cred_handled() {
        let mut t = T::new();
        let (job, mut rx) = hidden(&mut t, "sudo apt update", "[sudo] password for deploy: ");
        pause(500);
        t.run_to(1.0);
        assert!(t.s().cred.as_ref().is_some_and(|c| !c.owner.is_tool() && !c.collect));
        let before_handled = t.s().cred_handled;
        assert!(t.s().term.last_output > before_handled);

        let now = t.t;
        let handle = t.s().cred_store.put("pass", Kind::Password, Secret::from_string("Hid-Secret-42".into()), now);
        let (tx, back) = std::sync::mpsc::channel();
        let (sid, ctx) = (t.sid, t.ctx.clone());
        t.app.acp_cred_call(
            sid,
            crate::acp::CredCall { tool: "send_secret".into(), args: json!({"handle": handle}), job: Some(("term-1".into(), job.clone())), reply: tx },
            &ctx,
        );
        assert_eq!(back.try_recv().unwrap(), r#"{"status":"sent"}"#);
        assert_eq!(rx.try_recv().unwrap(), b"Hid-Secret-42\r");
        assert!(t.s().cred.is_none(), "matching hidden-job auto-detected card closed");
        assert!(job.prompt_answered());
        assert_eq!(t.s().cred_handled, before_handled, "hidden job must not clobber visible shell cred_handled");

        // Submitting or cancelling a hidden-job card also leaves visible shell cred_handled intact.
        job.push("\nSorry, try again.\n[sudo] password for deploy: ");
        pause(500);
        t.run_to(2.0);
        assert!(t.s().cred.is_some());
        t.act(CredAct::Cancel);
        assert_eq!(rx.try_recv().unwrap(), [3]);
        assert_eq!(t.s().cred_handled, before_handled);
    }

    #[test]
    fn type_input_rejects_control_chars_and_allows_collected_username() {
        let mut t = T::new();
        let (job, mut rx) = hidden(&mut t, "apt install x", "Continue? [Y/n] ");
        let call = |t: &mut T, args: serde_json::Value| {
            let (tx, back) = std::sync::mpsc::channel();
            let (sid, ctx) = (t.sid, t.ctx.clone());
            t.app.acp_cred_call(sid, crate::acp::CredCall { tool: "send_input".into(), args, job: Some(("term-1".into(), job.clone())), reply: tx }, &ctx);
            back.try_recv().unwrap()
        };
        for bad in ["y\rrm -rf ~", "y\nrm -rf ~", "ls\x15rm -rf /", "ls\x08rm", "ls\x7frm", "ls\x1b[2K"] {
            let res = call(&mut t, json!({"text": bad}));
            assert!(res.starts_with(crate::acp::NOT_SENT), "should reject {bad:?}: {res}");
            assert!(rx.try_recv().is_err(), "nothing sent for {bad:?}");
        }
        // Tab is permitted in text.
        assert_eq!(call(&mut t, json!({"text": "a\tb", "enter": false})), "sent");
        assert_eq!(rx.try_recv().unwrap(), b"a\tb");

        // A collected non-secret username is allowed, while a collected secret stays blocked.
        let now = t.t;
        t.s().cred_store.put("user", Kind::Username, Secret::from_string("deploy-user".into()), now);
        t.s().cred_store.put("token", Kind::Token, Secret::from_string("tok-Secr3t-88".into()), now);
        assert_eq!(call(&mut t, json!({"text": "deploy-user"})), "sent");
        assert_eq!(rx.try_recv().unwrap(), b"deploy-user\r");
        assert!(call(&mut t, json!({"text": "echo tok-Secr3t-88"})).contains("is a secret"));
        assert!(rx.try_recv().is_err());
    }
}
