//! Servers of `~/.ssh/config`, to list them: `ssh` reads the file again to connect. Those made
//! in the app live in their own file, which the configuration includes.

use crate::error::{AppError, Result};
use crate::store;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// File of the app, inside `~/.ssh`.
const OWN: &str = "term-vlv.conf";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Server {
    pub name: String,
    pub user: String,
    pub address: String,
    pub port: String,
    /// Path of a private key. Never its content.
    pub key: String,
    /// Made in the app, which can change it.
    pub own: bool,
}

impl Server {
    /// No value can add another option to the file, or be one for `ssh`.
    fn check(&self) -> Result<()> {
        let plain = |text: &str, signs: &str| {
            !text.starts_with('-') && text.chars().all(|c| c.is_ascii_alphanumeric() || signs.contains(c))
        };
        let bad = |code: &'static str| Err(AppError::new(code, ""));
        if self.name.is_empty() || !plain(&self.name, "._-") {
            return bad("bad_server_name");
        }
        if self.address.is_empty() || !plain(&self.address, "._-:") {
            return bad("bad_address");
        }
        if !plain(&self.user, "._-@+") {
            return bad("bad_user");
        }
        if !self.port.is_empty() && !self.port.parse::<u16>().is_ok_and(|port| port > 0) {
            return bad("bad_port");
        }
        if self.key.contains(|c: char| c.is_control() || matches!(c, '"' | '\\' | '%' | '$')) {
            return bad("bad_key");
        }
        Ok(())
    }

    fn text(&self) -> String {
        let mut text = format!("\nHost {}\n  HostName {}\n", self.name, self.address);
        for (option, value) in [("User", &self.user), ("Port", &self.port)] {
            if !value.is_empty() {
                text += &format!("  {option} {value}\n");
            }
        }
        if !self.key.is_empty() {
            text += &format!("  IdentityFile \"{}\"\n", self.key);
        }
        text
    }
}

/// Two changes at once must not lose one.
static CHANGING: Mutex<()> = Mutex::new(());

/// Adds a server, or changes the one that was called `before`.
pub fn save(home: &Path, before: Option<&str>, server: Server) -> Result<()> {
    let _guard = CHANGING.lock().unwrap();
    server.check()?;
    if before != Some(server.name.as_str()) && list(home).iter().any(|other| other.name == server.name) {
        return Err(AppError::new("server_exists", server.name));
    }
    let mut servers = own(home)?;
    match before {
        Some(name) => {
            let old = servers.iter_mut().find(|other| other.name == name);
            *old.ok_or_else(|| AppError::new("missing", name))? = server;
        }
        None => servers.push(server),
    }
    write(home, &servers)?;
    include(home)
}

/// Only those made in the app.
pub fn remove(home: &Path, name: &str) -> Result<()> {
    let _guard = CHANGING.lock().unwrap();
    let mut servers = own(home)?;
    servers.retain(|server| server.name != name);
    write(home, &servers)
}

/// An error, and not an empty list, when the file is there but cannot be read.
fn own(home: &Path) -> Result<Vec<Server>> {
    let file = home.join(".ssh").join(OWN);
    match fs::read_to_string(&file) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    let mut servers = Vec::new();
    read(home, &file, 0, &mut Vec::new(), &mut servers);
    Ok(servers)
}

fn write(home: &Path, servers: &[Server]) -> Result<()> {
    let folder = home.join(".ssh");
    if !folder.exists() {
        fs::DirBuilder::new().mode(0o700).create(&folder)?;
    }
    let mut text = "# Servers made in Term vlv, which writes this file again with each change.\n".to_string();
    text.extend(servers.iter().map(Server::text));
    store::write(&folder.join(OWN), text.as_bytes())
}

/// Adds one line to the configuration, the first time. At the beginning, because later it would
/// belong to the last `Host`. The rest stays as it is, with a copy beside it.
fn include(home: &Path) -> Result<()> {
    let folder = home.join(".ssh");
    let config = folder.join("config");
    let old = match fs::read(&config) {
        Ok(old) => old,
        Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    let included = String::from_utf8_lossy(&old)
        .lines()
        .filter_map(words)
        .any(|(key, values)| key == "include" && values.iter().any(|value| value.rsplit('/').next() == Some(OWN)));
    if included {
        return Ok(());
    }
    let mut new = format!("Include {OWN}\n").into_bytes();
    if !old.is_empty() {
        let copy = folder.join("config.before-term-vlv");
        if !copy.exists() {
            store::write(&copy, &old)?;
        }
        new.push(b'\n');
        new.extend(old);
    }
    // It can be a link to a folder where the person keeps their settings.
    store::write(&fs::canonicalize(&config).unwrap_or(config), &new)
}

pub fn list(home: &Path) -> Vec<Server> {
    let mut servers = Vec::new();
    read(home, &home.join(".ssh/config"), 0, &mut Vec::new(), &mut servers);
    servers
}

/// `current`: positions in `servers` that the lines being read describe.
fn read(home: &Path, file: &Path, depth: u8, current: &mut Vec<usize>, servers: &mut Vec<Server>) {
    let Ok(text) = fs::read_to_string(file) else { return };
    let own = file.ends_with(Path::new(".ssh").join(OWN));
    for line in text.lines() {
        let Some((key, values)) = words(line) else { continue };
        let Some(first) = values.first() else { continue };
        match key.as_str() {
            "host" => {
                current.clear();
                // Patterns are not servers.
                for name in values.iter().filter(|name| !name.contains(['*', '?', '!']) && !name.starts_with('-')) {
                    let at = servers.iter().position(|s| &s.name == name).unwrap_or_else(|| {
                        servers.push(Server { name: name.clone(), own, ..Server::default() });
                        servers.len() - 1
                    });
                    current.push(at);
                }
            }
            "match" => current.clear(),
            // As in `ssh`, the first value wins.
            "hostname" | "user" | "port" | "identityfile" => {
                for &at in current.iter() {
                    let server = &mut servers[at];
                    let field = match key.as_str() {
                        "user" => &mut server.user,
                        "port" => &mut server.port,
                        "identityfile" => &mut server.key,
                        _ => &mut server.address,
                    };
                    if field.is_empty() {
                        *field = first.clone();
                    }
                }
            }
            "include" if depth < 8 => {
                for value in &values {
                    for file in expand(home, value) {
                        // The lines after an `Include` are for the same servers as before it.
                        read(home, &file, depth + 1, &mut current.clone(), servers);
                    }
                }
            }
            _ => {}
        }
    }
}

/// `Key value`, `Key=value` or `Key "a value"`.
fn words(line: &str) -> Option<(String, Vec<String>)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let end = line.find(|c: char| c.is_whitespace() || c == '=')?;
    let rest = line[end..].trim_start().trim_start_matches('=');
    let (mut values, mut value, mut quoted) = (Vec::new(), String::new(), false);
    for c in rest.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !value.is_empty() {
                    values.push(std::mem::take(&mut value));
                }
            }
            c => value.push(c),
        }
    }
    if !value.is_empty() {
        values.push(value);
    }
    Some((line[..end].to_lowercase(), values))
}

/// Files of an `Include`, which can have `*` in the last part.
fn expand(home: &Path, value: &str) -> Vec<PathBuf> {
    let path = match value.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => home.join(".ssh").join(value),
    };
    let (Some(folder), Some(pattern)) = (path.parent(), path.file_name().map(|n| n.to_string_lossy().into_owned())) else {
        return Vec::new();
    };
    if !pattern.contains('*') {
        return vec![path];
    }
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| matches(&pattern, &entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
        .collect();
    files.sort();
    files
}

fn matches(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((start, rest)) => name
            .strip_prefix(start)
            .is_some_and(|name| (0..=name.len()).filter(|at| name.is_char_boundary(*at)).any(|at| matches(rest, &name[at..]))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_configuration_with_includes() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join(".ssh/more")).unwrap();
        let write = |name: &str, text: &str| fs::write(home.path().join(".ssh").join(name), text).unwrap();
        write(
            "config",
            "# mine\nInclude more/*.conf\nHost api api-2 *.internal\n  HostName=api.example\n  User deploy\n\
             Host \"pi\"\n\tuser pi\nMatch host other\n  User nobody\nHost *\n  User ana\nHost api\n  User late\n",
        );
        write("more/a.conf", "Host work\n  HostName 10.0.0.2\n");
        write("more/b.txt", "Host ignored\n");
        let server = |name: &str, user: &str, address: &str| Server {
            name: name.into(),
            user: user.into(),
            address: address.into(),
            ..Server::default()
        };
        assert_eq!(
            list(home.path()),
            [
                server("work", "", "10.0.0.2"),
                server("api", "deploy", "api.example"),
                server("api-2", "deploy", "api.example"),
                server("pi", "pi", ""),
            ]
        );
        assert!(list(&home.path().join("none")).is_empty());
    }

    fn made(name: &str) -> Server {
        Server {
            name: name.into(),
            user: "ana".into(),
            address: "10.0.0.9".into(),
            port: "2200".into(),
            key: "~/.ssh/my key".into(),
            own: true,
        }
    }

    #[test]
    fn makes_changes_and_removes_its_servers_without_touching_the_others() {
        let home = tempfile::tempdir().unwrap();
        let at = |name: &str| home.path().join(".ssh").join(name);
        // Without any configuration.
        save(home.path(), None, made("one")).unwrap();
        assert_eq!(list(home.path()), [made("one")]);
        assert_eq!(fs::read_to_string(at("config")).unwrap(), format!("Include {OWN}\n"));

        // With one, which is a link and starts with options for every server.
        fs::remove_file(at("config")).unwrap();
        let mine = "ServerAliveInterval 30\n\nHost web\n  HostName web.example\n# end";
        let dotfile = home.path().join("dotfile");
        fs::write(&dotfile, mine).unwrap();
        std::os::unix::fs::symlink(&dotfile, at("config")).unwrap();
        save(home.path(), None, made("two")).unwrap();
        save(home.path(), None, made("three")).unwrap();
        assert!(fs::symlink_metadata(at("config")).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&dotfile).unwrap(), format!("Include {OWN}\n\n{mine}"));
        assert_eq!(fs::read_to_string(at("config.before-term-vlv")).unwrap(), mine);
        let names = || list(home.path()).into_iter().map(|s| (s.name, s.own)).collect::<Vec<_>>();
        let own = |name: &str| (name.to_string(), true);
        assert_eq!(names(), [own("one"), own("two"), own("three"), ("web".into(), false)]);

        assert_eq!(save(home.path(), None, made("web")).unwrap_err().code, "server_exists");
        assert_eq!(save(home.path(), Some("two"), made("one")).unwrap_err().code, "server_exists");
        assert_eq!(save(home.path(), Some("web"), made("other")).unwrap_err().code, "missing");
        save(home.path(), Some("two"), made("changed")).unwrap();
        remove(home.path(), "one").unwrap();
        remove(home.path(), "web").unwrap();
        assert_eq!(names(), [own("changed"), own("three"), ("web".into(), false)]);
    }

    /// `ssh -G` only prints what it would use. It does not connect.
    #[test]
    fn ssh_understands_what_it_writes_and_no_value_adds_options() {
        let home = tempfile::tempdir().unwrap();
        save(home.path(), None, made("one")).unwrap();
        let file = home.path().join(".ssh").join(OWN);
        let output = std::process::Command::new("ssh").arg("-G").arg("-F").arg(&file).arg("one").output().unwrap();
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        for line in ["user ana", "hostname 10.0.0.9", "port 2200", "identityfile ~/.ssh/my key"] {
            assert!(text.lines().any(|l| l == line), "{line}\n{text}");
        }

        let before = fs::read(&file).unwrap();
        type Change = fn(&mut Server);
        let bad: [(&str, Change); 9] = [
            ("bad_server_name", |s| s.name = "".into()),
            ("bad_server_name", |s| s.name = "a b".into()),
            ("bad_server_name", |s| s.name = "*".into()),
            ("bad_address", |s| s.address = "".into()),
            ("bad_address", |s| s.address = "x\n  ProxyCommand other".into()),
            ("bad_user", |s| s.user = "-oProxyCommand=other".into()),
            ("bad_port", |s| s.port = "70000".into()),
            ("bad_key", |s| s.key = "a\" b".into()),
            ("bad_key", |s| s.key = "a\nProxyCommand other".into()),
        ];
        for (code, change) in bad {
            let mut server = made("two");
            change(&mut server);
            assert_eq!(save(home.path(), None, server).unwrap_err().code, code);
        }
        assert_eq!(fs::read(&file).unwrap(), before);
    }
}
