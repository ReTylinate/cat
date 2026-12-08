use std::io::{self, Write};
use std::time::{Duration, Instant};

use unicode_width::UnicodeWidthStr;

pub enum Read {
    Line(String),
    Eof,
    PromptToggle,
}

pub struct Editor {
    pub history: Vec<String>,
    hist_idx: Option<usize>,
    draft: String,
    buffer: Vec<char>,
    cursor: usize,
    pending: std::collections::VecDeque<u8>,
}

#[derive(Clone, Copy)]
pub struct Hooks<'a> {
    pub nap_secs: u64,
    pub suggest: &'a dyn Fn(&str) -> Option<String>,
    pub complete: &'a dyn Fn(&str, usize) -> Vec<String>,
    pub abbrs: &'a [(String, String)],
}

enum Key {
    Char(char),
    Enter,
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Up,
    Down,
    Tab,
    CtrlC,
    CtrlD,
    CtrlA,
    CtrlE,
    CtrlU,
    CtrlK,
    CtrlW,
    AltP,
    Eof,
    None,
}

struct RawMode {
    orig: libc::termios,
}

impl RawMode {
    fn on() -> io::Result<Self> {
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(0, &mut t) != 0 {
                return Err(io::Error::last_os_error());
            }
            let orig = t;
            t.c_lflag &= !(libc::ICANON | libc::ECHO | libc::ISIG);
            t.c_iflag &= !(libc::IXON | libc::ICRNL);
            t.c_cc[libc::VMIN] = 1;
            t.c_cc[libc::VTIME] = 0;
            if libc::tcsetattr(0, libc::TCSANOW, &t) != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self { orig })
        }
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        unsafe {
            libc::tcsetattr(0, libc::TCSANOW, &self.orig);
        }
    }
}

fn wait_input(timeout_ms: i32) -> io::Result<bool> {
    let mut fd = libc::pollfd {
        fd: 0,
        events: libc::POLLIN,
        revents: 0,
    };
    let n = unsafe { libc::poll(&mut fd, 1, timeout_ms) };
    Ok(n > 0)
}

fn raw_byte() -> io::Result<Option<u8>> {
    let mut b = [0u8; 1];
    loop {
        let n = unsafe { libc::read(0, b.as_mut_ptr() as *mut libc::c_void, 1) };
        if n == 1 {
            return Ok(Some(b[0]));
        }
        if n == 0 {
            return Ok(None);
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

impl Editor {
    fn input_ready(&mut self, ms: i32) -> io::Result<bool> {
        if !self.pending.is_empty() {
            return Ok(true);
        }
        wait_input(ms)
    }

    fn read_byte(&mut self) -> io::Result<Option<u8>> {
        if let Some(b) = self.pending.pop_front() {
            return Ok(Some(b));
        }
        raw_byte()
    }

    fn read_key(&mut self) -> io::Result<Key> {
        let Some(b) = self.read_byte()? else {
            return Ok(Key::Eof);
        };
        Ok(match b {
            0x0d | 0x0a => Key::Enter,
            0x7f | 0x08 => Key::Backspace,
            0x09 => Key::Tab,
            0x03 => Key::CtrlC,
            0x04 => Key::CtrlD,
            0x01 => Key::CtrlA,
            0x05 => Key::CtrlE,
            0x15 => Key::CtrlU,
            0x0b => Key::CtrlK,
            0x17 => Key::CtrlW,
            0x1b => self.read_escape()?,
            b if b < 0x20 => Key::None,
            b if b < 0x80 => Key::Char(b as char),
            b => {
                let mut bytes = vec![b];
                let need = if b >= 0xf0 {
                    3
                } else if b >= 0xe0 {
                    2
                } else if b >= 0xc0 {
                    1
                } else {
                    0
                };
                for _ in 0..need {
                    if let Some(n) = self.read_byte()? {
                        bytes.push(n);
                    }
                }
                match std::str::from_utf8(&bytes)
                    .ok()
                    .and_then(|s| s.chars().next())
                {
                    Some(c) => Key::Char(c),
                    None => Key::None,
                }
            }
        })
    }

    fn read_escape(&mut self) -> io::Result<Key> {
        if !self.input_ready(30)? {
            return Ok(Key::None);
        }
        let Some(b) = self.read_byte()? else {
            return Ok(Key::None);
        };
        match b {
            b'p' => return Ok(Key::AltP),
            b'[' | b'O' => {}
            _ => return Ok(Key::None),
        }
        let mut seq = Vec::new();
        for _ in 0..8 {
            let Some(c) = self.read_byte()? else { break };
            seq.push(c);
            if c.is_ascii_alphabetic() || c == b'~' {
                break;
            }
        }
        Ok(match seq.as_slice() {
            [b'A'] => Key::Up,
            [b'B'] => Key::Down,
            [b'C'] => Key::Right,
            [b'D'] => Key::Left,
            [b'H'] | [b'1', b'~'] => Key::Home,
            [b'F'] | [b'4', b'~'] => Key::End,
            [b'3', b'~'] => Key::Delete,
            _ => Key::None,
        })
    }
}

impl Editor {
    pub fn new(history: Vec<String>) -> Self {
        Self {
            history,
            hist_idx: None,
            draft: String::new(),
            buffer: Vec::new(),
            cursor: 0,
            pending: std::collections::VecDeque::new(),
        }
    }

    /// Bytes that arrived while the last command was running.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.pending.extend(bytes.iter().copied());
    }

    pub fn push_history(&mut self, line: &str) {
        if line.trim().is_empty() {
            return;
        }
        if self.history.last().map(|h| h == line).unwrap_or(false) {
            return;
        }
        self.history.push(line.to_string());
    }

    pub fn read(
        &mut self,
        mut prompt: impl FnMut() -> String,
        hooks: Hooks<'_>,
        out: &mut impl Write,
    ) -> io::Result<Read> {
        let _raw = RawMode::on()?;
        let result = self.read_inner(&mut prompt, hooks, out);
        let _ = write!(out, "\r\n");
        let _ = out.flush();
        match result {
            Ok(Some(line)) => Ok(Read::Line(line)),
            Ok(None) => Ok(Read::Eof),
            Err(e) if e.kind() == io::ErrorKind::Other && e.to_string() == "toggle" => {
                Ok(Read::PromptToggle)
            }
            Err(e) => Err(e),
        }
    }

    fn read_inner(
        &mut self,
        prompt: &mut impl FnMut() -> String,
        hooks: Hooks<'_>,
        out: &mut impl Write,
    ) -> io::Result<Option<String>> {
        self.buffer.clear();
        self.cursor = 0;
        self.hist_idx = None;
        let mut comps: Vec<String> = Vec::new();
        let mut comp_idx = 0usize;
        let mut last_prompt = prompt();
        let mut napping = false;
        let mut last_key = Instant::now();
        self.draw(&last_prompt, hooks, out)?;

        loop {
            if !napping && last_key.elapsed() > Duration::from_secs(hooks.nap_secs.max(1)) {
                napping = true;
                write!(out, "\r\x1b[K  /\\_/\\  zzz\r\n ( -.- )\r\n  > ^ <")?;
                out.flush()?;
            }
            let key = if napping {
                if self.input_ready(100)? {
                    napping = false;
                    write!(out, "\x1b[2A\r\x1b[J")?;
                    last_key = Instant::now();
                    self.draw(&last_prompt, hooks, out)?;
                    self.read_key()?
                } else {
                    continue;
                }
            } else {
                if !self.input_ready(100)? {
                    continue;
                }
                last_key = Instant::now();
                self.read_key()?
            };
            self.draw(&last_prompt, hooks, out)?;

            match key {
                Key::AltP => return Err(io::Error::other("toggle")),
                Key::CtrlC => {
                    self.buffer.clear();
                    self.cursor = 0;
                    last_prompt = prompt();
                }
                Key::CtrlD if self.buffer.is_empty() => return Ok(None),
                Key::CtrlD => {}
                Key::Eof => return Ok(None),
                Key::Enter => {
                    self.expand(hooks.abbrs);
                    let line: String = self.buffer.iter().collect();
                    self.push_history(&line);
                    return Ok(Some(line));
                }
                Key::Backspace => {
                    if self.cursor > 0 {
                        self.cursor -= 1;
                        self.buffer.remove(self.cursor);
                    }
                }
                Key::Delete => {
                    if self.cursor < self.buffer.len() {
                        self.buffer.remove(self.cursor);
                    }
                }
                Key::Left => self.cursor = self.cursor.saturating_sub(1),
                Key::Right => self.cursor = (self.cursor + 1).min(self.buffer.len()),
                Key::Home | Key::CtrlA => self.cursor = 0,
                Key::End | Key::CtrlE => self.cursor = self.buffer.len(),
                Key::CtrlU => {
                    self.buffer.clear();
                    self.cursor = 0;
                }
                Key::CtrlK => self.buffer.truncate(self.cursor),
                Key::CtrlW => {
                    while self.cursor > 0 && self.buffer[self.cursor - 1].is_whitespace() {
                        self.buffer.remove(self.cursor - 1);
                        self.cursor -= 1;
                    }
                    while self.cursor > 0 && !self.buffer[self.cursor - 1].is_whitespace() {
                        self.buffer.remove(self.cursor - 1);
                        self.cursor -= 1;
                    }
                }
                Key::Up => self.history_up(),
                Key::Down => self.history_down(),
                Key::Tab => {
                    let text: String = self.buffer.iter().collect();
                    if comps.is_empty() {
                        comps = (hooks.complete)(&text, self.cursor);
                        comp_idx = 0;
                    }
                    if !comps.is_empty() {
                        let pick = comps[comp_idx % comps.len()].clone();
                        comp_idx += 1;
                        let chars: Vec<char> = pick.chars().collect();
                        let len = chars.len();
                        self.buffer.splice(self.cursor..self.cursor, chars);
                        self.cursor += len;
                    }
                }
                Key::Char(c) => {
                    comps.clear();
                    if c == ' ' {
                        self.expand(hooks.abbrs);
                    }
                    self.buffer.insert(self.cursor, c);
                    self.cursor += 1;
                }
                Key::None => {}
            }
            if !matches!(key, Key::Tab | Key::Up | Key::Down | Key::Left | Key::Right) {
                comps.clear();
            }
            self.draw(&last_prompt, hooks, out)?;
        }
    }

    /// Replace the token before the cursor with its abbreviation expansion.
    fn expand(&mut self, abbrs: &[(String, String)]) {
        if abbrs.is_empty() {
            return;
        }
        let mut end = self.cursor;
        while end > 0 && self.buffer[end - 1].is_whitespace() {
            end -= 1;
        }
        if end == 0 {
            return;
        }
        let start = self.buffer[..end]
            .iter()
            .rposition(|c| c.is_whitespace())
            .map(|i| i + 1)
            .unwrap_or(0);
        let token: String = self.buffer[start..end].iter().collect();
        if token.is_empty() {
            return;
        }
        if let Some((_, expansion)) = abbrs.iter().find(|(name, _)| name == &token) {
            let chars: Vec<char> = expansion.chars().collect();
            let len = chars.len();
            let trailing = self.cursor - end;
            self.buffer.splice(start..end, chars);
            self.cursor = start + len + trailing;
        }
    }

    fn history_up(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let idx = match self.hist_idx {
            None => {
                self.draft = self.buffer.iter().collect();
                self.history.len() - 1
            }
            Some(0) => 0,
            Some(i) => i - 1,
        };
        self.hist_idx = Some(idx);
        self.buffer = self.history[idx].chars().collect();
        self.cursor = self.buffer.len();
    }

    fn history_down(&mut self) {
        let Some(idx) = self.hist_idx else { return };
        if idx + 1 >= self.history.len() {
            self.hist_idx = None;
            self.buffer = self.draft.chars().collect();
        } else {
            self.hist_idx = Some(idx + 1);
            self.buffer = self.history[idx + 1].chars().collect();
        }
        self.cursor = self.buffer.len();
    }

    fn draw(&self, prompt: &str, hooks: Hooks<'_>, out: &mut impl Write) -> io::Result<()> {
        let text: String = self.buffer.iter().collect();
        let suggestion = (hooks.suggest)(&text).unwrap_or_default();
        write!(out, "\r\x1b[K{prompt}{text}")?;
        if !suggestion.is_empty() {
            write!(out, "\x1b[90m{suggestion}\x1b[0m")?;
        }
        let used = visible_width(prompt) + UnicodeWidthStr::width(text.as_str());
        write!(out, "\r")?;
        if used > 0 {
            write!(out, "\x1b[{used}C")?;
        }
        out.flush()
    }
}

/// Terminal width of `s`, ignoring ANSI CSI/OSC sequences so a coloured
/// prompt does not push the cursor past the text.
fn visible_width(s: &str) -> usize {
    let mut plain = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            plain.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => {
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\x07' {
                        break;
                    }
                    if c == '\x1b' {
                        if chars.peek() == Some(&'\\') {
                            chars.next();
                        }
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    UnicodeWidthStr::width(plain.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_moves() {
        let mut e = Editor::new(vec!["one".into(), "two".into()]);
        e.history_up();
        assert_eq!(e.buffer.iter().collect::<String>(), "two");
        e.history_up();
        assert_eq!(e.buffer.iter().collect::<String>(), "one");
        e.history_down();
        assert_eq!(e.buffer.iter().collect::<String>(), "two");
        e.history_down();
        assert!(e.buffer.is_empty());
    }

    #[test]
    fn expands_abbreviation_tokens() {
        let abbrs = vec![("gs".to_string(), "git status".to_string())];
        let mut e = Editor::new(vec![]);
        e.buffer = "gs".chars().collect();
        e.cursor = 2;
        e.expand(&abbrs);
        assert_eq!(e.buffer.iter().collect::<String>(), "git status");
        e.buffer.push(' ');
        e.cursor += 1;
        e.expand(&abbrs);
        assert_eq!(e.buffer.iter().collect::<String>(), "git status ");
    }

    #[test]
    fn history_dedupes() {
        let mut e = Editor::new(vec![]);
        e.push_history("a");
        e.push_history("a");
        e.push_history(" ");
        assert_eq!(e.history, vec!["a"]);
    }

    #[test]
    fn ansi_sequences_do_not_count_as_width() {
        assert_eq!(visible_width("\x1b[31mab\x1b[0m"), 2);
        assert_eq!(visible_width("\x1b]0;title\x07ab"), 2);
        assert_eq!(visible_width("\x1b]8;;http://x\x1b\\link\x1b]8;;\x1b\\"), 4);
        assert_eq!(visible_width("\x1b[m:3 \x1b[34m~>\x1b[0m "), 6);
    }
}
