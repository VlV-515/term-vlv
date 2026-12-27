//! The SSH connections of the panes. `ssh` opens them and leaves a socket in the folder of
//! the pane; the files go through that socket. See `docs/SSH.md`.

use crate::error::Result;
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

/// Number and socket of each open connection of a pane. A socket exists only after logging in.
fn sockets(folder: &Path) -> Vec<(u32, PathBuf)> {
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_socket()))
        // While `ssh` creates it, it has a longer name.
        .filter_map(|entry| Some((entry.file_name().to_str()?.parse().ok()?, entry.path())))
        .collect()
}

/// The connection that opened last.
pub fn latest(folder: &Path) -> Option<u32> {
    sockets(folder).into_iter().map(|(number, _)| number).max()
}

/// What the person passed to `ssh`.
pub fn arguments(folder: &Path, number: u32) -> Option<Vec<String>> {
    let bytes = fs::read(folder.join(format!("{number}.args"))).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    Some(text.trim_end_matches('\0').split('\0').map(Into::into).collect())
}

/// Server of an open connection.
pub fn server(folder: &Path, number: u32) -> Option<Host> {
    let mut host = describe(&arguments(folder, number)?)?;
    host.target = target(&host, describe(std::slice::from_ref(&host.name)).as_ref());
    Some(host)
}

/// What to pass to `ssh` to go back to a server: its name, when that is enough.
fn target(host: &Host, by_name: Option<&Host>) -> String {
    if by_name.is_some_and(|same| same.user == host.user && same.address == host.address) {
        return host.name.clone();
    }
    let (name, user) = (&host.name, &host.user);
    let port = |address: &str| address.rsplit_once(':').filter(|(a, _)| !a.contains(':')).map(|(_, port)| port.to_string());
    if by_name.is_some_and(|same| same.address == host.address) {
        return format!("{user}@{name}");
    }
    format!("ssh://{user}@{name}:{}", port(&host.address).unwrap_or_else(|| "22".into()))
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
        target: String::new(),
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
pub fn files_channel(folder: &Path, number: u32) -> Result<tokio::process::Command> {
    let socket = folder.join(number.to_string());
    let mut command = tokio::process::Command::new(SSH);
    command.args(through(&socket)).args(["-s", "unused", "sftp"]);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    Ok(command)
}

fn end(folder: &Path, number: u32) {
    let socket = folder.join(number.to_string());
    let _ = Command::new(SSH)
        .args(through(&socket))
        .args(["-O", "exit", "unused"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = fs::remove_file(socket);
}

/// Ends a connection whose session is over.
pub fn close_soon(folder: &Path, number: u32) {
    // Before anyone asks again which server the pane has.
    let _ = fs::remove_file(folder.join(format!("{number}.args")));
    let folder = folder.to_path_buf();
    std::thread::spawn(move || end(&folder, number));
}

/// Ends the connections and deletes the folder.
pub fn close(folder: &Path) {
    for (number, _) in sockets(folder) {
        end(folder, number);
    }
    let _ = fs::remove_dir_all(folder);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_ssh_about_the_server() {
        let text = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let host = describe(&text(&["-F", "/dev/null", "-p", "2200", "ana@box.example", "uptime"])).unwrap();
        let wanted =
            Host { name: "box.example".into(), user: "ana".into(), address: "box.example:2200".into(), target: "".into() };
        assert_eq!(host, wanted);
        assert!(describe(&text(&["-F", "/dev/null"])).is_none());
    }

    #[test]
    fn going_back_to_a_server_keeps_its_user_and_port() {
        let host = |user: &str, address: &str| Host {
            name: "box".into(),
            user: user.into(),
            address: address.into(),
            target: "".into(),
        };
        let ana = host("ana", "10.0.0.1:2200");
        assert_eq!(target(&ana, Some(&ana)), "box");
        assert_eq!(target(&ana, Some(&host("leo", "10.0.0.1:2200"))), "ana@box");
        assert_eq!(target(&ana, Some(&host("ana", "10.0.0.1"))), "ssh://ana@box:2200");
        assert_eq!(target(&host("ana", "box"), None), "ssh://ana@box:22");
        // `ssh` understands what it gets.
        let again = describe(&["-F".into(), "/dev/null".into(), target(&ana, None)]).unwrap();
        assert_eq!((again.name.as_str(), again.user.as_str(), again.address.as_str()), ("box", "ana", "box:2200"));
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
        // The name of a socket is a number, and `ssh` adds 17 letters while creating it.
        assert!(folder.join("12345678/12345").to_string_lossy().len() + 17 < 104);
        fs::remove_dir(folder).unwrap();
    }
}
