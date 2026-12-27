//! Commands that ran in the terminals, one JSON per line. Those with secrets are never saved.

use crate::error::Result;
use crate::store;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub command: String,
    #[serde(default)]
    pub cwd: Option<PathBuf>,
    /// Server the command connected to.
    #[serde(default)]
    pub host: Option<String>,
    /// Unix time.
    #[serde(default)]
    pub at: u64,
    #[serde(default)]
    pub code: Option<i32>,
    #[serde(default)]
    pub ms: u64,
}

#[derive(Debug, Default, Deserialize)]
pub struct Query {
    pub text: String,
    /// Only in this folder.
    pub cwd: Option<PathBuf>,
    /// Only those that opened a server.
    pub servers: bool,
    pub failed: bool,
    pub limit: usize,
}

pub struct History {
    file: PathBuf,
    entries: Mutex<Vec<Entry>>,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

impl History {
    pub fn new(dir: &Path) -> Self {
        let file = dir.join("history.jsonl");
        let text = fs::read(&file).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
        // A line cut by a power failure is skipped, not the whole file.
        let mut entries: Vec<Entry> = text.lines().filter_map(|line| serde_json::from_str(line).ok()).collect();
        let extra = entries.len().saturating_sub(MAX);
        entries.drain(..extra);
        let history = Self { file, entries: Mutex::new(entries) };
        if extra > 0 {
            let _ = history.rewrite(&history.entries.lock().unwrap());
        }
        history
    }

    fn rewrite(&self, entries: &[Entry]) -> Result<()> {
        let mut text = String::new();
        for entry in entries {
            text.push_str(&serde_json::to_string(entry).unwrap_or_default());
            text.push('\n');
        }
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        store::write(&self.file, text.as_bytes())
    }

    pub fn add(&self, entry: Entry) -> Result<()> {
        if entry.command.trim().is_empty() || has_secret(&entry.command) {
            return Ok(());
        }
        let mut entries = self.entries.lock().unwrap();
        let line = serde_json::to_string(&entry).unwrap_or_default() + "\n";
        entries.push(entry);
        let mut file = fs::OpenOptions::new().append(true).create(true).mode(0o600).open(&self.file)?;
        file.write_all(line.as_bytes())?;
        Ok(())
    }

    /// Newest first, and each command once.
    pub fn search(&self, query: &Query) -> Vec<Entry> {
        let words: Vec<String> = query.text.to_lowercase().split_whitespace().map(Into::into).collect();
        let entries = self.entries.lock().unwrap();
        let mut seen = HashSet::new();
        entries
            .iter()
            .rev()
            .filter(|e| {
                query.cwd.as_ref().is_none_or(|cwd| e.cwd.as_ref() == Some(cwd))
                    && (!query.servers || e.host.is_some())
                    && (!query.failed || e.code.is_some_and(|code| code != 0))
            })
            .filter(|e| {
                let text = e.command.to_lowercase();
                words.iter().all(|word| text.contains(word))
            })
            .filter(|e| seen.insert(e.command.as_str()))
            .take(query.limit)
            .cloned()
            .collect()
    }

    /// Forgets a command, every time it ran.
    pub fn remove(&self, command: &str) -> Result<()> {
        let mut entries = self.entries.lock().unwrap();
        entries.retain(|e| e.command != command);
        self.rewrite(&entries)
    }

    pub fn clear(&self) -> Result<()> {
        let mut entries = self.entries.lock().unwrap();
        entries.clear();
        self.rewrite(&entries)
    }

    /// Adds the history of zsh, older than what is already here. Returns how many were new.
    pub fn import(&self, bytes: &[u8]) -> Result<usize> {
        let mut entries = self.entries.lock().unwrap();
        let known: HashSet<(String, u64)> = entries.iter().map(|e| (e.command.clone(), e.at)).collect();
        let mut new: Vec<Entry> = parse_zsh(bytes)
            .into_iter()
            .filter(|e| !has_secret(&e.command) && !known.contains(&(e.command.clone(), e.at)))
            .collect();
        let count = new.len();
        new.append(&mut entries);
        // Stable: those without a date stay in order, at the beginning.
        new.sort_by_key(|e| e.at);
        let extra = new.len().saturating_sub(MAX);
        new.drain(..extra);
        *entries = new;
        self.rewrite(&entries)?;
        Ok(count)
    }
}

/// `.zsh_history`, with or without dates. zsh writes some bytes as `0x83` and the byte with a
/// bit changed, and ends with `\` the lines that continue.
fn parse_zsh(bytes: &[u8]) -> Vec<Entry> {
    let mut plain = Vec::with_capacity(bytes.len());
    let mut bytes = bytes.iter();
    while let Some(&byte) = bytes.next() {
        match byte {
            0x83 => plain.extend(bytes.next().map(|b| b ^ 0x20)),
            _ => plain.push(byte),
        }
    }
    let text = String::from_utf8_lossy(&plain);
    let mut entries = Vec::new();
    let mut lines = text.split('\n');
    while let Some(line) = lines.next() {
        let mut command = line.to_string();
        while command.ends_with('\\') {
            command.pop();
            let Some(next) = lines.next() else { break };
            command.push('\n');
            command.push_str(next);
        }
        let dated = command.strip_prefix(": ").and_then(|rest| {
            let (dates, command) = rest.split_once(';')?;
            let (at, seconds) = dates.split_once(':')?;
            Some((at.trim().parse().ok()?, seconds.parse::<u64>().ok()?, command.to_string()))
        });
        let (at, seconds, command) = dated.unwrap_or((0, 0, command));
        if !command.trim().is_empty() {
            entries.push(Entry { command, cwd: None, host: None, at, code: None, ms: seconds.saturating_mul(1000) });
        }
    }
    entries
}

/// Whether a command carries a password, a key or a token.
pub fn has_secret(command: &str) -> bool {
    const WORDS: [&str; 10] =
        ["password", "passwd", "passphrase", "token", "secret", "api_key", "api-key", "apikey", "access_key", "private_key"];
    let text = command.to_lowercase();
    if text.starts_with([' ', '\t']) || text.contains("authorization:") || text.contains("bearer ") || text.contains("sshpass ") {
        return true;
    }
    for word in WORDS {
        for (at, _) in text.match_indices(word) {
            let rest = &text[at + word.len()..];
            let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-')).unwrap_or(rest.len());
            let after = &rest[end..];
            // `X-Token: abc` can have spaces after the sign, and `TOKEN= make` has no value.
            let value = match after.chars().next() {
                Some('=') => &after[1..],
                Some(':') => after[1..].trim_start(),
                // `--token abc`: the word must belong to an option.
                Some(c) if c.is_whitespace() => {
                    let start = text[..at].rfind(char::is_whitespace).map_or(0, |space| space + 1);
                    if text[start..].starts_with('-') { after.trim_start() } else { "" }
                }
                _ => "",
            };
            if value.chars().next().is_some_and(|c| !c.is_whitespace()) {
                return true;
            }
        }
    }
    if short_option(command) {
        return true;
    }
    // `https://user:password@host`
    text.match_indices("://").any(|(at, _)| {
        let rest = &text[at + 3..];
        let host = &rest[..rest.find(|c: char| c == '/' || c.is_whitespace()).unwrap_or(rest.len())];
        host.rsplit_once('@').is_some_and(|(user, _)| user.contains(':'))
    })
}

/// `curl -u ana:key` and `mysql -pkey`: programs that take a password in a short option.
fn short_option(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    let runs = |names: &[&str]| words.iter().any(|w| names.contains(&w.rsplit('/').next().unwrap_or(w)));
    let user = |value: &str| value.trim_matches(['"', '\'']).split_once(':').is_some_and(|(_, key)| !key.is_empty());
    if runs(&["curl", "wget", "http", "https"]) {
        let next = |at: usize| words.get(at + 1).is_some_and(|value| user(value));
        for (at, word) in words.iter().enumerate() {
            let joined = word.strip_prefix("--user=").or(word.strip_prefix("-u")).is_some_and(user);
            if joined || matches!(*word, "-u" | "--user" | "-a" | "--auth" | "--proxy-user") && next(at) {
                return true;
            }
        }
    }
    runs(&["mysql", "mysqldump", "mysqladmin", "mariadb", "mariadb-dump"])
        && words.iter().any(|w| w.len() > 2 && w.starts_with("-p") && !w.starts_with("-p="))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(command: &str, at: u64) -> Entry {
        Entry { command: command.into(), cwd: Some("/a".into()), host: None, at, code: Some(0), ms: 5 }
    }

    fn found(history: &History, query: Query) -> Vec<String> {
        history.search(&Query { limit: 50, ..query }).into_iter().map(|e| e.command).collect()
    }

    #[test]
    fn searches_and_survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let history = History::new(dir.path());
        history.add(entry("git status", 1)).unwrap();
        history.add(Entry { code: Some(1), cwd: Some("/b".into()), ..entry("npm test", 2) }).unwrap();
        history.add(Entry { host: Some("box".into()), ..entry("ssh box", 3) }).unwrap();
        history.add(entry("git status", 4)).unwrap();
        history.add(entry("deploy --token abc", 5)).unwrap();
        let mut file = fs::OpenOptions::new().append(true).open(dir.path().join("history.jsonl")).unwrap();
        file.write_all(b"{\"command\":\"cut").unwrap();

        let history = History::new(dir.path());
        assert_eq!(found(&history, Query::default()), ["git status", "ssh box", "npm test"]);
        assert_eq!(found(&history, Query { text: "STAT git".into(), ..Query::default() }), ["git status"]);
        assert_eq!(found(&history, Query { failed: true, ..Query::default() }), ["npm test"]);
        assert_eq!(found(&history, Query { servers: true, ..Query::default() }), ["ssh box"]);
        assert_eq!(found(&history, Query { cwd: Some("/b".into()), ..Query::default() }), ["npm test"]);
        assert_eq!(history.search(&Query { limit: 1, ..Query::default() }).len(), 1);
        history.remove("git status").unwrap();
        assert_eq!(found(&History::new(dir.path()), Query::default()), ["ssh box", "npm test"]);
        history.clear().unwrap();
        assert!(found(&History::new(dir.path()), Query::default()).is_empty());
    }

    #[test]
    fn imports_zsh_once() {
        let dir = tempfile::tempdir().unwrap();
        let history = History::new(dir.path());
        history.add(entry("newer", 2_000_000_000)).unwrap();
        // `ñ` is C3 B1, and zsh writes some bytes changed: here, `0x91` as `83 B1`.
        let mut bytes = b"plain\n: 1700000000:3;for a in 1 2\\\ndo echo $a\\\ndone\n: 1700000001:0;echo \xc3\x83\xb1\n".to_vec();
        bytes.extend(b": 1700000002:0;export API_TOKEN=abc\n\n");
        assert_eq!(history.import(&bytes).unwrap(), 3);
        assert_eq!(history.import(&bytes).unwrap(), 0);
        let all = history.search(&Query { limit: 9, ..Query::default() });
        let commands: Vec<_> = all.iter().map(|e| e.command.as_str()).collect();
        assert_eq!(commands, ["newer", "echo Ñ", "for a in 1 2\ndo echo $a\ndone", "plain"]);
        assert_eq!(all[2].ms, 3000);
    }

    #[test]
    fn knows_secrets() {
        for command in [
            " anything",
            "export GITHUB_TOKEN=abc",
            "PASSWORD='x' ./run",
            "curl -H 'Authorization: Basic abc' x",
            "app --password hunter2",
            "app --api-key=abc",
            "app --password   abc",
            "curl -H 'X-Auth-Token: abc' x",
            "curl -H 'X-Api-Key:  abc' x",
            "curl -u ana:abc https://x.example",
            "curl -sS --user 'ana:abc' x",
            "mysql -u root -pabc shop",
            "git clone https://ana:abc@example.com/r.git",
            "curl 'https://x.example/?access_token=abc'",
        ] {
            assert!(has_secret(command), "{command}");
        }
        for command in [
            "git commit -m 'fix token refresh'",
            "cd password-manager",
            "git clone git@example.com:a/b.git",
            "curl https://x.example/a:b",
            "man passwd",
            "curl -u ana https://x.example",
            "mysql -u root -p -P3306 shop",
            "mkdir -parents a:b",
            "TOKEN= make",
        ] {
            assert!(!has_secret(command), "{command}");
        }
    }
}
