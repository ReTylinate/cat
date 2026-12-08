//! Giving up: restore fish, return the shell, delete cat.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use kitty_core::fish::Manifest;
use kitty_core::paths;

use crate::fishstore;

fn root(prog: &str, args: &[&str]) -> bool {
    let status = if fishstore::is_root() {
        Command::new(prog).args(args).status()
    } else {
        Command::new("sudo").arg(prog).args(args).status()
    };
    status.map(|s| s.success()).unwrap_or(false)
}

fn manifest() -> Option<Manifest> {
    let bytes = std::fs::read(paths::stomach().join("manifest.json")).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn ensure_fish() -> bool {
    if paths::system_fish().is_some() {
        return true;
    }
    crate::distro::install_fish()
}

fn restore_configs_only() -> std::io::Result<()> {
    let src = fishstore::configs_dir();
    if src.is_dir() {
        let dst = paths::fish_config_dir();
        std::fs::create_dir_all(&dst)?;
        copy_tree(&src, &dst)?;
    }
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            std::fs::create_dir_all(&target)?;
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn set_shell(shell: &str) -> bool {
    let user = std::env::var("USER").unwrap_or_default();
    let in_shells = std::fs::read_to_string("/etc/shells")
        .map(|s| s.lines().any(|l| l.trim() == shell))
        .unwrap_or(false);
    if !in_shells {
        let _ = root(
            "sh",
            &["-c", &format!("printf '%s\\n' '{shell}' >> /etc/shells")],
        );
    }
    root("chsh", &["-s", shell, &user])
}

fn remove_if_ours(path: &Path) {
    let is_ours = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| {
            matches!(
                n,
                "cat" | "catsh" | ":3" | "tricolon" | "tricolon.exe" | "catsh.exe"
            )
        })
        .unwrap_or(false);
    if !is_ours {
        return;
    }
    if path.symlink_metadata().is_ok() {
        let _ = std::fs::remove_file(path);
    }
}

fn remove_self() -> Vec<PathBuf> {
    let mut removed = Vec::new();
    let exe = std::env::current_exe().ok();
    let canonical = exe.as_ref().and_then(|p| std::fs::canonicalize(p).ok());
    let dir = exe.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
    let mut targets = Vec::new();
    if let Some(e) = &exe {
        targets.push(e.clone());
    }
    if let Some(c) = &canonical {
        targets.push(c.clone());
    }
    if let Some(d) = &dir {
        for name in [
            "catsh",
            "cat",
            ":3",
            "tricolon",
            "catsh.exe",
            "cat.exe",
            "tricolon.exe",
        ] {
            targets.push(d.join(name));
        }
        // A ./bin -> compile target install keeps its pieces one level up.
        if let Some(parent) = d.parent() {
            for name in [":3", "tricolon"] {
                targets.push(parent.join("bin").join(name));
            }
        }
    }
    for p in [
        PathBuf::from("/usr/local/bin/cat"),
        PathBuf::from("/usr/local/bin/catsh"),
    ] {
        if p.symlink_metadata().is_ok() {
            targets.push(p);
        }
    }
    for p in [
        "/usr/local/bin/cat",
        "/usr/local/bin/:3",
        "/usr/local/bin/tricolon",
    ] {
        targets.push(PathBuf::from(p));
    }
    targets.sort();
    targets.dedup();
    for t in targets {
        let before = t.exists() || t.symlink_metadata().is_ok();
        remove_if_ours(&t);
        if before && t.symlink_metadata().is_err() {
            removed.push(t);
        }
    }
    removed
}

fn drop_shells_entry() {
    let Some(exe) = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::canonicalize(p).ok())
    else {
        return;
    };
    let exe = exe.display().to_string();
    let _ = root(
        "sh",
        &[
            "-c",
            &format!("sed -i '\\|^'\"'\"'{0}'\"'\"'$|d' /etc/shells", exe),
        ],
    );
    let _ = root("sh", &["-c", "sed -i '\\|^/usr/bin/catsh$|d' /etc/shells"]);
}

/// Restore only what the user already had, then remove cat.
pub fn tear_down(out: &mut impl Write) -> std::io::Result<()> {
    let man = manifest();
    let origin = crate::setup::read_origin();
    writeln!(out, "cat is uninstalling itself.")?;
    if origin.fish_preexisting {
        if ensure_fish() {
            writeln!(out, "fish is installed")?;
        } else {
            writeln!(
                out,
                "could not install fish; run {}",
                crate::distro::install_hint()
            )?;
        }
    } else {
        writeln!(
            out,
            "no fish was here when cat arrived; leaving it that way"
        )?;
        let _ = std::fs::remove_file(fishstore::internal());
    }
    if origin.configs_preexisting && man.as_ref().map(|m| m.has_configs).unwrap_or(false) {
        match fishstore::restore() {
            Ok(()) => writeln!(out, "fish configs restored")?,
            Err(_) => match restore_configs_only() {
                Ok(()) => writeln!(out, "fish configs restored")?,
                Err(e) => writeln!(out, "could not restore configs: {e}")?,
            },
        }
    } else if origin.configs_preexisting {
        match restore_configs_only() {
            Ok(()) => writeln!(out, "fish configs restored")?,
            Err(e) => writeln!(out, "could not restore configs: {e}")?,
        }
    } else {
        writeln!(out, "no fish configs were here when cat arrived")?;
    }
    let previous = man
        .as_ref()
        .map(|m| m.prior_shell.clone())
        .or_else(|| std::env::var("SHELL").ok())
        .filter(|s| Path::new(s).exists())
        .or_else(|| paths::system_fish().map(|p| p.display().to_string()))
        .unwrap_or_else(|| "/bin/bash".into());
    if set_shell(&previous) {
        writeln!(out, "login shell returned to {previous}")?;
    } else {
        writeln!(
            out,
            "could not change your shell back; run: chsh -s {previous}"
        )?;
    }
    let removed = remove_self();
    for p in &removed {
        let _ = writeln!(out, "removed {}", p.display());
    }
    drop_shells_entry();
    let _ = writeln!(out, "stomach kept at ~/.config/cat/stomach");
    let _ = writeln!(out, "your fish is your fish again.");
    out.flush()?;
    Ok(())
}
