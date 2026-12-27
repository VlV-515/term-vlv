//! Servers of `~/.ssh/config`, only to list them: `ssh` reads the file again to connect.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Server {
    pub name: String,
    pub user: String,
    pub address: String,
}

pub fn list(home: &Path) -> Vec<Server> {
    let mut servers = Vec::new();
    read(home, &home.join(".ssh/config"), 0, &mut Vec::new(), &mut servers);
    servers
}

/// `current`: positions in `servers` that the lines being read describe.
fn read(home: &Path, file: &Path, depth: u8, current: &mut Vec<usize>, servers: &mut Vec<Server>) {
    let Ok(text) = fs::read_to_string(file) else { return };
    for line in text.lines() {
        let Some((key, values)) = words(line) else { continue };
        let Some(first) = values.first() else { continue };
        match key.as_str() {
            "host" => {
                current.clear();
                // Patterns are not servers.
                for name in values.iter().filter(|name| !name.contains(['*', '?', '!']) && !name.starts_with('-')) {
                    let at = servers.iter().position(|s| &s.name == name).unwrap_or_else(|| {
                        servers.push(Server { name: name.clone(), ..Server::default() });
                        servers.len() - 1
                    });
                    current.push(at);
                }
            }
            "match" => current.clear(),
            // As in `ssh`, the first value wins.
            "hostname" | "user" => {
                for &at in current.iter() {
                    let server = &mut servers[at];
                    let field = if key == "user" { &mut server.user } else { &mut server.address };
                    if field.is_empty() {
                        *field = first.clone();
                    }
                }
            }
            "include" if depth < 8 => {
                for value in &values {
                    for file in expand(home, value) {
                        read(home, &file, depth + 1, current, servers);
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
        let server =
            |name: &str, user: &str, address: &str| Server { name: name.into(), user: user.into(), address: address.into() };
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
}
