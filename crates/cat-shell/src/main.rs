mod distro;
mod editor;
mod engine;
mod fishstore;
mod help;
mod prompt;
mod pty;
mod quirks;
mod setup;
mod shell;
#[cfg(test)]
mod testlock;
mod uninstall;

use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(run() as u8)
}

fn run() -> i32 {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() {
        if tty(0) && tty(1) {
            return shell::run(shell::Options::default());
        }
        return exec_real_cat(&[]);
    }
    match argv[0].as_str() {
        "cat" if argv.len() == 1 => {
            print!("{}", help::HELP);
            0
        }
        "-if" | "--install-fish" => {
            if argv.len() < 2 {
                eprintln!("cat: -if needs a fish version");
                return 2;
            }
            install(&argv[1])
        }
        "--fish-list" => {
            let versions = fishstore::list_versions();
            if versions.is_empty() {
                println!("no stored fish");
            } else {
                for v in versions {
                    println!("{v}");
                }
            }
            0
        }
        "--fish-use" => {
            if argv.len() < 2 {
                eprintln!("cat: --fish-use needs a version");
                return 2;
            }
            install(&argv[1])
        }
        "--fish-remove" => {
            if argv.len() < 2 {
                eprintln!("cat: --fish-remove needs a version");
                return 2;
            }
            let dir = kitty_core::paths::fish_store().join(&argv[1]);
            if dir.is_dir() {
                let _ = std::fs::remove_dir_all(dir);
                0
            } else {
                eprintln!("cat: no such version: {}", argv[1]);
                1
            }
        }
        "--restore-fish" => match fishstore::restore() {
            Ok(()) => {
                println!("fish put back. cat is starving now; the next launch hunts it again.");
                0
            }
            Err(e) => {
                eprintln!("cat: {e}");
                1
            }
        },
        "--hunt" => {
            let mut out = std::io::stdout();
            match quirks::hunt(&mut out, true) {
                Ok(quirks::Hunt::Spared) => 0,
                Ok(quirks::Hunt::Ate) => 0,
                Err(_) => 1,
            }
        }
        "--uninstall" => {
            let mut out = std::io::stdout();
            match uninstall::tear_down(&mut out) {
                Ok(()) => 0,
                Err(_) => 1,
            }
        }
        "--no-chsh" | "--no-hunter" => {
            let opts = shell::Options {
                no_chsh: argv.iter().any(|a| a == "--no-chsh"),
                no_hunter: argv.iter().any(|a| a == "--no-hunter"),
            };
            shell::run(opts)
        }
        "--help" | "--version" => exec_real_cat(&argv),
        _ => exec_real_cat(&argv),
    }
}

fn install(version: &str) -> i32 {
    let was_fed = fishstore::fed();
    match kitty_core::paths::system_fish() {
        Some(system) => {
            if !fishstore::has_configs() {
                let _ = fishstore::backup_configs(&system);
            }
        }
        None => {
            let _ = fishstore::manifest_for_private(version);
            let dir = kitty_core::paths::home().join(".local/bin");
            let _ = std::fs::create_dir_all(&dir);
        }
    }
    match fishstore::install_version(version) {
        Ok(installed) => {
            println!("Yummy ({})", installed.version);
            println!("Fish eaten :3");
            if was_fed {
                let mut out = std::io::stdout();
                let _ = out.flush();
                shell::crash(&mut out);
            }
            0
        }
        Err(e) => {
            eprintln!("cat: {e}");
            1
        }
    }
}

/// Hand off to the real coreutils cat, skipping ourselves in PATH.
fn exec_real_cat(args: &[String]) -> i32 {
    let me = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::canonicalize(p).ok());
    let path = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join("cat");
        if !candidate.is_file() {
            continue;
        }
        if let Some(me) = &me {
            if std::fs::canonicalize(&candidate).ok().as_ref() == Some(me) {
                continue;
            }
        }
        let err = std::process::Command::new(&candidate).args(args).exec();
        eprintln!("cat: {err}");
        return 126;
    }
    eprintln!("cat: cannot find the real cat on PATH");
    127
}

fn tty(fd: i32) -> bool {
    unsafe { libc::isatty(fd) == 1 }
}

#[allow(dead_code)]
fn home() -> PathBuf {
    kitty_core::paths::home()
}

#[allow(dead_code)]
fn version() -> &'static str {
    help::VERSION
}
