//! The interactive shell.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use kitty_core::config::{Config, PromptMode};
use kitty_core::paths;
use kitty_core::satiety::{Hunger, Launch};

use crate::distro;
use crate::editor::{Editor, Hooks, Read};
use crate::engine::{self, looks_bash, strip_force, Engine, Kind};
use crate::fishstore;
use crate::prompt;
use crate::quirks;
use crate::setup;
use crate::uninstall;

#[derive(Default)]
pub struct Options {
    pub no_chsh: bool,
    pub no_hunter: bool,
}

const HEADER: &str = "cat — the con-cat-enated shell";

pub fn run(opts: Options) -> i32 {
    if let Err(e) = setup::ensure_tree() {
        eprintln!("cat: {e}");
        return 1;
    }
    let mut cfg = Config::load();
    let mut out = io::stdout();
    let mut hunger = Hunger::load();
    let fed = fishstore::fed();
    let launch = hunger.record_launch(fed);
    let first = setup::is_first_run();
    let mut fed = fed;

    if first {
        let _ = setup::write_origin(
            paths::system_fish().is_some(),
            paths::fish_config_dir().is_dir(),
        );
        let _ = setup::banner(&mut out, fed);
        if paths::stomach().exists() {
            fishstore::displace_stomach();
        }
        if fed {
            // A fish was already eaten before setup ever ran.
            let _ = writeln!(out, "Fish detected in the cat");
        } else if let Some(fish) = paths::system_fish() {
            let _ = writeln!(out, "Fish detected on your system");
            fed = eat(&mut out, &fish, &opts, &mut hunger, true);
        } else {
            let _ = writeln!(out, "No fish on your system.");
            let _ = writeln!(
                out,
                "{}",
                Hunger::starving_hint(false, hunger.hunt_lost, &distro::install_hint())
            );
        }
        if !opts.no_chsh {
            if let Err(e) = setup::set_login_shell() {
                let exe = std::env::current_exe().unwrap_or_default();
                let _ = writeln!(out, "{} ({e})", setup::chsh_failure_hint(&exe));
            }
        }
        let hash = fishstore::internal()
            .metadata()
            .map(|m| format!("{}-{}", m.len(), m.modified().is_ok()))
            .unwrap_or_default();
        let _ = setup::write_marker(&hash, !opts.no_chsh);
        if fed {
            let _ = quirks::congratulate(&mut out, true);
        }
    } else {
        match launch {
            Launch::Forgot => {
                let _ = writeln!(out, "cat forgot how to hunt.");
                let _ = writeln!(
                    out,
                    "{}",
                    Hunger::starving_hint(
                        paths::system_fish().is_some(),
                        true,
                        &distro::install_hint(),
                    )
                );
            }
            Launch::Hopeless => {
                let _ = writeln!(out, "three strikes. cat is going.");
                let _ = uninstall::tear_down(&mut out);
                quirks::sprint(&mut out);
                return 1;
            }
            Launch::Hungry => {
                if let Some(fish) = paths::system_fish().filter(|_| hunger.can_hunt()) {
                    let _ = writeln!(out, "Fish detected on your system");
                    fed = eat(&mut out, &fish, &opts, &mut hunger, false);
                    if fed {
                        let _ = quirks::congratulate(&mut out, true);
                    }
                } else if !fed {
                    let _ = writeln!(
                        out,
                        "{}",
                        Hunger::starving_hint(
                            paths::system_fish().is_some(),
                            hunger.hunt_lost,
                            &distro::install_hint(),
                        )
                    );
                }
            }
            Launch::Fed => {
                if hunger.can_hunt() {
                    if let Some(fish) = paths::system_fish() {
                        let _ = writeln!(out, "Fish detected on your system");
                        let _ = eat(&mut out, &fish, &opts, &mut hunger, false);
                    }
                }
            }
        }
    }

    let mut fish_engine = if fed {
        Engine::start(Kind::Fish).ok()
    } else {
        None
    };
    if let Some(fish) = fish_engine.as_mut() {
        let bad = fish.load_fish_check();
        fish.source_fish_config();
        if !bad.is_empty() {
            let _ = writeln!(
                out,
                "{} fish config file(s) need the bridge. cat --fish-compat-report lists them.",
                bad.len()
            );
        }
    }
    let mut bash_engine: Option<Engine> = None;
    let mut cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    let history = load_history();
    let abbrs = fishstore::load_abbrs();
    let mut editor = Editor::new(history);

    print_header(&mut out, fed);
    let mut typeahead: Vec<u8> = Vec::new();
    'outer: loop {
        if !typeahead.is_empty() {
            editor.feed(&std::mem::take(&mut typeahead));
        }
        let prompt_text = build_prompt(&mut fish_engine, &cwd, fed, cfg.prompt_mode);
        let hint_history = editor.history.clone();
        let cwd_for_comp = cwd.clone();
        let hooks = Hooks {
            nap_secs: cfg.nap_secs,
            suggest: &|buf: &str| -> Option<String> {
                if buf.is_empty() {
                    return None;
                }
                hint_history
                    .iter()
                    .rev()
                    .find(|h| h.starts_with(buf))
                    .map(|h| h[buf.len()..].to_string())
            },
            complete: &|buf: &str, cursor: usize| complete(buf, cursor, &cwd_for_comp),
            abbrs: &abbrs,
        };

        let line = match editor.read(|| prompt_text.clone(), hooks, &mut out) {
            Ok(Read::Line(l)) => l,
            Ok(Read::PromptToggle) => {
                cfg.prompt_mode = cfg.prompt_mode.next();
                let _ = cfg.save();
                continue;
            }
            Ok(Read::Eof) => {
                break 'outer;
            }
            Err(e) => {
                eprintln!("cat: editor: {e}");
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        if line.trim() == "cat cat" {
            let _ = write!(out, "{}", crate::help::HELP);
            let _ = out.flush();
            continue;
        }
        if matches!(line.trim(), "exit" | "logout") {
            break;
        }
        let _ = writeln!(out);
        save_history(&editor);

        let (forced, command) = match strip_force(&line) {
            Some((kind, rest)) => (Some(kind), rest.to_string()),
            None => (None, line.clone()),
        };
        let kind = forced.unwrap_or_else(|| {
            if fish_engine.is_none() || looks_bash(&command) {
                Kind::Bash
            } else {
                Kind::Fish
            }
        });
        let command = engine::expand_abbreviation(&command, &abbrs);
        let filter = paths::filter_state().exists() || cfg.filter_permanent;
        if filter && !cfg.filter_permanent {
            let _ = std::fs::remove_file(paths::filter_state());
        }

        let interactive = is_interactive(&command);
        let outcome = match kind {
            Kind::Fish => match fish_engine.as_mut() {
                Some(e) => e.run(&command, &mut out, filter, interactive),
                None => Ok(crate::pty::Outcome {
                    status: 127,
                    pwd: String::new(),
                    typeahead: Vec::new(),
                }),
            },
            Kind::Bash => {
                if bash_engine.is_none() {
                    bash_engine = Engine::start(Kind::Bash).ok();
                }
                match bash_engine.as_mut() {
                    Some(e) => {
                        let target = fish_engine
                            .as_ref()
                            .map(|f| f.pwd.clone())
                            .unwrap_or_else(|| cwd.clone());
                        let full = format!(
                            "cd -- {}; {command}",
                            shell_quote(&target.display().to_string())
                        );
                        e.run(&full, &mut out, filter, interactive)
                    }
                    None => Ok(crate::pty::Outcome {
                        status: 127,
                        pwd: String::new(),
                        typeahead: Vec::new(),
                    }),
                }
            }
        };
        match outcome {
            Ok(mut o) => {
                let _ = o.status;
                typeahead.append(&mut o.typeahead);
                if !o.pwd.is_empty() {
                    cwd = PathBuf::from(&o.pwd);
                }
            }
            Err(e) => eprintln!("cat: {e}"),
        }
    }

    save_history(&editor);
    if let Some(e) = fish_engine.as_ref() {
        cwd = e.pwd.clone();
    }
    if let Some(e) = bash_engine.as_ref() {
        cwd = e.pwd.clone();
    }
    let _ = cwd;
    quirks::sprint(&mut out);
    0
}

fn print_header(out: &mut impl Write, fed: bool) {
    let _ = writeln!(out, "{HEADER}");
    if fed {
        let _ = writeln!(out, "fed. cat cat for help.");
    } else {
        let _ = writeln!(out, "starving. cat --install-fish <ver> to feed it.");
    }
}

fn eat(
    out: &mut impl Write,
    fish_path: &Path,
    opts: &Options,
    hunger: &mut Hunger,
    first: bool,
) -> bool {
    if !fishstore::has_configs() {
        match fishstore::backup_configs(fish_path) {
            Ok(info) => {
                let _ = writeln!(
                    out,
                    "backed up fish configs to ~/.config/cat/stomach (fish {})",
                    info.version
                );
                if let Some(owner) = info.owner {
                    let _ = writeln!(out, "fish was owned by {owner}");
                }
            }
            Err(e) => {
                let _ = writeln!(out, "backup failed ({e}); restore will be manual");
            }
        }
    }
    let hunt_enabled = !opts.no_hunter;
    let _ = quirks::hunt(out, hunt_enabled);
    if first {
        let _ = writeln!(out);
    }
    match fishstore::eat(fish_path, "system") {
        Ok(fishstore::Eat::Fed) => {
            hunger.feed();
            true
        }
        Ok(fishstore::Eat::Duplicate) => {
            crash(out);
        }
        Err(e) => {
            let _ = writeln!(out, "the fish escaped: {e}");
            false
        }
    }
}

/// Two fish. The cat cannot hold two fish.
pub fn crash(out: &mut impl Write) -> ! {
    let _ = writeln!(out, "Two fish?");
    let _ = writeln!(out, " /\\_/\\");
    let _ = writeln!(out, " ( x_x )  too many fish");
    let _ = writeln!(out, "  > ^ <");
    let gone = fishstore::erase_fish();
    if gone.is_empty() {
        let _ = writeln!(out, "fish escaped the crash");
    } else {
        for p in &gone {
            let _ = writeln!(out, "erased {}", p.display());
        }
    }
    let _ = writeln!(
        out,
        "two fish. cat has overeaten and is uninstalling itself."
    );
    let _ = out.flush();
    let _ = uninstall::tear_down(out);
    unsafe {
        libc::signal(libc::SIGSEGV, libc::SIG_DFL);
        libc::raise(libc::SIGSEGV);
    }
    std::process::exit(139)
}

fn build_prompt(fish: &mut Option<Engine>, cwd: &Path, fed: bool, mode: PromptMode) -> String {
    let _ = fish;
    let base = match mode {
        PromptMode::Fish => prompt::fish_prompt_text(cwd)
            .unwrap_or_else(|| prompt::path_prompt(cwd, PromptMode::Fish)),
        other => prompt::path_prompt(cwd, other),
    };
    prompt::decorate(prompt::mood(fed), &base)
}

fn complete(buf: &str, cursor: usize, cwd: &Path) -> Vec<String> {
    let before = &buf[..cursor];
    let (head, last) = match before.rfind('/') {
        Some(i) => (&before[..=i], &before[i + 1..]),
        None => ("", before),
    };
    let mut out = Vec::new();
    if head.is_empty() && !before.contains(' ') {
        if let Ok(paths) = std::env::var("PATH") {
            for dir in std::env::split_paths(&paths) {
                if let Ok(entries) = std::fs::read_dir(dir) {
                    for e in entries.flatten() {
                        let name = e.file_name().to_string_lossy().to_string();
                        if name.starts_with(last) && is_exec(&e.path()) {
                            out.push(format!("{name} "));
                        }
                    }
                }
            }
        }
    }
    let dir = if head.is_empty() {
        cwd.to_path_buf()
    } else if head.starts_with('/') {
        PathBuf::from(head)
    } else {
        cwd.join(head)
    };
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(last) {
                let suffix = if e.path().is_dir() { "/" } else { " " };
                out.push(format!("{head}{name}{suffix}"));
            }
        }
    }
    out.sort();
    out.dedup();
    out.truncate(50);
    out
}

fn is_exec(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn is_interactive(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or("");
    let name = first.rsplit('/').next().unwrap_or("");
    matches!(
        name,
        "vim"
            | "nvim"
            | "vi"
            | "nano"
            | "emacs"
            | "less"
            | "more"
            | "most"
            | "man"
            | "htop"
            | "top"
            | "btop"
            | "watch"
            | "ssh"
            | "tmux"
            | "screen"
            | "fzf"
            | "lazygit"
            | "gitui"
            | "cmatrix"
    )
}

fn load_history() -> Vec<String> {
    std::fs::read_to_string(paths::shell_history())
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

fn save_history(editor: &Editor) {
    let tail: Vec<&str> = editor
        .history
        .iter()
        .rev()
        .take(2000)
        .rev()
        .map(String::as_str)
        .collect();
    let _ = std::io::stderr().flush();
    let _ = paths::write_atomic(&paths::shell_history(), tail.join("\n").as_bytes());
}
