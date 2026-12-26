//! Finds the shell that the user works in.

use std::path::Path;

use clap::ValueEnum;

use super::Shell;

impl Shell {
    /// Returns the shell that Wissetty was started from. The login shell counts
    /// when the parent process is another program, and ZSH when that shell is
    /// not supported either.
    pub fn detect() -> Self {
        Self::choose(parent_name(), std::env::var("SHELL").ok())
    }

    fn choose(parent: Option<String>, login_shell: Option<String>) -> Self {
        [parent, login_shell]
            .iter()
            .flatten()
            .find_map(|name| Self::from_executable(name))
            .unwrap_or(Shell::Zsh)
    }

    /// Finds the shell for the name or path of an executable. A login shell has
    /// a `-` before its name.
    fn from_executable(executable: &str) -> Option<Self> {
        let name = Path::new(executable.trim())
            .file_name()?
            .to_str()?
            .trim_start_matches('-');
        Self::value_variants()
            .iter()
            .copied()
            .find(|shell| shell.spec().command == name)
    }
}

/// Returns the name of the parent process.
#[cfg(unix)]
fn parent_name() -> Option<String> {
    let id = std::os::unix::process::parent_id();
    if let Ok(name) = std::fs::read_to_string(format!("/proc/{id}/comm")) {
        return Some(name);
    }

    // macOS has no /proc
    let output = std::process::Command::new("ps")
        .args(["-o", "comm=", "-p", &id.to_string()])
        .output()
        .ok()?;
    String::from_utf8(output.stdout).ok()
}

/// Returns the name of the parent process.
#[cfg(not(unix))]
fn parent_name() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_choose() {
        let fixture = [
            (Some("bash\n"), Some("/bin/zsh")),
            (Some("-bash"), None),
            (Some("/opt/homebrew/bin/bash"), None),
            (Some("node"), Some("/usr/bin/bash")),
            (Some("fish"), Some("/usr/bin/fish")),
            (None, None),
        ];
        let actual = fixture
            .map(|(parent, login)| Shell::choose(parent.map(Into::into), login.map(Into::into)));
        let expected = [
            Shell::Bash,
            Shell::Bash,
            Shell::Bash,
            Shell::Bash,
            Shell::Zsh,
            Shell::Zsh,
        ];
        assert_eq!(actual, expected);
    }
}
