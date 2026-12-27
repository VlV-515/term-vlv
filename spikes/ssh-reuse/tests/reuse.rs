//! A real OpenSSH server on 127.0.0.1, a real zsh in a pseudo-terminal, and a key that
//! asks for its passphrase. The keys and the server last as long as each test.

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use russh_sftp::client::SftpSession;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tempfile::TempDir;
use tokio::io::AsyncWriteExt;

const PASSPHRASE: &str = "only-for-this-test";
const PROMPT: &str = "Enter passphrase";
const SHELL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/shell/term-vlv.zsh");

/// Waits for a condition; false if it never came.
fn until(seconds: u64, mut check: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < end {
        if check() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    check()
}

struct Server {
    dir: TempDir,
    process: std::process::Child,
}

impl Server {
    fn start(extra: &str) -> Server {
        // `/tmp`, not `$TMPDIR`: see `long_folders_do_not_fit`.
        let dir = tempfile::Builder::new()
            .prefix("tv-")
            .tempdir_in("/tmp")
            .unwrap();
        let at = |name: &str| dir.path().join(name);
        for (name, secret) in [("host", ""), ("key", PASSPHRASE)] {
            let made = Command::new("ssh-keygen")
                .args(["-q", "-t", "ed25519", "-C", "test", "-N", secret, "-f"])
                .arg(at(name))
                .status();
            assert!(made.unwrap().success());
        }
        fs::copy(at("key.pub"), at("authorized")).unwrap();
        fs::create_dir(at("files")).unwrap();
        fs::write(at("files/hello.txt"), "hello").unwrap();

        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let root = dir.path().display();
        fs::write(
            at("sshd_config"),
            format!(
                "ListenAddress 127.0.0.1\nPort {port}\nHostKey {root}/host\nPidFile none\n\
                 AuthorizedKeysFile {root}/authorized\nStrictModes no\nUsePAM no\n\
                 PasswordAuthentication no\nKbdInteractiveAuthentication no\nLogLevel VERBOSE\n{extra}"
            ),
        )
        .unwrap();
        let user = Command::new("id").arg("-un").output().unwrap().stdout;
        fs::write(
            at("config"),
            format!(
                "Host box\n  HostName 127.0.0.1\n  Port {port}\n  User {}\n  IdentityFile {root}/key\n\
                 \x20 IdentitiesOnly yes\n  IdentityAgent none\n  UserKnownHostsFile {root}/known\n\
                 \x20 StrictHostKeyChecking accept-new\n",
                String::from_utf8(user).unwrap().trim()
            ),
        )
        .unwrap();
        let process = Command::new("/usr/sbin/sshd")
            .arg("-D")
            .arg("-f")
            .arg(at("sshd_config"))
            .arg("-E")
            .arg(at("log"))
            .stdin(Stdio::null())
            .spawn()
            .unwrap();
        let server = Server { dir, process };
        assert!(
            until(5, || server.log().contains("Server listening")),
            "{}",
            server.log()
        );
        server
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn log(&self) -> String {
        fs::read_to_string(self.path("log")).unwrap_or_default()
    }

    fn logins(&self) -> usize {
        self.log().matches("Accepted publickey").count()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// One pane of the terminal: zsh with the integration, and its own folder for sockets.
struct Pane {
    mux: PathBuf,
    screen: Arc<Mutex<String>>,
    input: Box<dyn Write + Send>,
    shell: Box<dyn Child + Send + Sync>,
    _master: Box<dyn MasterPty + Send>,
}

impl Pane {
    fn open(server: &Server, name: &str, persist: &str) -> Pane {
        let mux = server.path(name);
        fs::create_dir(&mux).unwrap();
        fs::set_permissions(&mux, fs::Permissions::from_mode(0o700)).unwrap();
        let pty = native_pty_system()
            .openpty(PtySize {
                rows: 30,
                cols: 200,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
        let mut zsh = CommandBuilder::new("/bin/zsh");
        zsh.arg("-f");
        zsh.env("TERM", "xterm-256color");
        zsh.env("TERM_VLV_MUX", &mux);
        zsh.env("TERM_VLV_PERSIST", persist);
        zsh.env_remove("SSH_AUTH_SOCK");
        let shell = pty.slave.spawn_command(zsh).unwrap();
        let mut reader = pty.master.try_clone_reader().unwrap();
        let input = pty.master.take_writer().unwrap();
        let screen = Arc::new(Mutex::new(String::new()));
        let output = screen.clone();
        std::thread::spawn(move || {
            let mut buffer = [0; 8192];
            while let Ok(count @ 1..) = reader.read(&mut buffer) {
                output
                    .lock()
                    .unwrap()
                    .push_str(&String::from_utf8_lossy(&buffer[..count]));
            }
        });
        let mut pane = Pane {
            mux,
            screen,
            input,
            shell,
            _master: pty.master,
        };
        pane.send(&format!("source '{SHELL}'; echo rea''dy"));
        pane.wait("ready");
        pane
    }

    fn send(&mut self, line: &str) {
        self.input
            .write_all(format!("{line}\r").as_bytes())
            .unwrap();
    }

    fn text(&self) -> String {
        self.screen.lock().unwrap().clone()
    }

    fn wait(&self, text: &str) {
        assert!(
            until(10, || self.text().contains(text)),
            "no {text:?} in:\n{}",
            self.text()
        );
    }

    /// The socket of the open connection. It exists only after logging in.
    fn socket(&self) -> Option<PathBuf> {
        fs::read_dir(&self.mux)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .find(|entry| entry.file_type().is_ok_and(|kind| kind.is_socket()))
            .map(|entry| entry.path())
    }

    fn connect(&mut self, server: &Server) -> PathBuf {
        self.send(&format!("ssh -F '{}' box", server.path("config").display()));
        self.wait(PROMPT);
        assert!(
            self.socket().is_none(),
            "the socket must not exist before the login"
        );
        self.send(PASSPHRASE);
        assert!(
            until(10, || self.socket().is_some()),
            "no socket:\n{}",
            self.text()
        );
        self.send("echo in''side");
        self.wait("inside");
        self.socket().unwrap()
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        if let Some(socket) = self.socket() {
            let _ = through(&socket).args(["-O", "exit", "unused"]).output();
        }
        let _ = self.shell.kill();
    }
}

/// `ssh` that can only use the open connection. Without the socket it would try to
/// connect on its own; `ProxyCommand` makes that fail at once, and nothing can ask.
fn through(socket: &Path) -> Command {
    let mut command = Command::new("ssh");
    command
        .args([
            "-F",
            "none",
            "-o",
            "ControlMaster=no",
            "-o",
            "BatchMode=yes",
        ])
        .args(["-o", "ProxyCommand=/usr/bin/false", "-o"])
        .arg(format!("ControlPath={}", socket.display()));
    command
}

struct Files {
    sftp: SftpSession,
    channel: tokio::process::Child,
}

async fn files(socket: &Path) -> Result<Files, String> {
    let mut command = tokio::process::Command::from(through(socket));
    command.args(["-s", "unused", "sftp"]).kill_on_drop(true);
    let mut channel = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    let stream = tokio::io::join(
        channel.stdout.take().unwrap(),
        channel.stdin.take().unwrap(),
    );
    let opened = tokio::time::timeout(Duration::from_secs(5), SftpSession::new(stream)).await;
    let sftp = opened
        .map_err(|_| "timeout".to_string())?
        .map_err(|error| error.to_string())?;
    Ok(Files { sftp, channel })
}

async fn names(sftp: &SftpSession, folder: &str) -> Vec<String> {
    let mut names: Vec<String> = sftp
        .read_dir(folder)
        .await
        .unwrap()
        .map(|entry| entry.file_name().to_string())
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn the_file_manager_uses_the_login_of_the_terminal() {
    let server = Server::start("Subsystem sftp internal-sftp\n");
    let mut pane = Pane::open(&server, "a", "60");
    let socket = pane.connect(&server);

    let started = Instant::now();
    let Files {
        sftp,
        channel: _channel,
    } = files(&socket).await.unwrap();
    let folder = server.path("files").display().to_string();
    assert_eq!(names(&sftp, &folder).await, ["hello.txt"]);
    println!("first listing: {} ms", started.elapsed().as_millis());

    let (new, moved) = (
        format!("{folder}/new ñ.txt"),
        format!("{folder}/sub/moved.txt"),
    );
    let mut file = sftp.create(new.as_str()).await.unwrap();
    file.write_all(b"content").await.unwrap();
    file.shutdown().await.unwrap();
    sftp.create_dir(format!("{folder}/sub")).await.unwrap();
    sftp.rename(new.as_str(), moved.as_str()).await.unwrap();
    assert_eq!(
        fs::read(server.path("files/sub/moved.txt")).unwrap(),
        b"content"
    );
    assert_eq!(sftp.read(moved.as_str()).await.unwrap(), b"content");
    sftp.remove_file(moved.as_str()).await.unwrap();
    sftp.remove_dir(format!("{folder}/sub")).await.unwrap();
    assert_eq!(names(&sftp, &folder).await, ["hello.txt"]);

    // The terminal keeps working while other channels are open.
    let second = files(&socket).await.unwrap();
    pane.send("echo still-he''re");
    pane.wait("still-here");
    assert_eq!(names(&second.sftp, &folder).await, ["hello.txt"]);

    assert_eq!(server.logins(), 1, "{}", server.log());
    assert_eq!(pane.text().matches(PROMPT).count(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_large_file_arrives_whole() {
    let server = Server::start("Subsystem sftp internal-sftp\n");
    let mut pane = Pane::open(&server, "a", "60");
    let socket = pane.connect(&server);
    let data: Vec<u8> = (0..32 * 1024 * 1024u32)
        .map(|n| (n.wrapping_mul(2654435761) >> 24) as u8)
        .collect();
    let path = server.path("files/large.bin");
    let Files {
        sftp,
        channel: _channel,
    } = files(&socket).await.unwrap();
    let started = Instant::now();
    let mut file = sftp.create(path.display().to_string()).await.unwrap();
    file.write_all(&data).await.unwrap();
    file.shutdown().await.unwrap();
    let up = started.elapsed();
    assert!(fs::read(&path).unwrap() == data);
    let started = Instant::now();
    assert!(sftp.read(path.display().to_string()).await.unwrap() == data);
    println!(
        "32 MB: up {} ms, down {} ms",
        up.as_millis(),
        started.elapsed().as_millis()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn exit_returns_at_once_only_with_persist() {
    for (persist, returns) in [("60", true), ("no", false)] {
        let server = Server::start("Subsystem sftp internal-sftp\n");
        let mut pane = Pane::open(&server, "a", persist);
        let socket = pane.connect(&server);
        let mut open = files(&socket).await.unwrap();
        pane.send("exit");
        // Typed ahead: the local zsh answers only once `ssh` gives the terminal back.
        std::thread::sleep(Duration::from_millis(500));
        pane.send("echo lo''cal");
        assert_eq!(
            until(3, || pane.text().contains("local")),
            returns,
            "ControlPersist={persist}"
        );
        // The app closes the connection itself; nothing stays behind.
        let folder = server.path("files").display().to_string();
        assert_eq!(names(&open.sftp, &folder).await, ["hello.txt"]);
        assert!(
            through(&socket)
                .args(["-O", "exit", "unused"])
                .output()
                .unwrap()
                .status
                .success()
        );
        assert!(until(5, || pane.socket().is_none()));
        assert!(
            tokio::time::timeout(Duration::from_secs(5), open.channel.wait())
                .await
                .is_ok()
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_connection_it_fails_fast_and_never_asks() {
    let server = Server::start("Subsystem sftp internal-sftp\n");
    let mut pane = Pane::open(&server, "a", "60");
    let socket = pane.connect(&server);
    let mut open = files(&socket).await.unwrap();
    // The server ends the session, like a network that drops.
    pane.send("kill -9 $PPID");
    assert!(
        tokio::time::timeout(Duration::from_secs(5), open.channel.wait())
            .await
            .is_ok()
    );
    let folder = server.path("files").display().to_string();
    let listing = tokio::time::timeout(Duration::from_secs(5), open.sftp.read_dir(folder)).await;
    assert!(
        listing
            .expect("the open file manager must not hang")
            .is_err()
    );

    let started = Instant::now();
    assert!(files(&socket).await.is_err());
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(server.logins(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn servers_that_refuse_files_leave_the_terminal_alone() {
    for limits in ["Subsystem sftp internal-sftp\nMaxSessions 1\n", ""] {
        let server = Server::start(limits);
        let mut pane = Pane::open(&server, "a", "60");
        let socket = pane.connect(&server);
        assert!(files(&socket).await.is_err());
        pane.send("echo still-he''re");
        pane.wait("still-here");
        assert_eq!(server.logins(), 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn each_pane_has_its_own_connection() {
    let server = Server::start("Subsystem sftp internal-sftp\n");
    let mut one = Pane::open(&server, "a", "60");
    let mut two = Pane::open(&server, "b", "60");
    let first = one.connect(&server);
    let second = two.connect(&server);
    assert_eq!(server.logins(), 2);
    assert!(
        through(&first)
            .args(["-O", "exit", "unused"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(files(&first).await.is_err());
    assert!(files(&second).await.is_ok());
}

/// macOS limits socket paths to 104 bytes, and `$TMPDIR` alone uses about half.
#[test]
fn long_folders_do_not_fit() {
    let server = Server::start("");
    let long = "x".repeat(50);
    let mut pane = Pane::open(&server, &long, "60");
    pane.send(&format!("ssh -F '{}' box", server.path("config").display()));
    pane.wait("ControlPath too long");
}
