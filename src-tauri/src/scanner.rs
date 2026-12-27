//! Reads the output of a terminal as it passes, without changing it: what the zsh
//! integration says, bells, notices of programs and the text of the last line.

const MAX_SEQUENCE: usize = 128 * 1024;
const MAX_LINE: usize = 400;

#[derive(Debug, Clone, PartialEq)]
pub enum Signal {
    /// The shell shows its prompt.
    Ready {
        cwd: String,
    },
    /// `hidden`: zsh was told not to remember it.
    Start {
        command: String,
        hidden: bool,
    },
    End {
        code: i32,
        cwd: String,
    },
    /// A connection of `ssh` is over. The rest of the line can still run.
    Left {
        connection: u32,
    },
    Bell,
    /// A notice sent by a program (`OSC 9` or `OSC 777`).
    Notice(String),
}

#[derive(Default, PartialEq)]
enum State {
    #[default]
    Text,
    Escape,
    /// `ESC [ …`
    Control,
    /// `ESC ] …`, up to BEL or `ESC \`.
    Command,
    CommandEscape,
    /// Other strings (`ESC P`, `ESC _`, `ESC ^`, `ESC X`), up to `ESC \`.
    Ignored,
    IgnoredEscape,
}

pub struct Scanner {
    token: String,
    state: State,
    sequence: Vec<u8>,
    line: Vec<u8>,
    /// A carriage return came: the next text replaces the line.
    restart: bool,
    /// A program uses the whole screen, such as an editor.
    pub full_screen: bool,
}

impl Scanner {
    pub fn new(token: &str) -> Self {
        Self {
            token: token.into(),
            state: State::Text,
            sequence: Vec::new(),
            line: Vec::new(),
            restart: false,
            full_screen: false,
        }
    }

    /// Text of the line where the cursor is, without colors.
    pub fn line(&self) -> String {
        String::from_utf8_lossy(&self.line).into_owned()
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Signal> {
        let mut signals = Vec::new();
        for &byte in bytes {
            match self.state {
                State::Text => match byte {
                    0x1b => self.state = State::Escape,
                    0x07 => signals.push(Signal::Bell),
                    b'\n' => {
                        self.line.clear();
                        self.restart = false;
                    }
                    b'\r' => self.restart = true,
                    0x08 => drop(self.line.pop()),
                    0..0x20 => {}
                    _ => {
                        if std::mem::take(&mut self.restart) {
                            self.line.clear();
                        }
                        if self.line.len() < MAX_LINE {
                            self.line.push(byte);
                        }
                    }
                },
                State::Escape => self.escape(byte),
                State::Control => match byte {
                    0x40..=0x7e => {
                        self.control(byte);
                        self.state = State::Text;
                    }
                    0x1b => self.state = State::Escape,
                    _ => self.keep(byte),
                },
                State::Command => match byte {
                    0x07 => {
                        signals.extend(self.command());
                        self.state = State::Text;
                    }
                    0x1b => self.state = State::CommandEscape,
                    0x18 | 0x1a => self.state = State::Text,
                    _ => self.keep(byte),
                },
                State::CommandEscape if byte == b'\\' => {
                    signals.extend(self.command());
                    self.state = State::Text;
                }
                State::Ignored => match byte {
                    0x1b => self.state = State::IgnoredEscape,
                    0x18 | 0x1a => self.state = State::Text,
                    _ => {}
                },
                State::IgnoredEscape if byte == b'\\' => self.state = State::Text,
                // Another sequence starts without the end of this one, as in a binary file.
                State::CommandEscape | State::IgnoredEscape => self.escape(byte),
            }
        }
        signals
    }

    fn escape(&mut self, byte: u8) {
        self.sequence.clear();
        self.state = match byte {
            b'[' => State::Control,
            b']' => State::Command,
            b'P' | b'_' | b'^' | b'X' => State::Ignored,
            0x1b => State::Escape,
            _ => State::Text,
        };
    }

    fn keep(&mut self, byte: u8) {
        if self.sequence.len() < MAX_SEQUENCE {
            self.sequence.push(byte);
        }
    }

    fn control(&mut self, last: u8) {
        match (self.sequence.as_slice(), last) {
            (b"?1049" | b"?1047" | b"?47", b'h') => self.full_screen = true,
            (b"?1049" | b"?1047" | b"?47", b'l') => self.full_screen = false,
            // The line, or the whole screen, was erased.
            (b"2", b'K' | b'J') => self.line.clear(),
            _ => {}
        }
    }

    fn command(&mut self) -> Option<Signal> {
        let text = String::from_utf8_lossy(&self.sequence).into_owned();
        let (code, rest) = text.split_once(';')?;
        match code {
            "7717" => {
                let mut parts = rest.splitn(4, ';');
                if parts.next()? != self.token {
                    return None;
                }
                let (kind, value, text) = (parts.next()?, parts.next()?, plain(parts.next()?));
                match kind {
                    "ready" => Some(Signal::Ready { cwd: text }),
                    "start" => Some(Signal::Start { command: text, hidden: value == "1" }),
                    "left" => Some(Signal::Left { connection: value.parse().ok()? }),
                    "end" => Some(Signal::End { code: value.parse().ok()?, cwd: text }),
                    _ => None,
                }
            }
            // `9;4` is the progress bar of other terminals.
            "9" if !rest.starts_with("4;") => Some(Signal::Notice(rest.into())),
            "777" => {
                let text = rest.strip_prefix("notify;")?;
                Some(Signal::Notice(text.splitn(2, ';').filter(|part| !part.is_empty()).collect::<Vec<_>>().join(": ")))
            }
            _ => None,
        }
    }
}

/// Undoes what `_term_vlv_say` escaped.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => {}
            },
            _ => out.push(c),
        }
    }
    out
}

/// Whether a line looks like a question to the person.
pub fn asks(line: &str) -> bool {
    let line = line.trim_end().to_lowercase();
    let start = line.trim_end_matches([':', '?', ' ', '>']);
    const ENDS: [&str; 11] =
        ["[y/n]", "(y/n)", "[yes/no]", "(yes/no)", "[s/n]", "(s/n)", "(yes)", "(no)", "/[fingerprint])", "y/n", "(y or n)"];
    const WORDS: [&str; 6] = ["password", "passphrase", "contraseña", "passcode", "verification code", "one-time code"];
    ENDS.iter().any(|end| start.ends_with(end))
        || line.ends_with(':') && WORDS.iter().any(|word| line.contains(word))
        || ["press any key", "press enter", "press return"].iter().any(|text| line.contains(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_integration_only_with_its_token() {
        let mut scanner = Scanner::new("secret");
        assert!(scanner.feed(b"\x1b]7717;other;start;0;rm -rf /\x07").is_empty());
        let mut signals = scanner.feed("\x1b]7717;secret;start;0;echo 'a;b' \\\\ ñ\\nls".as_bytes());
        signals.extend(scanner.feed(b"\x07out\x1b]7717;secret;end;2;/tmp\x1b\\"));
        assert_eq!(
            signals,
            [Signal::Start { command: "echo 'a;b' \\ ñ\nls".into(), hidden: false }, Signal::End { code: 2, cwd: "/tmp".into() }]
        );
    }

    #[test]
    fn bells_and_notices() {
        let mut scanner = Scanner::new("t");
        // The bell that ends a title is not a bell.
        assert!(scanner.feed(b"\x1b]0;title\x07\x1bP+q\x07\x1b\\").is_empty());
        assert_eq!(scanner.feed(b"\x07"), [Signal::Bell]);
        // A binary file can open a sequence and never end it.
        assert!(scanner.feed(b"\x1bPjunk \x1b]also junk").is_empty());
        assert_eq!(scanner.feed(b"\x1b]9;After\x07"), [Signal::Notice("After".into())]);
        assert_eq!(scanner.feed(b"\x1b]9;Hello\x07\x1b]9;4;1;50\x07"), [Signal::Notice("Hello".into())]);
        assert_eq!(scanner.feed(b"\x1b]777;notify;Build;ready; go\x07"), [Signal::Notice("Build: ready; go".into())]);
    }

    #[test]
    fn follows_the_last_line_and_the_screen() {
        let mut scanner = Scanner::new("t");
        scanner.feed("one\r\n10%\r20%\r\x1b[1;31mPassword for ana:\x1b[0m ".as_bytes());
        assert_eq!(scanner.line(), "Password for ana: ");
        scanner.feed(b"\x1b[?1049h");
        assert!(scanner.full_screen);
        scanner.feed(b"\x1b[?1049l");
        assert!(!scanner.full_screen);
    }

    #[test]
    fn knows_common_questions() {
        for line in [
            "Password:",
            "[sudo] password for ana: ",
            "Enter passphrase for key '/a/b': ",
            "Overwrite? (y/n) ",
            "Proceed [Y/n]? ",
            "Is this OK? (yes) ",
            "Are you sure you want to continue connecting (yes/no/[fingerprint])? ",
            "Press any key to continue",
        ] {
            assert!(asks(line), "{line}");
        }
        for line in ["", "~/code main ❯ ", "Compiling password-hash v1.0", "done", "10:42:11 GET /login 200", "error: no"] {
            assert!(!asks(line), "{line}");
        }
    }
}
