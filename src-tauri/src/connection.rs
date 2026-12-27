//! The SSH connections of the panes. `ssh` opens them and leaves a socket in the folder of
//! the pane; the files go through that socket. See `docs/SSH.md`.

use crate::error::{AppError, Result};
use crate::process;
use crate::terminal::Host;
use std::fs;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const SSH: &str = "/usr/bin/ssh";
/// macOS limits the path of a socket to 104 bytes, so `$TMPDIR` may not fit.
const BASE: &str = "/tmp";
const PREFIX: &str = "term-vlv-";

pub fn private_folder(path: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new().mode(0o700).create(path)
}

/// Creates the folder of this run, and deletes those of runs that ended without doing it.
pub fn sockets_folder() -> std::io::Result<PathBuf> {
    // SAFETY: it has no conditions and never fails.
    let me = unsafe { libc::getuid() };
    for entry in fs::read_dir(BASE)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let pid = name.strip_prefix(PREFIX).and_then(|rest| rest.split('-').next()?.parse::<i32>().ok());
        let mine = entry.metadata().is_ok_and(|m| m.is_dir() && m.uid() == me);
        if mine && pid.is_some_and(|pid| !process::alive(pid)) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    let random = uuid::Uuid::new_v4().simple().to_string();
    let folder = Path::new(BASE).join(format!("{PREFIX}{}-{}", std::process::id(), &random[..8]));
    private_folder(&folder)?;
    Ok(folder)
}

/// Socket of the open connection of a pane. It exists only after logging in.
pub fn socket(folder: &Path) -> Option<PathBuf> {
    fs::read_dir(folder)
        .ok()?
        .flatten()
        // While `ssh` creates it, it has a longer name with a dot.
        .find(|entry| entry.file_type().is_ok_and(|kind| kind.is_socket()) && !entry.file_name().to_string_lossy().contains('.'))
        .map(|entry| entry.path())
}

/// What the person passed to `ssh`, once the connection is open.
pub fn arguments(folder: &Path) -> Option<Vec<String>> {
    socket(folder)?;
    let bytes = fs::read(folder.join("args")).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    Some(text.trim_end_matches('\0').split('\0').map(Into::into).collect())
}

/// Asks `ssh` what it understood, without connecting.
pub fn describe(arguments: &[String]) -> Option<Host> {
    let output = Command::new(SSH).arg("-G").args(arguments).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let value = |key: &str| text.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix(' ')).unwrap_or_default();
    let address = value("hostname");
    if address.is_empty() {
        return None;
    }
    let port = value("port");
    Some(Host {
        name: if value("host").is_empty() { address } else { value("host") }.into(),
        user: value("user").into(),
        address: if matches!(port, "" | "22") { address.into() } else { format!("{address}:{port}") },
    })
}

/// `ssh` that can only use an open connection: without it, it fails instead of connecting.
fn through(socket: &Path) -> Vec<String> {
    let option = |text: &str| ["-o".to_string(), text.to_string()];
    let mut arguments = vec!["-F".into(), "/dev/null".into(), "-S".into(), socket.to_string_lossy().into_owned()];
    for text in ["ControlMaster=no", "BatchMode=yes", "ProxyCommand=/usr/bin/false"] {
        arguments.extend(option(text));
    }
    arguments
}

/// Command that opens the file channel of a pane.
pub fn files_channel(folder: &Path) -> Result<tokio::process::Command> {
    let socket = socket(folder).ok_or_else(|| AppError::new("disconnected", ""))?;
    let mut command = tokio::process::Command::new(SSH);
    command.args(through(&socket)).args(["-s", "unused", "sftp"]);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    Ok(command)
}

/// Ends the connections of a pane. The next `ssh` must not find them half closed, so they
/// get another name first.
fn take(folder: &Path) -> Vec<PathBuf> {
    let _ = fs::remove_file(folder.join("args"));
    let mut taken = Vec::new();
    while let Some(socket) = socket(folder) {
        let renamed = folder.join(format!("{}.end", taken.len()));
        if fs::rename(&socket, &renamed).is_err() {
            break;
        }
        taken.push(renamed);
    }
    taken
}

fn end(sockets: Vec<PathBuf>) {
    for socket in sockets {
        let _ = Command::new(SSH)
            .args(through(&socket))
            .args(["-O", "exit", "unused"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = fs::remove_file(socket);
    }
}

pub fn close_soon(folder: &Path) {
    let sockets = take(folder);
    if !sockets.is_empty() {
        std::thread::spawn(move || end(sockets));
    }
}

/// Ends the connections and deletes the folder.
pub fn close(folder: &Path) {
    end(take(folder));
    let _ = fs::remove_dir_all(folder);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_ssh_about_the_server() {
        let text = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let host = describe(&text(&["-F", "/dev/null", "-p", "2200", "ana@box.example", "uptime"])).unwrap();
        assert_eq!(host, Host { name: "box.example".into(), user: "ana".into(), address: "box.example:2200".into() });
        assert!(describe(&text(&["-F", "/dev/null"])).is_none());
    }

    #[test]
    fn the_folder_is_private_and_old_ones_are_deleted() {
        use std::os::unix::fs::PermissionsExt;
        // No process has this number.
        let old = Path::new(BASE).join(format!("{PREFIX}999999999-test"));
        fs::create_dir_all(&old).unwrap();
        let folder = sockets_folder().unwrap();
        assert!(!old.exists());
        assert_eq!(fs::metadata(&folder).unwrap().permissions().mode() & 0o777, 0o700);
        // The name of a socket has 40 letters, and `ssh` adds 17 more while creating it.
        assert!(folder.join("12345678").to_string_lossy().len() + 58 < 104);
        fs::remove_dir(folder).unwrap();
    }
}
