//! What the tests share: panes with a real zsh and a real OpenSSH server on 127.0.0.1.
//! They never read the files of the person nor leave this Mac.

use crate::connection;
use crate::terminal::{Event, Open, Setup, Status, Terminals};
use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tempfile::TempDir;

pub const PASSPHRASE: &str = "only-for-this-test";
pub const PANE: &str = "pane";

/// Waits for a condition; false if it never came.
pub fn until(seconds: u64, mut check: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < end {
        if check() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    check()
}

pub struct Pane {
    /// Home of the person: the shell starts here and reads its `.zshrc`.
    pub home: TempDir,
    pub terminals: Terminals,
    screen: Arc<Mutex<Vec<u8>>>,
    events: Arc<Mutex<Vec<Event>>>,
}

impl Pane {
    pub fn open(shell: &str, zshrc: &str, run: Option<&str>) -> Pane {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join(".zshrc"), format!("PS1='$ '\n{zshrc}")).unwrap();
        let mut setup = Setup::new(home.path()).unwrap();
        setup.shell = shell.into();
        setup.env = vec![
            ("HOME".into(), home.path().to_string_lossy().into_owned()),
            ("ZDOTDIR".into(), home.path().to_string_lossy().into_owned()),
            ("SSH_AUTH_SOCK".into(), String::new()),
        ];
        let events = Arc::new(Mutex::new(Vec::new()));
        let copy = events.clone();
        let terminals = Terminals::new(setup, move |event| copy.lock().unwrap().push(event));
        let screen = Arc::new(Mutex::new(Vec::new()));
        let copy = screen.clone();
        let open = Open { id: PANE, cwd: home.path(), size: (120, 30), run: run.map(Into::into) };
        let drawn = terminals.clone();
        terminals
            .open(open, move |bytes| {
                // Told from here, so no test can stop at the limit of pending output.
                let (drawn, count) = (drawn.clone(), bytes.len());
                std::thread::spawn(move || drawn.drawn(PANE, count));
                copy.lock().unwrap().extend(bytes);
            })
            .unwrap();
        let pane = Pane { home, terminals, screen, events };
        pane.wait_for("a prompt", || pane.text().contains("$ "));
        pane
    }

    pub fn send(&self, text: &str) {
        self.terminals.write(PANE, &format!("{text}\r")).unwrap();
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.screen.lock().unwrap()).into_owned()
    }

    pub fn events(&self) -> Vec<Event> {
        self.events.lock().unwrap().clone()
    }

    pub fn status(&self) -> Option<Status> {
        self.events().into_iter().rev().find_map(|event| match event {
            Event::Status(status) => Some(status),
            _ => None,
        })
    }

    /// Command, exit code and whether it is private, of each one that ended.
    pub fn finished(&self) -> Vec<(String, Option<i32>, bool)> {
        let ended = |event| match event {
            Event::Finished { command, code, hidden, .. } => Some((command, code, hidden)),
            _ => None,
        };
        self.events().into_iter().filter_map(ended).collect()
    }

    pub fn wait_for(&self, what: &str, check: impl FnMut() -> bool) {
        assert!(until(15, check), "no {what}\n{}\n{:#?}", self.text(), self.events());
    }

    pub fn sockets(&self) -> PathBuf {
        self.terminals.sockets(PANE).unwrap()
    }

    /// Logs in, answering the passphrase of the key.
    pub fn connect(&self, server: &Server) {
        self.send(&format!("ssh -F '{}' box", server.path("config").display()));
        self.wait_for("question", || self.status().is_some_and(|s| s.waiting));
        assert!(connection::socket(&self.sockets()).is_none(), "the socket must not exist before the login");
        self.send(PASSPHRASE);
        self.wait_for("server", || self.status().is_some_and(|s| s.host.is_some()));
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        self.terminals.close_all();
    }
}

pub struct Server {
    dir: TempDir,
    process: std::process::Child,
}

impl Server {
    pub fn start() -> Server {
        let dir = tempfile::Builder::new().prefix("tv-").tempdir_in("/tmp").unwrap();
        let at = |name: &str| dir.path().join(name);
        for (name, secret) in [("host", ""), ("key", PASSPHRASE)] {
            let made =
                Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-C", "test", "-N", secret, "-f"]).arg(at(name)).status();
            assert!(made.unwrap().success());
        }
        fs::copy(at("key.pub"), at("authorized")).unwrap();
        fs::create_dir(at("files")).unwrap();
        fs::write(at("files/hello.txt"), "hello").unwrap();
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let root = dir.path().display();
        let server = format!(
            "ListenAddress 127.0.0.1\nPort {port}\nHostKey {root}/host\nPidFile none\n\
             AuthorizedKeysFile {root}/authorized\nStrictModes no\nUsePAM no\n\
             PasswordAuthentication no\nKbdInteractiveAuthentication no\nLogLevel VERBOSE\n\
             Subsystem sftp internal-sftp\n"
        );
        fs::write(at("sshd_config"), server).unwrap();
        let user = Command::new("id").arg("-un").output().unwrap().stdout;
        let client = format!(
            "Host box\n  HostName 127.0.0.1\n  Port {port}\n  User {}\n  IdentityFile {root}/key\n\
             \x20 IdentitiesOnly yes\n  IdentityAgent none\n  UserKnownHostsFile {root}/known\n\
             \x20 StrictHostKeyChecking accept-new\n",
            String::from_utf8(user).unwrap().trim()
        );
        fs::write(at("config"), client).unwrap();
        let process = Command::new("/usr/sbin/sshd")
            .args(["-D", "-f"])
            .arg(at("sshd_config"))
            .arg("-E")
            .arg(at("log"))
            .stdin(Stdio::null())
            .spawn()
            .unwrap();
        let server = Server { dir, process };
        assert!(until(5, || server.log().contains("Server listening")), "{}", server.log());
        server
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub fn log(&self) -> String {
        fs::read_to_string(self.path("log")).unwrap_or_default()
    }

    pub fn logins(&self) -> usize {
        self.log().matches("Accepted publickey").count()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
