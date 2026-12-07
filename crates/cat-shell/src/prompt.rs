use std::path::Path;
use std::process::Command;

use kitty_core::config::PromptMode;
use kitty_core::face;
use kitty_core::paths;

/// Shorten `~/projects/cat` the fish way: `~/p/c`, keeping the tail whole.
pub fn fish_short(path: &Path) -> String {
    let shortened = paths::shorten(path);
    if shortened == "~" || shortened == "/" {
        return shortened;
    }
    shortened
        .split('/')
        .map(|p| {
            if p == "~" || p.is_empty() {
                p.to_string()
            } else {
                p.chars().next().map(String::from).unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn path_prompt(cwd: &Path, mode: PromptMode) -> String {
    match mode {
        PromptMode::Fish => format!("{}> ", paths::shorten(cwd)),
        PromptMode::Short => format!("{}> ", fish_short(cwd)),
        PromptMode::Full => format!("{}> ", cwd.display()),
    }
}

/// Prefix the rendered prompt with the mood face.
pub fn decorate(face_text: &str, prompt: &str) -> String {
    format!("{face_text} {prompt}")
}

pub fn mood(fed: bool) -> &'static str {
    face::mood_face(fed)
}

fn quote(p: &Path) -> String {
    format!("'{}'", p.display().to_string().replace('\'', "\\'"))
}

/// Render the user's own `fish_prompt` in a throwaway fish process.
/// Fresh process, no line-editor echo.
pub fn fish_prompt_text(cwd: &Path) -> Option<String> {
    let bin = crate::fishstore::internal();
    let bin = if bin.exists() {
        bin
    } else {
        paths::system_fish()?
    };
    let dir = paths::fish_config_dir();
    let mut script = String::new();
    if dir.join("config.fish").is_file() {
        script.push_str(&format!("source {}; ", quote(&dir.join("config.fish"))));
    }
    if dir.join("conf.d").is_dir() {
        script.push_str(&format!(
            "for f in {}/conf.d/*.fish; source $f; end; ",
            quote(&dir)
        ));
    }
    script.push_str("if functions -q fish_prompt; fish_prompt; end");
    let mut cmd = Command::new(bin);
    cmd.arg("-c").arg(script).current_dir(cwd);
    if let Some(root) = crate::fishstore::private_root() {
        cmd.env("XDG_DATA_DIRS", crate::fishstore::data_dirs(&root));
    }
    let out = cmd.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).replace('\n', " ");
    let text = text.trim_end().to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortens_intermediate_segments() {
        std::env::set_var("HOME", "/home/tester");
        assert_eq!(fish_short(Path::new("/home/tester/projects/cat")), "~/p/c");
        assert_eq!(fish_short(Path::new("/home/tester/cat")), "~/c");
        assert_eq!(fish_short(Path::new("/tmp/very/deep/place")), "/t/v/d/p");
    }

    #[test]
    fn mode_prompts() {
        std::env::set_var("HOME", "/home/tester");
        let p = Path::new("/home/tester/projects/cat");
        assert_eq!(path_prompt(p, PromptMode::Fish), "~/projects/cat> ");
        assert_eq!(path_prompt(p, PromptMode::Short), "~/p/c> ");
        assert_eq!(decorate(":3", "x"), ":3 x");
    }
}
