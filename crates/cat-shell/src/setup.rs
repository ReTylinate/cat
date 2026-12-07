//! First-run setup: banner, marker, login shell. No prompts.

use std::io::Write;
use std::path::Path;

use kitty_core::paths;

pub fn is_first_run() -> bool {
    !paths::first_run_file().exists()
}

pub fn banner(out: &mut impl Write, fed: bool) -> std::io::Result<()> {
    let face = kitty_core::face::mood_face(fed);
    writeln!(out, "  /\\_/\\")?;
    writeln!(out, " ( o.o )  {face}")?;
    writeln!(out, "  > ^ <")?;
    writeln!(out, "Welcome to cat, the con-cat-enated shell.")?;
    writeln!(out, "Type cat cat for help.")?;
    Ok(())
}

pub fn write_marker(stomach_hash: &str, chsh: bool) -> std::io::Result<()> {
    let distro = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("ID="))
                .map(|l| l.trim_start_matches("ID=").trim_matches('"').to_string())
        })
        .unwrap_or_else(|| "unknown".into());
    let payload = serde_json::json!({
        "when": crate::fishstore::now(),
        "distro": distro,
        "stomach": stomach_hash,
        "chsh": chsh,
    });
    paths::write_atomic(&paths::first_run_file(), payload.to_string().as_bytes())
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Origin {
    pub fish_preexisting: bool,
    pub configs_preexisting: bool,
}

pub fn origin_path() -> std::path::PathBuf {
    paths::state_dir().join("origin.json")
}

pub fn write_origin(fish_preexisting: bool, configs_preexisting: bool) -> std::io::Result<()> {
    let origin = Origin {
        fish_preexisting,
        configs_preexisting,
    };
    paths::write_atomic(&origin_path(), serde_json::to_vec(&origin)?.as_slice())
}

pub fn read_origin() -> Origin {
    std::fs::read_to_string(origin_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn current_shell() -> String {
    let user = std::env::var("USER").unwrap_or_default();
    crate::fishstore::getent(&user)
        .and_then(|line| line.rsplit(':').next().map(str::to_string))
        .or_else(|| std::env::var("SHELL").ok())
        .unwrap_or_else(|| "/bin/bash".into())
}

fn sudo(status: std::process::ExitStatus) -> Result<(), String> {
    if status.success() {
        Ok(())
    } else {
        Err("command failed".into())
    }
}

fn escal(prog: &str, args: &[&str]) -> std::io::Result<std::process::ExitStatus> {
    if crate::fishstore::is_root() {
        std::process::Command::new(prog).args(args).status()
    } else {
        std::process::Command::new("sudo")
            .arg(prog)
            .args(args)
            .status()
    }
}

/// Make cat the login shell. `Ok(false)` means it was already set.
pub fn set_login_shell() -> Result<bool, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
    let exe_s = exe.display().to_string();
    if current_shell() == exe_s {
        return Ok(false);
    }
    let user = std::env::var("USER").map_err(|_| "no $USER".to_string())?;
    let shells = std::fs::read_to_string("/etc/shells").unwrap_or_default();
    if !shells.lines().any(|l| l.trim() == exe_s) {
        let script = format!("printf '%s\\n' '{}' >> /etc/shells", exe_s);
        sudo(escal("sh", &["-c", &script]).map_err(|e| e.to_string())?)?;
    }
    sudo(escal("chsh", &["-s", &exe_s, &user]).map_err(|e| e.to_string())?)?;
    Ok(true)
}

pub fn chsh_failure_hint(exe: &Path) -> String {
    format!(
        "could not change your shell. Run: sudo chsh -s {} {}",
        exe.display(),
        std::env::var("USER").unwrap_or_else(|_| "$USER".into())
    )
}

pub fn ensure_tree() -> std::io::Result<()> {
    kitty_core::config::ensure_tree()?;
    paths::ensure_dir(&paths::stomach())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_lifecycle() {
        let _g = crate::testlock::lock();
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("CAT_STATE_DIR", dir.path());
        assert!(is_first_run());
        write_marker("abc", true).unwrap();
        assert!(!is_first_run());
        let text = std::fs::read_to_string(paths::first_run_file()).unwrap();
        assert!(text.contains("abc"));
    }

    #[test]
    fn banner_mentions_help() {
        let mut out = Vec::new();
        banner(&mut out, true).unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("cat cat"));
        assert!(text.contains(":3"));
    }
}
