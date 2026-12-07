use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_catsh")
}

fn path_with(dir: &std::path::Path) -> std::ffi::OsString {
    let mut paths = vec![dir.to_path_buf()];
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    std::env::join_paths(paths).unwrap()
}

#[test]
fn cat_cat_prints_help() {
    let out = Command::new(bin()).arg("cat").output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("con-cat-enated shell"));
    assert!(text.contains("--install-fish"));
}

#[test]
fn other_args_go_to_real_cat() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("f.txt");
    std::fs::write(&file, "hello\nworld\n").unwrap();

    let out = Command::new(bin())
        .arg(&file)
        .env("PATH", path_with(dir.path()))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "hello\nworld\n");

    let out = Command::new(bin())
        .args(["-n", file.to_str().unwrap()])
        .env("PATH", path_with(dir.path()))
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "     1\thello\n     2\tworld\n"
    );

    let out = Command::new(bin())
        .arg("--version")
        .env("PATH", path_with(dir.path()))
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("GNU coreutils"));
}

#[test]
fn help_flag_is_coreutils_help() {
    let out = Command::new(bin()).arg("--help").output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.starts_with("Usage: "));
    assert!(text.contains("Concatenate FILE"));
    assert!(!text.contains("con-cat-enated"));
}

#[test]
fn fish_flags_without_args_are_usage_errors() {
    for flag in ["-if", "--fish-use", "--fish-remove"] {
        let out = Command::new(bin()).arg(flag).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{flag}");
    }
}

#[test]
fn non_tty_no_args_acts_like_cat() {
    use std::io::Write;
    let mut child = Command::new(bin())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"piped\n").unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "piped\n");
}
