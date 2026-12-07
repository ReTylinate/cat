use std::io::{self, Write};
use std::path::{Path, PathBuf};

use kitty_core::paths;

use crate::fishstore;
use crate::pty::{Outcome, Pty};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Fish,
    Bash,
}

pub struct Engine {
    pty: Pty,
    pub pwd: PathBuf,
}

impl Engine {
    pub fn start(kind: Kind) -> io::Result<Self> {
        let pwd = std::env::current_dir()?;
        let pty = match kind {
            Kind::Fish => {
                let bin = fish_binary().unwrap_or_else(|| PathBuf::from("fish"));
                let mut envs: Vec<(&str, String)> = Vec::new();
                let data = fishstore::private_root()
                    .map(|root| fishstore::data_dirs(&root))
                    .or_else(|| std::env::var("XDG_DATA_DIRS").ok());
                if let Some(d) = data {
                    envs.push(("XDG_DATA_DIRS", d));
                }
                Pty::spawn(
                    &bin.display().to_string(),
                    &[
                        "-i",
                        "--no-config",
                        "-C",
                        "function fish_prompt; end; function fish_right_prompt; end",
                    ],
                    true,
                    &envs,
                )?
            }
            Kind::Bash => Pty::spawn(
                "bash",
                &["--noprofile", "--norc", "-i"],
                false,
                &[("PS1", String::new()), ("PROMPT_COMMAND", String::new())],
            )?,
        };
        let mut engine = Self { pty, pwd };
        engine.pty.drain(700);
        Ok(engine)
    }

    pub fn run(
        &mut self,
        line: &str,
        sink: &mut impl Write,
        filter: bool,
        interactive: bool,
    ) -> io::Result<Outcome> {
        if filter {
            let mut captured = Vec::new();
            let outcome = self.pty.run(line, &mut captured, interactive)?;
            let text = String::from_utf8_lossy(&captured);
            write!(sink, "{}", kitty_core::ansi::filt(&text))?;
            sink.flush()?;
            self.pwd = PathBuf::from(&outcome.pwd);
            return Ok(outcome);
        }
        let outcome = self.pty.run(line, sink, interactive)?;
        if !outcome.pwd.is_empty() {
            self.pwd = PathBuf::from(&outcome.pwd);
        }
        Ok(outcome)
    }

    /// Run without forwarding output.
    pub fn quiet(&mut self, line: &str) -> io::Result<Outcome> {
        let mut sink = Vec::new();
        let outcome = self.pty.run(line, &mut sink, false)?;
        if !outcome.pwd.is_empty() {
            self.pwd = PathBuf::from(&outcome.pwd);
        }
        Ok(outcome)
    }

    /// Load fish config in fish's own order.
    pub fn source_fish_config(&mut self) -> Vec<String> {
        let failures = Vec::new();
        let dir = paths::fish_config_dir();
        let mut files = Vec::new();
        if dir.join("config.fish").is_file() {
            files.push(dir.join("config.fish"));
        }
        let confd = dir.join("conf.d");
        if confd.is_dir() {
            if let Ok(r) = std::fs::read_dir(&confd) {
                for e in r.flatten() {
                    let p = e.path();
                    if p.extension().map(|x| x == "fish").unwrap_or(false) {
                        files.push(p);
                    }
                }
            }
        }
        files.sort();
        for f in files {
            let _ = self.quiet(&format!("source {}", quote_fish(&f)));
        }
        failures
    }

    pub fn load_fish_check(&mut self) -> Vec<String> {
        let fish = fish_binary().unwrap_or_else(|| PathBuf::from("fish"));
        let dir = paths::fish_config_dir();
        let mut bad = Vec::new();
        let mut files = Vec::new();
        if dir.join("config.fish").is_file() {
            files.push(dir.join("config.fish"));
        }
        let confd = dir.join("conf.d");
        if confd.is_dir() {
            for e in std::fs::read_dir(&confd).into_iter().flatten().flatten() {
                let p = e.path();
                if p.extension().map(|x| x == "fish").unwrap_or(false) {
                    files.push(p);
                }
            }
        }
        for f in files {
            if let Ok(o) = std::process::Command::new(&fish).arg("-n").arg(&f).output() {
                if !o.status.success() {
                    bad.push(f.display().to_string());
                }
            }
        }
        bad
    }
}

pub fn fish_binary() -> Option<PathBuf> {
    let internal = crate::fishstore::internal();
    if internal.exists() {
        return Some(internal);
    }
    None
}

pub fn quote_fish(p: &Path) -> String {
    format!(
        "'{}'",
        p.display()
            .to_string()
            .replace('\\', "\\\\")
            .replace('\'', "\\'")
    )
}

/// Read fish abbreviations as name → expansion pairs.
pub fn expand_abbreviation(line: &str, abbrs: &[(String, String)]) -> String {
    let trimmed = line.trim_start();
    let (head, tail) = match trimmed.split_once(' ') {
        Some((h, t)) => (h, t),
        None => (trimmed, ""),
    };
    let mut current = head.to_string();
    let mut hops = 0;
    while let Some((_, expansion)) = abbrs.iter().find(|(n, _)| *n == current) {
        if hops > 8 {
            break;
        }
        current = expansion.clone();
        hops += 1;
    }
    if tail.is_empty() {
        current
    } else {
        format!("{current} {tail}")
    }
}

pub fn looks_bash(line: &str) -> bool {
    let t = line.trim_start();
    let bash_words = [
        "[[ ",
        "[ ",
        "function ",
        "declare ",
        "local ",
        "export ",
        "readonly ",
        "unset ",
        "case ",
        "esac",
        "for ",
        "while ",
        "until ",
        "select ",
        "trap ",
        "shopt ",
    ];
    if bash_words.iter().any(|w| t.starts_with(w))
        && (t.contains("; do") || t.contains(" done") || t.contains(" in "))
    {
        return true;
    }
    if t.starts_with("[[") || t.starts_with("function ") || t.starts_with("declare ") {
        return true;
    }
    t.contains("$((") || t.contains("`") || t.contains(";;")
}

pub fn strip_force(line: &str) -> Option<(Kind, &str)> {
    if let Some(rest) = line.strip_prefix("bash! ") {
        return Some((Kind::Bash, rest));
    }
    if let Some(rest) = line.strip_prefix("fish! ") {
        return Some((Kind::Fish, rest));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_fish_paths() {
        assert_eq!(quote_fish(Path::new("/a b/c")), "'/a b/c'");
        assert_eq!(quote_fish(Path::new("/a'b")), "'/a\\'b'");
    }

    #[test]
    fn detects_bash() {
        assert!(looks_bash("for x in 1 2; do echo $x; done"));
        assert!(looks_bash("[[ -f x ]]"));
        assert!(looks_bash("x=$((1+2))"));
        assert!(!looks_bash("echo hi"));
    }

    #[test]
    fn abbreviations_expand_and_chain() {
        let abbrs = vec![
            ("gs".to_string(), "git status".to_string()),
            ("g".to_string(), "gs".to_string()),
        ];
        assert_eq!(expand_abbreviation("gs -s", &abbrs), "git status -s");
        assert_eq!(expand_abbreviation("g", &abbrs), "git status");
        assert_eq!(expand_abbreviation("echo g", &abbrs), "echo g");
    }

    #[test]
    fn force_prefix() {
        assert_eq!(strip_force("bash! echo hi"), Some((Kind::Bash, "echo hi")));
        assert_eq!(strip_force("fish! echo hi"), Some((Kind::Fish, "echo hi")));
        assert!(strip_force("echo").is_none());
    }
}
