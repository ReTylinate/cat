use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use kitty_core::report::{FileReport, Finding, Status};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    Python,
    JavaScript,
    TypeScript,
    Shell,
    Json,
    Toml,
    C,
    Go,
    Lua,
    Markdown,
    Plain,
}

impl Language {
    pub fn name(self) -> &'static str {
        match self {
            Language::Rust => "rust",
            Language::Python => "python",
            Language::JavaScript => "javascript",
            Language::TypeScript => "typescript",
            Language::Shell => "shell",
            Language::Json => "json",
            Language::Toml => "toml",
            Language::C => "c",
            Language::Go => "go",
            Language::Lua => "lua",
            Language::Markdown => "markdown",
            Language::Plain => "plain",
        }
    }
}

pub fn language_for(path: &Path) -> Option<Language> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "rs" => Some(Language::Rust),
        "py" => Some(Language::Python),
        "js" | "mjs" | "cjs" => Some(Language::JavaScript),
        "ts" | "tsx" => Some(Language::TypeScript),
        "sh" | "bash" | "zsh" => Some(Language::Shell),
        "json" => Some(Language::Json),
        "toml" => Some(Language::Toml),
        "c" | "h" | "cpp" | "cc" | "hpp" => Some(Language::C),
        "go" => Some(Language::Go),
        "lua" => Some(Language::Lua),
        "md" | "markdown" => Some(Language::Markdown),
        "txt" | "fish" | "yaml" | "yml" | "css" | "html" => Some(Language::Plain),
        _ => None,
    }
}

#[derive(Debug, Clone, Default)]
pub struct AnalyzeOptions {
    pub no_clippy: bool,
}

pub fn analyze(path: &Path, opts: &AnalyzeOptions) -> Option<FileReport> {
    let lang = language_for(path)?;
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mut report = FileReport {
        path: path.to_path_buf(),
        language: lang.name(),
        lines: 0,
        status: Status::Healthy,
        findings: Vec::new(),
        no_tool: false,
    };
    if meta.len() > 1024 * 1024 {
        report.status = Status::Skipped;
        report
            .findings
            .push(Finding::info("size", None, "larger than 1 MiB"));
        return Some(report);
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.iter().take(8192).any(|b| *b == 0) {
        report.status = Status::Skipped;
        report
            .findings
            .push(Finding::info("binary", None, "binary file"));
        return Some(report);
    }
    let content = String::from_utf8_lossy(&bytes).to_string();
    report.lines = content.lines().count();
    if content.trim().is_empty() {
        report
            .findings
            .push(Finding::info("empty", None, "empty file"));
        report.verdict();
        return Some(report);
    }

    syntax_check(path, lang, &content, &mut report);
    heuristics(path, lang, &content, &mut report);
    if lang == Language::Rust && !opts.no_clippy {
        clippy(path, &mut report);
    }
    report.verdict();
    Some(report)
}

fn syntax_check(path: &Path, lang: Language, content: &str, r: &mut FileReport) {
    match lang {
        Language::Rust => {
            if let Err(e) = syn::parse_file(content) {
                let line = e.span().start().line;
                r.findings
                    .push(Finding::error("parse", Some(line), e.to_string()));
            }
        }
        Language::Json => {
            if let Err(e) = serde_json::from_str::<serde_json::Value>(content) {
                let line = e.line();
                r.findings
                    .push(Finding::error("parse", Some(line), e.to_string()));
            }
        }
        Language::Toml => {
            if let Err(e) = toml::from_str::<toml::Value>(content) {
                let line = e.span().map(|s| s.start);
                r.findings
                    .push(Finding::error("parse", line, e.to_string()));
            }
        }
        Language::Python => {
            let script = "import sys;compile(sys.stdin.read(),sys.argv[1],'exec')";
            run_syntax(
                "python3",
                &["-c", script, &path.display().to_string()],
                content,
                r,
            );
        }
        Language::JavaScript => run_syntax("node", &["--check"], content, r),
        Language::Shell => {
            let tmp = tempfile_path(path);
            if std::fs::write(&tmp, content).is_ok() {
                run_syntax("bash", &["-n", &tmp.display().to_string()], "", r);
                let _ = std::fs::remove_file(tmp);
            }
        }
        Language::TypeScript => {
            if let Some(tsc) = which("tsc") {
                run_syntax(&tsc, &["--noEmit", "--allowJs"], content, r);
            } else {
                r.no_tool = true;
            }
        }
        Language::Go => {
            if which("gofmt").is_some() {
                run_syntax("gofmt", &["-e"], content, r);
            } else {
                r.no_tool = true;
            }
        }
        Language::Lua => {
            if which("luac").is_some() {
                let tmp = tempfile_path(path);
                if std::fs::write(&tmp, content).is_ok() {
                    run_syntax("luac", &["-p", &tmp.display().to_string()], "", r);
                    let _ = std::fs::remove_file(tmp);
                }
            } else {
                r.no_tool = true;
            }
        }
        Language::C => {
            if which("gcc").is_some() {
                let tmp = tempfile_path(path);
                if std::fs::write(&tmp, content).is_ok() {
                    run_syntax("gcc", &["-fsyntax-only", &tmp.display().to_string()], "", r);
                    let _ = std::fs::remove_file(tmp);
                }
            } else {
                r.no_tool = true;
            }
        }
        _ => {}
    }
}

fn run_syntax(prog: &str, args: &[&str], stdin: &str, r: &mut FileReport) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = match Command::new(prog)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => {
            r.no_tool = true;
            return;
        }
    };
    if let Some(mut sin) = child.stdin.take() {
        let _ = sin.write_all(stdin.as_bytes());
    }
    let out = match child.wait_with_output() {
        Ok(o) => o,
        Err(_) => return,
    };
    if out.status.success() {
        return;
    }
    let text = String::from_utf8_lossy(&out.stderr);
    let first = text
        .lines()
        .find(|l| l.contains("error") || l.contains("syntax") || l.contains("invalid"))
        .unwrap_or_else(|| text.lines().next().unwrap_or("syntax error"))
        .trim();
    let line = first
        .split(':')
        .nth(1)
        .and_then(|s| s.trim().parse::<usize>().ok());
    r.findings
        .push(Finding::error("parse", line, truncate(first, 200)));
}

fn heuristics(_path: &Path, lang: Language, content: &str, r: &mut FileReport) {
    let mut unwraps = 0usize;
    let mut long_fns: Vec<(usize, usize)> = Vec::new();
    let mut fn_start: Option<(usize, i32)> = None; // line, depth at start
    let mut depth = 0i32;
    let mut nested = 0usize;
    let mut commented_code = 0usize;

    for (idx, line) in content.lines().enumerate() {
        let n = idx + 1;
        let trimmed = line.trim();
        if trimmed.starts_with("<<<<<<<") || trimmed.starts_with(">>>>>>>") {
            r.findings
                .push(Finding::error("merge", Some(n), "merge marker"));
        }
        if trimmed.contains("dbg!") || trimmed.contains("console.log(") {
            r.findings
                .push(Finding::warn("debug", Some(n), "leftover debug output"));
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("todo") || lower.starts_with("fixme") || lower.starts_with("// todo") {
            r.findings
                .push(Finding::info("todo", Some(n), "unfinished thought"));
        }
        if matches!(lang, Language::Rust | Language::TypeScript) && trimmed.contains("unwrap()") {
            unwraps += 1;
        }
        if lang == Language::Rust && trimmed.contains("panic!") {
            r.findings
                .push(Finding::info("panic", Some(n), "panics on purpose"));
        }
        if lang == Language::Rust && trimmed.contains("unsafe") {
            r.findings
                .push(Finding::info("unsafe", Some(n), "unsafe block"));
        }
        if line.len() > 120 {
            r.findings.push(Finding::info(
                "long-line",
                Some(n),
                format!("{} columns", line.len()),
            ));
        }
        let is_comment =
            trimmed.starts_with("//") || trimmed.starts_with('#') || trimmed.starts_with("--");
        let body = trimmed
            .trim_start_matches('/')
            .trim_start_matches('#')
            .trim_start_matches('-')
            .trim();
        let codey = body.ends_with(';')
            || [
                "fn ", "let ", "pub ", "use ", "impl ", "if ", "for ", "while ", "return ",
                "echo ", "print(", "console.",
            ]
            .iter()
            .any(|k| body.starts_with(k));
        if is_comment && codey && commented_code < 3 {
            r.findings.push(Finding::info(
                "commented-code",
                Some(n),
                "commented-out code",
            ));
            commented_code += 1;
        }

        for ch in line.chars() {
            if ch == '{' {
                depth += 1;
            } else if ch == '}' {
                depth -= 1;
            }
        }
        let indent = line.chars().take_while(|c| c.is_whitespace()).count() / 4;
        if indent > 4 && indent > nested {
            nested = indent;
            r.findings.push(Finding::warn(
                "nesting",
                Some(n),
                format!("{indent} levels deep"),
            ));
        }
        let defs_fn = trimmed.starts_with("fn ")
            || trimmed.starts_with("pub fn ")
            || trimmed.starts_with("def ")
            || trimmed.starts_with("function ");
        if defs_fn && fn_start.is_none() {
            fn_start = Some((n, depth));
        }
        if let Some((start, d0)) = fn_start {
            if depth <= d0 && n > start {
                long_fns.push((start, n - start));
                fn_start = None;
            }
        }
    }
    for (start, len) in long_fns {
        if len > 150 {
            r.findings.push(Finding::error(
                "long-fn",
                Some(start),
                format!("{len} lines"),
            ));
        } else if len > 80 {
            r.findings.push(Finding::warn(
                "long-fn",
                Some(start),
                format!("{len} lines"),
            ));
        }
    }
    if unwraps > (r.lines / 25).max(1) {
        r.findings
            .push(Finding::warn("unwrap", None, format!("{unwraps} unwraps")));
    }
    if !content.contains("test") && matches!(lang, Language::Rust) {
        r.findings
            .push(Finding::info("tests", None, "no tests in file"));
    }
}

fn clippy(path: &Path, r: &mut FileReport) {
    let Some(dir) = crate_root(path) else { return };
    let cached = cache().lock().unwrap();
    let findings = match cached.get(&dir) {
        Some(v) => v.clone(),
        None => {
            drop(cached);
            let v = run_clippy(&dir);
            cache().lock().unwrap().insert(dir, v.clone());
            v
        }
    };
    let key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    for (p, finding) in findings {
        if p == key || p == *path {
            r.findings.push(finding);
        }
    }
}

fn run_clippy(dir: &Path) -> Vec<(PathBuf, Finding)> {
    let out = std::process::Command::new("cargo")
        .args(["clippy", "--quiet", "--message-format", "short"])
        .current_dir(dir)
        .env("CARGO_TERM_COLOR", "never")
        .output();
    let Ok(out) = out else { return Vec::new() };
    let mut findings = Vec::new();
    for line in String::from_utf8_lossy(&out.stderr).lines() {
        let mut parts = line.splitn(4, ':');
        let file = parts.next().unwrap_or_default();
        let num = parts.next().and_then(|s| s.trim().parse::<usize>().ok());
        let rest = parts.collect::<Vec<_>>().join(":");
        let Some(num) = num else { continue };
        let (severity, msg) = if let Some(m) = rest
            .split_once("error:")
            .or_else(|| rest.split_once("error["))
        {
            (true, m.1.to_string())
        } else if let Some(m) = rest.split_once("warning:") {
            (false, m.1.to_string())
        } else {
            continue;
        };
        let finding = if severity {
            Finding::error("clippy", Some(num), truncate(msg.trim(), 200))
        } else {
            Finding::warn("clippy", Some(num), truncate(msg.trim(), 200))
        };
        findings.push((PathBuf::from(file), finding));
    }
    findings
}

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

type Cache = HashMap<PathBuf, Vec<(PathBuf, Finding)>>;

fn crate_root(path: &Path) -> Option<PathBuf> {
    let mut dir = path.parent()?;
    loop {
        if dir.join("Cargo.toml").exists() {
            return Some(dir.to_path_buf());
        }
        dir = dir.parent()?;
    }
}

fn tempfile_path(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    std::env::temp_dir().join(format!("tricolon-{}-{}", std::process::id(), name))
}

fn which(name: &str) -> Option<String> {
    kitty_core::paths::which(name).map(|p| p.display().to_string())
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n).collect::<String>() + "…"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn analyze_str(name: &str, body: &str) -> FileReport {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(name);
        std::fs::write(&p, body).unwrap();
        analyze(&p, &AnalyzeOptions { no_clippy: true }).unwrap()
    }

    #[test]
    fn healthy_rust() {
        let r = analyze_str("a.rs", "fn main() {\n    println!(\"hi\");\n}\n");
        assert_eq!(r.status, Status::Healthy);
    }

    #[test]
    fn broken_rust_fails() {
        let r = analyze_str("a.rs", "fn main( {");
        assert_eq!(r.status, Status::Fail);
        assert_eq!(r.findings[0].rule, "parse");
    }

    #[test]
    fn merge_marker_fails() {
        let r = analyze_str("a.py", "print('a')\n<<<<<<< HEAD\n");
        assert_eq!(r.status, Status::Fail);
    }

    #[test]
    fn broken_json_fails() {
        let r = analyze_str("a.json", "{\"a\": }");
        assert_eq!(r.status, Status::Fail);
    }

    #[test]
    fn binary_skipped() {
        let r = analyze_str("a.rs", "a\0b");
        assert_eq!(r.status, Status::Skipped);
    }

    #[test]
    fn unknown_extension() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.zzz");
        std::fs::write(&p, "x").unwrap();
        assert!(analyze(&p, &AnalyzeOptions::default()).is_none());
    }

    #[test]
    fn nested_warns() {
        let body = "fn a() {\n    if x {\n        if y {\n            if z {\n                if w {\n                    if q {\n                        go();\n                    }\n                }\n            }\n        }\n    }\n}\n";
        let r = analyze_str("a.rs", body);
        assert!(r.findings.iter().any(|f| f.rule == "nesting"));
    }
}
