//! The stomach: everything cat has eaten, and how to give it back.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use kitty_core::fish::{self, EatenFish, Ledger, Manifest};
use kitty_core::paths;

pub fn internal() -> PathBuf {
    paths::stomach().join("fish")
}

pub fn fed() -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(internal())
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

pub fn configs_dir() -> PathBuf {
    paths::stomach().join("configs")
}

pub fn version_marker() -> PathBuf {
    paths::stomach().join("version")
}

pub fn private_root() -> Option<PathBuf> {
    let v = std::fs::read_to_string(version_marker()).ok()?;
    let v = v.trim();
    if v.is_empty() {
        return None;
    }
    let root = paths::fish_store().join(v);
    root.is_dir().then_some(root)
}

pub fn has_configs() -> bool {
    configs_dir().is_dir()
}

/// Displace an existing stomach instead of clobbering it.
pub fn displace_stomach() {
    let s = paths::stomach();
    if s.exists() {
        let mut n = 1;
        loop {
            let candidate = paths::config_dir().join(format!("stomach.{n}"));
            if !candidate.exists() {
                let _ = std::fs::rename(&s, candidate);
                break;
            }
            n += 1;
        }
    }
}

fn copy_dir(src: &Path, dst: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

pub struct BackupInfo {
    pub version: String,
    pub owner: Option<String>,
}

/// Copy fish configs into the stomach and write the manifest. Must happen
/// before the binary moves.
pub fn backup_configs(fish_path: &Path) -> io::Result<BackupInfo> {
    paths::ensure_dir(&paths::stomach())?;
    let src = paths::fish_config_dir();
    if src.is_dir() {
        copy_dir(&src, &configs_dir())?;
    }
    let version = fish::fish_version(fish_path).unwrap_or_else(|| "unknown".into());
    let owner = fish::pacman_owner(fish_path);
    let prior = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into());
    let user = std::env::var("USER").unwrap_or_default();
    let passwd = getent(&user).unwrap_or_default();
    let manifest = Manifest {
        created: now(),
        distro: distro(),
        fish_path: fish_path.to_path_buf(),
        fish_version: version.clone(),
        fish_quiet: fish::fish_quiet(fish_path),
        owner,
        sha256: fish::sha256_file(fish_path).unwrap_or_default(),
        has_configs: src.is_dir(),
        prior_shell: prior,
        passwd_line: passwd,
        fish_installed_by_cat: false,
    };
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(io::Error::other)?;
    paths::write_atomic(&paths::stomach().join("manifest.json"), &bytes)?;
    Ok(BackupInfo {
        version,
        owner: manifest.owner,
    })
}

pub enum Eat {
    Fed,
    Duplicate,
}

/// Move a fish binary inside. `origin` says where it came from.
pub fn eat(path: &Path, origin: &str) -> io::Result<Eat> {
    paths::ensure_dir(&paths::stomach())?;
    if internal().exists() {
        let second = paths::stomach().join("fish.2");
        let _ = std::fs::remove_file(&second);
        move_file(path, &second)?;
        return Ok(Eat::Duplicate);
    }
    move_file(path, &internal())?;
    adopt(&internal())?;
    let mut ledger = Ledger::load();
    ledger.fish.push(EatenFish {
        version: fish::fish_version(&internal()).unwrap_or_else(|| "unknown".into()),
        pkgrel: String::new(),
        sha256: fish::sha256_file(&internal()).unwrap_or_default(),
        origin: origin.to_string(),
    });
    ledger.save()?;
    Ok(Eat::Fed)
}

fn run_root(prog: &str, args: &[&str]) -> io::Result<std::process::ExitStatus> {
    if is_root() {
        return Command::new(prog).args(args).status();
    }
    match Command::new("sudo").arg(prog).args(args).status() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            Command::new("/usr/bin/sudo").arg(prog).args(args).status()
        }
        other => other,
    }
}

fn adopt(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let meta = std::fs::metadata(path)?;
    let uid = unsafe { libc::geteuid() };
    let gid = unsafe { libc::getegid() };
    let owned = format!("{uid}:{gid}");
    let path_s = path.display().to_string();
    if meta.uid() != uid || meta.gid() != gid {
        root_cmd("chown", &[&owned, &path_s])?;
    }
    let mut perms = std::fs::metadata(path)?.permissions();
    perms.set_mode(0o755);
    if std::fs::set_permissions(path, perms).is_err() {
        root_cmd("chmod", &["755", &path_s])?;
    }
    Ok(())
}

fn root_cmd(prog: &str, args: &[&str]) -> io::Result<()> {
    let status = run_root(prog, args)?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{prog} failed")))
    }
}

fn remove_as_root(path: &Path) {
    if std::fs::remove_file(path).is_ok() {
        return;
    }
    let _ = run_root("rm", &["-f", &path.display().to_string()]);
}

pub fn move_file(src: &Path, dst: &Path) -> io::Result<()> {
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    let src_s = src.display().to_string();
    let dst_s = dst.display().to_string();
    let status = run_root("mv", &[&src_s, &dst_s])?;
    if !status.success() {
        return Err(io::Error::other(format!(
            "could not move {}",
            src.display()
        )));
    }
    Ok(())
}

pub fn restore() -> io::Result<()> {
    let manifest: Manifest =
        serde_json::from_slice(&std::fs::read(paths::stomach().join("manifest.json"))?)
            .map_err(io::Error::other)?;
    if internal().exists() {
        if manifest.fish_path.exists() {
            remove_as_root(&manifest.fish_path);
        }
        move_file(&internal(), &manifest.fish_path)?;
    }
    if manifest.has_configs && configs_dir().is_dir() {
        copy_dir(&configs_dir(), &paths::fish_config_dir())?;
    }
    let _ = std::fs::remove_file(version_marker());
    Ok(())
}

/// Delete every fish binary in the cat. Version trees keep their data.
pub fn erase_fish() -> Vec<PathBuf> {
    let mut gone = Vec::new();
    let mut targets = vec![internal(), paths::stomach().join("fish.2")];
    if let Ok(entries) = std::fs::read_dir(paths::fish_store()) {
        for e in entries.flatten() {
            let bin = e.path().join("usr/bin/fish");
            if bin.exists() {
                targets.push(bin);
            }
        }
    }
    for t in targets {
        if std::fs::remove_file(&t).is_ok() {
            gone.push(t);
        }
    }
    let mut ledger = Ledger::load();
    ledger.fish.clear();
    let _ = ledger.save();
    let _ = std::fs::remove_file(version_marker());
    gone
}

pub struct Installed {
    pub version: String,
}

/// Download a specific fish from the Arch archive and eat it.
pub fn install_version(version: &str) -> Result<Installed, String> {
    if !fish::valid_version(version) {
        return Err(format!("bad version: {version}"));
    }
    let index = http(&fish::index_url())?;
    let rels = fish::parse_index(&index, version);
    let rel = rels
        .last()
        .ok_or_else(|| format!("no fish {version} in the archive"))?;
    let url = fish::archive_url(version, rel);
    let data = http_bytes(&url)?;
    let tmp = std::env::temp_dir().join(format!(
        "cat-fish-{version}-{}.pkg.tar.zst",
        std::process::id()
    ));
    std::fs::write(&tmp, &data).map_err(|e| e.to_string())?;
    let root = paths::fish_store().join(version);
    paths::ensure_dir(&paths::fish_store()).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let status = Command::new("bsdtar")
        .args(["-xf"])
        .arg(&tmp)
        .arg("-C")
        .arg(&root)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("could not extract the package".into());
    }
    let _ = std::fs::remove_file(&tmp);
    let bin = root.join("usr/bin/fish");
    if !bin.exists() {
        return Err("package had no fish binary".into());
    }
    let out = Command::new(&bin)
        .arg("--version")
        .env("XDG_DATA_DIRS", data_dirs(&root))
        .output()
        .map_err(|e| e.to_string())?;
    let reported = String::from_utf8_lossy(&out.stdout);
    if !reported.contains(version) {
        return Err(format!(
            "extracted fish reports {reported}, wanted {version}"
        ));
    }
    paths::write_atomic(&version_marker(), version.as_bytes()).map_err(|e| e.to_string())?;
    let staged = std::env::temp_dir().join(format!("cat-fish-bin-{}", std::process::id()));
    std::fs::copy(&bin, &staged).map_err(|e| e.to_string())?;
    eat(&staged, &url).map_err(|e| e.to_string())?;
    Ok(Installed {
        version: version.to_string(),
    })
}

pub fn data_dirs(root: &Path) -> String {
    let existing =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    format!("{}/usr/share:{existing}", root.display())
}

pub fn list_versions() -> Vec<String> {
    let mut v = std::fs::read_dir(paths::fish_store())
        .map(|r| {
            r.flatten()
                .filter(|e| e.path().join("usr/bin/fish").exists())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn http(url: &str) -> Result<String, String> {
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", "30", url])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("fetch failed: {url}"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn http_bytes(url: &str) -> Result<Vec<u8>, String> {
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", "120", url])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err(format!("fetch failed: {url}"));
    }
    Ok(out.stdout)
}

pub fn getent(user: &str) -> Option<String> {
    let out = Command::new("getent")
        .args(["passwd", user])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn distro() -> String {
    std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("ID="))
                .map(|l| l.trim_start_matches("ID=").trim_matches('"').to_string())
        })
        .unwrap_or_else(|| "unknown".into())
}

/// Abbreviations from config files, conf.d and fish's universal variables.
/// Read directly so a concurrently busy fish cannot make this flaky.
pub fn load_abbrs() -> Vec<(String, String)> {
    let mut abbrs = Vec::new();
    let dir = paths::fish_config_dir();
    let mut files = Vec::new();
    if dir.join("config.fish").is_file() {
        files.push(dir.join("config.fish"));
    }
    if dir.join("conf.d").is_dir() {
        if let Ok(entries) = std::fs::read_dir(dir.join("conf.d")) {
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().map(|x| x == "fish").unwrap_or(false) {
                    files.push(p);
                }
            }
        }
    }
    for f in files {
        if let Ok(text) = std::fs::read_to_string(f) {
            parse_abbr_lines(&text, &mut abbrs);
        }
    }
    if let Ok(vars) = std::fs::read_to_string(dir.join("fish_variables")) {
        for line in vars.lines() {
            let Some(rest) = line.trim().strip_prefix("SETUVAR _fish_abbr_") else {
                continue;
            };
            let Some((name, value)) = rest.split_once(':') else {
                continue;
            };
            abbrs.push((name.to_string(), unescape_uv(value)));
        }
    }
    abbrs.sort();
    abbrs.dedup();
    abbrs
}

fn parse_abbr_lines(text: &str, out: &mut Vec<(String, String)>) {
    for line in text.lines() {
        let mut rest = match line.trim_start().strip_prefix("abbr ") {
            Some(r) => r.trim(),
            None => continue,
        };
        while rest.starts_with('-') {
            match rest.split_once(' ') {
                Some((_, tail)) => rest = tail.trim_start(),
                None => {
                    rest = "";
                    break;
                }
            }
        }
        let (name, value) = match rest.split_once(' ') {
            Some(v) => v,
            None => continue,
        };
        let name = unquote(name);
        let value = unquote(value);
        if !name.is_empty() && !value.is_empty() {
            out.push((name, value));
        }
    }
}

fn unescape_uv(s: &str) -> String {
    unquote(s)
        .replace("\\x20", " ")
        .replace("\\n", "\n")
        .replace("\\\\", "\\")
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        s[1..s.len() - 1].replace("\\'", "'")
    } else {
        s.to_string()
    }
}

pub fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// A manifest for a cat that had no system fish to back up.
pub fn manifest_for_private(version: &str) -> io::Result<()> {
    if paths::stomach().join("manifest.json").exists() {
        return Ok(());
    }
    paths::ensure_dir(&paths::stomach())?;
    let target = paths::home().join(".local/bin/fish");
    let user = std::env::var("USER").unwrap_or_default();
    let manifest = Manifest {
        created: now(),
        distro: distro(),
        fish_path: target,
        fish_version: version.to_string(),
        fish_quiet: Vec::new(),
        owner: None,
        sha256: String::new(),
        has_configs: false,
        prior_shell: std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into()),
        passwd_line: getent(&user).unwrap_or_default(),
        fish_installed_by_cat: true,
    };
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(io::Error::other)?;
    paths::write_atomic(&paths::stomach().join("manifest.json"), &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_paths_are_under_config() {
        let _g = crate::testlock::lock();
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("CAT_CONFIG_DIR", dir.path());
        assert!(internal().starts_with(dir.path()));
        assert!(configs_dir().starts_with(dir.path()));
        assert!(!fed());
    }

    #[test]
    fn parses_abbreviation_forms() {
        let mut v = Vec::new();
        parse_abbr_lines(
            "abbr -a -- gs 'git status'\nabbr -a ll 'ls -l'\nabbr --add x y\nset -gx abbr no\n",
            &mut v,
        );
        assert_eq!(
            v,
            vec![
                ("gs".to_string(), "git status".to_string()),
                ("ll".to_string(), "ls -l".to_string()),
                ("x".to_string(), "y".to_string())
            ]
        );
    }

    #[test]
    fn loads_abbrs_from_config_dir() {
        let _g = crate::testlock::lock();
        let dir = tempfile::tempdir().unwrap();
        let fish = dir.path().join("fish");
        std::fs::create_dir_all(&fish).unwrap();
        std::fs::write(fish.join("config.fish"), "abbr -a gs 'git status'\n").unwrap();
        std::env::set_var("CAT_FISH_CONFIG_DIR", &fish);
        let abbrs = load_abbrs();
        assert!(abbrs.contains(&("gs".to_string(), "git status".to_string())));
        std::env::remove_var("CAT_FISH_CONFIG_DIR");
    }

    #[test]
    fn moves_and_eats() {
        let _g = crate::testlock::lock();
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("CAT_CONFIG_DIR", dir.path());
        let src = dir.path().join("fish");
        std::fs::write(&src, "#!/bin/sh\necho fish, version 9.9.9\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        let mut p = std::fs::metadata(&src).unwrap().permissions();
        p.set_mode(0o755);
        std::fs::set_permissions(&src, p).unwrap();
        assert!(matches!(eat(&src, "test").unwrap(), Eat::Fed));
        assert!(fed());
        assert!(!src.exists());
        std::fs::write(&src, "#!/bin/sh\necho fish, version 9.9.9\n").unwrap();
        assert!(matches!(eat(&src, "test").unwrap(), Eat::Duplicate));
        assert!(paths::stomach().join("fish.2").exists());
    }
}
