//! What this distro uses to install a fish.

use std::process::Command;

use kitty_core::paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manager {
    Pacman,
    Apt,
    Dnf,
    Apk,
}

impl Manager {
    pub fn name(self) -> &'static str {
        match self {
            Manager::Pacman => "pacman",
            Manager::Apt => "apt-get",
            Manager::Dnf => "dnf",
            Manager::Apk => "apk",
        }
    }

    fn args(self) -> &'static [&'static str] {
        match self {
            Manager::Pacman => &["-S", "--noconfirm", "fish"],
            Manager::Apt => &["install", "-y", "fish"],
            Manager::Dnf => &["install", "-y", "fish"],
            Manager::Apk => &["add", "fish"],
        }
    }
}

pub fn manager() -> Option<Manager> {
    for (m, probe) in [
        (Manager::Pacman, "pacman"),
        (Manager::Apt, "apt-get"),
        (Manager::Dnf, "dnf"),
        (Manager::Apk, "apk"),
    ] {
        if paths::which(probe).is_some() {
            return Some(m);
        }
    }
    None
}

fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

/// Install fish with whatever package manager exists.
pub fn install_fish() -> bool {
    let Some(m) = manager() else {
        return false;
    };
    let status = if is_root() || paths::which("sudo").is_none() {
        Command::new(m.name()).args(m.args()).status()
    } else {
        Command::new("sudo").arg(m.name()).args(m.args()).status()
    };
    status.map(|s| s.success()).unwrap_or(false) && paths::system_fish().is_some()
}

pub fn install_hint() -> String {
    match manager() {
        Some(Manager::Pacman) => "sudo pacman -S fish".into(),
        Some(Manager::Apt) => "sudo apt-get install fish".into(),
        Some(Manager::Dnf) => "sudo dnf install fish".into(),
        Some(Manager::Apk) => "sudo apk add fish".into(),
        None => "install fish with your package manager".into(),
    }
}
