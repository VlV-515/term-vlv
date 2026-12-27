//! Interactive shells, one per pane: their processes, what runs in them and its result.

use crate::error::{AppError, Result};
use crate::scanner::{Scanner, Signal, asks};
use crate::{connection, process};
use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::{Duration, Instant};

/// Output sent but not drawn yet. Reading stops above this limit, so a
/// command that prints without end cannot fill the memory.
const MAX_PENDING: usize = 1024 * 1024;
const WATCH_EVERY: Duration = Duration::from_millis(400);
/// Silence after which a question on the last line counts as one.
const QUIET: Duration = Duration::from_millis(600);
const INTEGRATION: &str = include_str!("../shell/.zshenv");

/// A server with a session open in a pane.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Host {
    /// What the person wrote: a name of `~/.ssh/config` or an address.
    pub name: String,
    pub user: String,
    pub address: String,
    /// What to pass to `ssh` to open it again, with the same user and port.
    pub target: String,
}

impl Host {
    /// The interface makes the same text, to say which server it means.
    pub fn key(&self) -> String {
        format!("{} {}@{}", self.name, self.user, self.address)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Status {
    pub id: String,
    pub cwd: PathBuf,
    pub branch: Option<String>,
    pub command: Option<String>,
    pub waiting: bool,
    pub host: Option<Host>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    Status(Status),
    /// `code` is unknown without the zsh integration.
    Finished {
        id: String,
        command: String,
        code: Option<i32>,
        ms: u64,
        cwd: PathBuf,
        host: Option<String>,
        hidden: bool,
    },
    /// A program rang the bell or sent a notice.
    Notice {
        id: String,
        text: String,
    },
    /// The shell ended.
    Exit {
        id: String,
    },
}

/// Where the shells take their environment from. Tests use their own.
#[derive(Clone)]
pub struct Setup {
    pub shell: PathBuf,
    /// Folder with the zsh integration.
    pub integration: PathBuf,
    /// Private folder with one folder of sockets for each pane.
    pub sockets: PathBuf,
    pub env: Vec<(String, String)>,
}

impl Setup {
    /// Writes the integration in `dir` and creates the folder of the sockets.
    pub fn new(dir: &Path) -> std::io::Result<Self> {
        let integration = dir.join("shell");
        fs::create_dir_all(&integration)?;
        fs::write(integration.join(".zshenv"), INTEGRATION)?;
        let shell = std::env::var("SHELL").ok().filter(|s| s.starts_with('/')).unwrap_or_else(|| "/bin/zsh".into());
        Ok(Self { shell: shell.into(), integration, sockets: connection::sockets_folder()?, env: Vec::new() })
    }
}

#[derive(Default)]
struct Flow {
    state: Mutex<(usize, bool)>,
    changed: Condvar,
}

impl Flow {
    /// Counted before it is sent: the window can confirm it at once.
    fn sending(&self, bytes: usize) {
        self.state.lock().unwrap().0 += bytes;
    }

    fn wait(&self) {
        let mut state = self.state.lock().unwrap();
        while state.0 > MAX_PENDING && !state.1 {
            state = self.changed.wait(state).unwrap();
        }
    }

    fn drawn(&self, bytes: usize) {
        let mut state = self.state.lock().unwrap();
        state.0 = state.0.saturating_sub(bytes);
        self.changed.notify_all();
    }

    fn close(&self) {
        self.state.lock().unwrap().1 = true;
        self.changed.notify_all();
    }
}

struct Running {
    command: String,
    hidden: bool,
    since: Instant,
    /// Server where it had a session.
    host: Option<String>,
}

impl Running {
    fn new(command: String, hidden: bool) -> Self {
        Self { command, hidden, since: Instant::now(), host: None }
    }

    /// Continues something that was stopped with Control-Z.
    fn resumes(&self) -> bool {
        let command = self.command.trim_start();
        command.starts_with('%') || command.split_whitespace().next() == Some("fg")
    }
}

/// What is known about a pane.
struct Live {
    scanner: Scanner,
    /// The zsh integration answered, so the shell itself says what runs.
    integrated: bool,
    running: Option<Running>,
    /// Written when the shell is ready.
    first: Option<String>,
    cwd: PathBuf,
    host: Option<Host>,
    /// Number of the connection of `host`.
    connection: Option<u32>,
    /// Connections up to this one are of commands that ended or were stopped.
    parked: u32,
    waiting: bool,
    last_output: Instant,
    told: Option<Status>,
}

struct Session {
    master: Mutex<Box<dyn MasterPty + Send>>,
    /// One thread writes, so everything arrives in the order it was typed, and a program that
    /// does not read cannot stop the app.
    input: Sender<String>,
    shell: i32,
    flow: Arc<Flow>,
    live: Arc<Mutex<Live>>,
    sockets: PathBuf,
}

impl Session {
    /// Process group of the command in the foreground, if it is not the shell.
    fn foreground(&self) -> Option<i32> {
        self.master.lock().unwrap().process_group_leader().filter(|group| *group > 0 && *group != self.shell)
    }
}

type Sessions = Mutex<HashMap<String, Arc<Session>>>;

#[derive(Clone)]
pub struct Terminals {
    sessions: Arc<Sessions>,
    setup: Arc<Setup>,
    tell: Arc<dyn Fn(Event) + Send + Sync>,
}

fn failed(error: impl std::fmt::Display) -> AppError {
    AppError::new("terminal", error.to_string())
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize { cols: cols.max(2), rows: rows.max(1), pixel_width: 0, pixel_height: 0 }
}

pub struct Open<'a> {
    pub id: &'a str,
    pub cwd: &'a Path,
    pub size: (u16, u16),
    /// First command, run as if the person had typed it.
    pub run: Option<String>,
}

impl Terminals {
    pub fn new(setup: Setup, tell: impl Fn(Event) + Send + Sync + 'static) -> Self {
        let terminals = Self { sessions: Arc::default(), setup: Arc::new(setup), tell: Arc::new(tell) };
        let (sessions, tell) = (Arc::downgrade(&terminals.sessions), terminals.tell.clone());
        std::thread::spawn(move || watch(sessions, tell));
        terminals
    }

    pub fn open(&self, open: Open, output: impl Fn(Vec<u8>) + Send + 'static) -> Result<()> {
        let id = open.id.to_string();
        if self.sessions.lock().unwrap().contains_key(&id) {
            return Err(AppError::new("terminal", "already open"));
        }
        let token = uuid::Uuid::new_v4().simple().to_string();
        let sockets = self.setup.sockets.join(&token[..8]);
        connection::private_folder(&sockets)?;
        let pair = native_pty_system().openpty(size(open.size.0, open.size.1)).map_err(failed)?;
        let mut command = CommandBuilder::new(&self.setup.shell);
        command.arg("-l");
        command.cwd(open.cwd);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        command.env("TERM_PROGRAM", "term-vlv");
        command.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
        if std::env::var_os("LANG").is_none() {
            command.env("LANG", "en_US.UTF-8");
        }
        for (name, value) in &self.setup.env {
            command.env(name, value);
        }
        if self.setup.shell.file_name().is_some_and(|name| name == "zsh") {
            if let Some(folder) = command.get_env("ZDOTDIR").map(ToOwned::to_owned) {
                command.env("TERM_VLV_ZDOTDIR", folder);
            }
            command.env("ZDOTDIR", &self.setup.integration);
            command.env("TERM_VLV_TOKEN", &token);
            command.env("TERM_VLV_MUX", &sockets);
        }
        let mut child = pair.slave.spawn_command(command).map_err(failed)?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(failed)?;
        let mut writer = pair.master.take_writer().map_err(failed)?;
        let (input, typed) = channel::<String>();
        let flow = Arc::new(Flow::default());
        let shell = child.process_id().unwrap_or(0) as i32;
        let live = Arc::new(Mutex::new(Live {
            scanner: Scanner::new(&token),
            integrated: false,
            running: None,
            // A name from a backup or a server must not press keys.
            first: open.run.map(|run| run.replace(char::is_control, "")),
            cwd: open.cwd.to_path_buf(),
            host: None,
            connection: None,
            parked: 0,
            waiting: false,
            last_output: Instant::now(),
            told: None,
        }));
        let session = Session {
            master: Mutex::new(pair.master),
            input: input.clone(),
            shell,
            flow: flow.clone(),
            live: live.clone(),
            sockets: sockets.clone(),
        };
        self.sessions.lock().unwrap().insert(id.clone(), Arc::new(session));

        let (pane, answered, told) = (id.clone(), live.clone(), self.tell.clone());
        std::thread::spawn(move || {
            for text in typed {
                {
                    let mut live = answered.lock().unwrap();
                    live.last_output = Instant::now();
                    if std::mem::take(&mut live.waiting) {
                        update(&pane, &mut live, &*told);
                    }
                }
                if writer.write_all(text.as_bytes()).is_err() {
                    return;
                }
            }
        });

        let (sessions, tell) = (self.sessions.clone(), self.tell.clone());
        std::thread::spawn(move || {
            let mut buffer = vec![0; 32 * 1024];
            while let Ok(count) = reader.read(&mut buffer) {
                if count == 0 {
                    break;
                }
                flow.sending(count);
                output(buffer[..count].to_vec());
                heard(&id, &live, &input, &sockets, &buffer[..count], &*tell);
                flow.wait();
            }
            let _ = child.wait();
            // The same id may already belong to a newer shell.
            let mut sessions = sessions.lock().unwrap();
            if sessions.get(&id).is_some_and(|s| s.shell == shell) {
                sessions.remove(&id);
                drop(sessions);
                connection::close(&sockets);
                tell(Event::Exit { id });
            }
        });
        Ok(())
    }

    pub fn write(&self, id: &str, data: String) {
        if let Some(session) = self.sessions.lock().unwrap().get(id) {
            // It fails only when the shell already ended.
            let _ = session.input.send(data);
        }
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<()> {
        match self.sessions.lock().unwrap().get(id) {
            Some(session) => session.master.lock().unwrap().resize(size(cols, rows)).map_err(failed),
            None => Ok(()),
        }
    }

    pub fn drawn(&self, id: &str, bytes: usize) {
        if let Some(session) = self.sessions.lock().unwrap().get(id) {
            session.flow.drawn(bytes);
        }
    }

    /// Folder with the sockets of the servers of a pane.
    pub fn sockets(&self, id: &str) -> Option<PathBuf> {
        self.sessions.lock().unwrap().get(id).map(|s| s.sockets.clone())
    }

    /// Terminals running something other than an idle shell.
    pub fn busy(&self) -> Vec<String> {
        self.sessions.lock().unwrap().iter().filter(|(_, s)| s.foreground().is_some()).map(|(id, _)| id.clone()).collect()
    }

    /// Ends the shells and everything started from them.
    pub fn close(&self, ids: &[String]) {
        let closing: Vec<Arc<Session>> = {
            let mut sessions = self.sessions.lock().unwrap();
            ids.iter().filter_map(|id| sessions.remove(id)).collect()
        };
        let groups: Vec<i32> =
            closing.iter().flat_map(|s| s.foreground().into_iter().chain([s.shell])).filter(|g| *g > 1).collect();
        signal(&groups, libc::SIGHUP);
        signal(&groups, libc::SIGTERM);
        let sockets: Vec<PathBuf> = closing.iter().map(|s| s.sockets.clone()).collect();
        for session in &closing {
            session.flow.close();
        }
        // Closing the terminal also hangs up the foreground group.
        drop(closing);
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(1500) && groups.iter().any(|g| group_alive(*g)) {
            std::thread::sleep(Duration::from_millis(30));
        }
        signal(&groups, libc::SIGKILL);
        for folder in sockets {
            connection::close(&folder);
        }
    }

    pub fn close_all(&self) {
        let ids: Vec<String> = self.sessions.lock().unwrap().keys().cloned().collect();
        self.close(&ids);
        let _ = fs::remove_dir_all(&self.setup.sockets);
    }
}

type Tell = dyn Fn(Event) + Send + Sync;

/// Sends the status of a pane when it changed.
fn update(id: &str, live: &mut Live, tell: &Tell) {
    let status = Status {
        id: id.into(),
        cwd: live.cwd.clone(),
        branch: if live.host.is_none() { process::branch(&live.cwd) } else { None },
        command: live.running.as_ref().map(|r| r.command.clone()),
        waiting: live.waiting,
        host: live.host.clone(),
    };
    if live.told.as_ref() != Some(&status) {
        live.told = Some(status.clone());
        tell(Event::Status(status));
    }
}

fn finish(id: &str, live: &mut Live, code: Option<i32>, tell: &Tell) {
    let Some(running) = live.running.take() else { return };
    (live.host, live.connection) = (None, None);
    live.waiting = false;
    tell(Event::Finished {
        id: id.into(),
        command: running.command,
        code,
        ms: running.since.elapsed().as_millis() as u64,
        cwd: live.cwd.clone(),
        host: running.host,
        hidden: running.hidden,
    });
}

/// Reads one piece of output of a pane.
fn heard(id: &str, live: &Mutex<Live>, input: &Sender<String>, sockets: &Path, bytes: &[u8], tell: &Tell) {
    let mut live = live.lock().unwrap();
    live.last_output = Instant::now();
    live.waiting = false;
    let mut first = None;
    for signal in live.scanner.feed(bytes) {
        match signal {
            Signal::Ready { cwd } => {
                live.integrated = true;
                live.cwd = cwd.into();
                first = live.first.take();
            }
            Signal::Start { command, hidden } => {
                live.waiting = false;
                if command.trim_start().starts_with("exec ") {
                    // The new shell has no integration.
                    live.integrated = false;
                } else {
                    live.running = Some(Running::new(command, hidden));
                }
            }
            Signal::Left { connection } => {
                if live.connection == Some(connection) {
                    (live.host, live.connection) = (None, None);
                }
                connection::close_soon(sockets, connection);
            }
            Signal::End { code, cwd } => {
                finish(id, &mut live, Some(code), tell);
                live.cwd = cwd.into();
                live.parked = connection::latest(sockets).unwrap_or(live.parked);
            }
            Signal::Bell | Signal::Notice(_) if live.running.is_none() => {}
            Signal::Bell => tell(Event::Notice { id: id.into(), text: String::new() }),
            Signal::Notice(text) => tell(Event::Notice { id: id.into(), text }),
        }
    }
    if live.integrated {
        update(id, &mut live, tell);
    }
    drop(live);
    if let Some(first) = first {
        let _ = input.send(format!("{first}\r"));
    }
}

/// Finds what the output does not say: questions, servers and, without the zsh
/// integration, the folder and the program that runs.
fn watch(sessions: Weak<Sessions>, tell: Arc<Tell>) {
    loop {
        std::thread::sleep(WATCH_EVERY);
        let Some(sessions) = sessions.upgrade() else { return };
        // The list is copied: a slow disk must not stop the rest of the app.
        let open: Vec<_> = sessions.lock().unwrap().iter().map(|(id, s)| (id.clone(), s.clone())).collect();
        for (id, session) in &open {
            let mut live = session.live.lock().unwrap();
            let foreground = session.foreground();
            if !live.integrated {
                if let Some(folder) = process::folder(session.shell) {
                    live.cwd = folder;
                }
                match (foreground, live.running.is_some()) {
                    (Some(group), false) => {
                        let command = process::name(group).unwrap_or_default();
                        live.running = Some(Running::new(command, true));
                    }
                    (None, true) => finish(id, &mut live, None, &*tell),
                    _ => {}
                }
                // A shell without integration never says it is ready.
                if live.last_output.elapsed() > QUIET
                    && live.running.is_none()
                    && let Some(first) = live.first.take()
                {
                    let _ = session.input.send(format!("{first}\r"));
                }
            }
            let quiet = live.last_output.elapsed() > QUIET && !live.scanner.full_screen;
            if live.running.is_some() && quiet && !live.waiting {
                let secret = session.master.lock().unwrap().as_raw_fd().is_some_and(process::reads_secret);
                live.waiting = secret || asks(&live.scanner.line());
            }
            let parked = live.parked;
            let connection = live
                .running
                .as_ref()
                .and_then(|running| connection::latest(&session.sockets).filter(|n| *n > parked || running.resumes()));
            let changed = connection != live.connection;
            if changed {
                (live.host, live.connection) = (None, connection);
            }
            if let Some(number) = connection.filter(|_| changed) {
                let (id, live, tell, sockets) = (id.clone(), session.live.clone(), tell.clone(), session.sockets.clone());
                // `ssh` reads its configuration, which can run programs of the person.
                std::thread::spawn(move || {
                    let host = connection::server(&sockets, number);
                    let mut live = live.lock().unwrap();
                    if live.connection == Some(number) {
                        if let Some(running) = &mut live.running {
                            running.host = host.as_ref().map(|h| h.name.clone());
                        }
                        live.host = host;
                        update(&id, &mut live, &*tell);
                    }
                });
            }
            update(id, &mut live, &*tell);
        }
    }
}

fn signal(groups: &[i32], signal: i32) {
    for group in groups {
        // SAFETY: plain system call; groups are greater than 1.
        unsafe { libc::killpg(*group, signal) };
    }
}

fn group_alive(group: i32) -> bool {
    // SAFETY: signal 0 only checks that the group exists.
    unsafe { libc::killpg(group, 0) == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{PANE, Pane, Server, until};

    const ZSH: &str = "/bin/zsh";

    #[test]
    fn says_what_ran_and_how_it_ended() {
        let pane = Pane::open(ZSH, "setopt HIST_IGNORE_SPACE\nalias hi='echo from-alias'\n", None);
        pane.send("hi");
        pane.send("false");
        pane.send("print 'a;b' \\\n && cd /usr/bin");
        pane.send(" echo private");
        pane.wait_for("four commands", || pane.finished().len() == 4);
        assert!(pane.text().contains("from-alias"));
        assert_eq!(
            pane.finished(),
            [
                ("hi".into(), Some(0), false),
                ("false".into(), Some(1), false),
                ("print 'a;b' \\\n && cd /usr/bin".into(), Some(0), false),
                (" echo private".into(), Some(0), true),
            ]
        );
        pane.wait_for("folder", || pane.status().is_some_and(|s| s.cwd == Path::new("/usr/bin") && s.command.is_none()));
    }

    #[test]
    fn the_shell_keeps_the_files_and_variables_of_the_person() {
        let pane = Pane::open(ZSH, "MINE=yes\nssh() { echo my-ssh }\n", None);
        pane.send("echo \"[$MINE] [${ZDOTDIR:t}] [$TERM_VLV_TOKEN] [$(env | grep -c VLV_TOKEN)]\"; ssh x");
        let home = pane.home.path().file_name().unwrap().to_string_lossy().into_owned();
        pane.wait_for("variables", || pane.text().contains(&format!("[yes] [{home}] [] [0]")));
        pane.wait_for("own function", || pane.text().contains("my-ssh"));
    }

    #[test]
    fn runs_the_first_command_when_ready() {
        let pane = Pane::open(ZSH, "", Some("echo first-$((40 + 2))"));
        pane.wait_for("result", || pane.text().contains("first-42"));
        assert_eq!(pane.finished().len(), 1);
    }

    #[test]
    fn other_shells_work_without_integration() {
        let pane = Pane::open("/bin/sh", "", Some("echo first-$((40 + 2))"));
        pane.wait_for("result", || pane.text().contains("first-42"));
        pane.send("cd /usr/bin; sleep 1");
        pane.wait_for("program", || pane.status().is_some_and(|s| s.command.as_deref() == Some("sleep")));
        pane.wait_for("end", || pane.finished() == [("sleep".into(), None, true)]);
        pane.wait_for("folder", || pane.status().is_some_and(|s| s.cwd == Path::new("/usr/bin")));
    }

    #[test]
    fn notices_questions_and_answers() {
        let pane = Pane::open(ZSH, "", None);
        let waiting = || pane.status().is_some_and(|s| s.waiting);
        pane.send("read -s 'x?Secret here '; read 'y?Go on? (y/n) '; printf '\\a'; echo end-$x-$y");
        // `read -s` of zsh does not tell the terminal, so only the second one is certain.
        std::thread::sleep(Duration::from_millis(300));
        pane.send("one");
        pane.wait_for("question", waiting);
        pane.send("y");
        pane.wait_for("answer", || pane.text().contains("end-one-y"));
        assert!(!waiting());
        assert!(pane.events().iter().any(|e| matches!(e, Event::Notice { text, .. } if text.is_empty())));
        // A program that hides what is typed, whatever its text says.
        pane.send("stty -echo; cat >/dev/null; stty echo");
        pane.wait_for("hidden question", waiting);
        pane.terminals.write(PANE, "\u{4}".into());
        pane.wait_for("end", || pane.finished().len() == 2);
    }

    #[test]
    fn closing_ends_everything_and_exit_is_told() {
        let pane = Pane::open(ZSH, "", None);
        pane.send("sh -c 'echo $$ > pid; exec sleep 300'");
        let pid = pane.home.path().join("pid");
        pane.wait_for("process", || fs::read_to_string(&pid).is_ok_and(|p| p.ends_with('\n')));
        let pid: i32 = fs::read_to_string(pid).unwrap().trim().parse().unwrap();
        pane.wait_for("busy", || pane.terminals.busy() == [PANE]);
        let sockets = pane.sockets();
        pane.terminals.close(&[PANE.into()]);
        assert!(until(5, || !process::alive(pid)));
        assert!(!sockets.exists());
        assert!(!pane.events().iter().any(|e| matches!(e, Event::Exit { .. })), "only when the shell ends by itself");

        let pane = Pane::open(ZSH, "", None);
        pane.send("exit");
        pane.wait_for("exit", || pane.events().iter().any(|e| matches!(e, Event::Exit { .. })));
    }

    #[test]
    fn output_without_end_stops_until_it_is_drawn() {
        let home = tempfile::tempdir().unwrap();
        let mut setup = Setup::new(home.path()).unwrap();
        setup.shell = "/bin/sh".into();
        let terminals = Terminals::new(setup, |_| {});
        let count = Arc::new(Mutex::new(0));
        let copy = count.clone();
        let open = Open { id: "t", cwd: home.path(), size: (80, 24), run: Some("yes".into()) };
        terminals.open(open, move |bytes| *copy.lock().unwrap() += bytes.len()).unwrap();
        assert!(until(15, || *count.lock().unwrap() > MAX_PENDING));
        std::thread::sleep(Duration::from_millis(300));
        let stopped = *count.lock().unwrap();
        assert!(stopped < MAX_PENDING + 64 * 1024);
        terminals.drawn("t", stopped);
        assert!(until(5, || *count.lock().unwrap() > stopped));
        terminals.close_all();
    }

    #[test]
    fn knows_the_server_and_leaves_no_connection() {
        let server = Server::start();
        let pane = Pane::open(ZSH, "alias ssh='ssh -q'\n", None);
        pane.connect(&server);
        let host = pane.status().unwrap().host.unwrap();
        assert_eq!(host.name, "box");
        assert!(host.address.starts_with("127.0.0.1:"));
        assert!(connection::latest(&pane.sockets()).is_some());
        pane.send("exit");
        pane.wait_for("end", || pane.finished().len() == 1);
        pane.wait_for("local", || pane.status().is_some_and(|s| s.host.is_none() && s.command.is_none()));
        pane.wait_for("no connection", || connection::latest(&pane.sockets()).is_none());
        // The same server again, at once: a new login, not the connection that is closing.
        pane.connect(&server);
        assert_eq!(server.logins(), 2);
    }

    #[test]
    fn follows_each_connection_of_a_line_and_leaves_tunnels_alone() {
        let server = Server::start();
        let pane = Pane::open(ZSH, "", None);
        let config = server.path("config");
        // Two sessions in one line: during the second one, the server is the second.
        let ssh = |user: &str| format!("ssh -F '{}' -o 'SetEnv A={user}' box", config.display());
        pane.send(&format!("{}; echo between; sleep 2; {}", ssh("one"), ssh("two")));
        pane.wait_for("first question", || pane.status().is_some_and(|s| s.waiting));
        pane.send(crate::testing::PASSPHRASE);
        pane.wait_for("first", || pane.status().is_some_and(|s| s.host.is_some()));
        pane.send("exit");
        pane.wait_for("no server between them", || pane.status().is_some_and(|s| s.host.is_none() && s.command.is_some()));
        pane.wait_for("second question", || pane.status().is_some_and(|s| s.waiting));
        pane.send(crate::testing::PASSPHRASE);
        pane.wait_for("second", || pane.status().is_some_and(|s| s.host.is_some()));
        assert_eq!(connection::latest(&pane.sockets()), Some(2));
        pane.send("exit");
        pane.wait_for("end", || pane.finished().len() == 1);
        assert_eq!(server.logins(), 2);

        // None of these leaves something for the app to close.
        for options in ["-fN", "-N", "-qfNL 1:a:1", "-O check"] {
            pane.send(&format!("_term_vlv_shares {options} box; echo shares-{options}-$?"));
            pane.wait_for("plain ssh", || pane.text().contains(&format!("shares-{options}-1")));
        }
        for options in ["-t -p 22", "-tp22", "-o N", "-- box rm -f"] {
            pane.send(&format!("_term_vlv_shares {options} box rm -N; echo \"shares-{options}-$?\""));
            pane.wait_for("shared", || pane.text().contains(&format!("shares-{options}-0")));
        }
    }

    #[test]
    fn what_is_typed_arrives_in_order_and_names_press_no_keys() {
        let pane = Pane::open(ZSH, "", Some("echo safe-$((1 + 1))\u{3}echo bad-$((1 + 1))\r"));
        pane.wait_for("one line", || pane.text().contains("safe-2echo bad-2"));
        let long: String = (0..200).map(|n| format!("{n} ")).collect();
        for letter in format!("print -r -- ={}=\r", long.trim()).chars() {
            pane.terminals.write(PANE, letter.into());
        }
        pane.wait_for("the line", || pane.text().replace(['\r', '\n'], "").contains(&format!("={}=", long.trim())));
    }
}
