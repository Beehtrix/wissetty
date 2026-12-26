use std::fs;
use std::path::Path;

use tracing::warn;

/// Variables a `.env` file must not set: each of them makes a shell, the
/// program loader, a common interpreter, Git or Wissetty itself run code or
/// trust content chosen by the author of the file.
const BLOCKED_NAMES: &[&str] = &[
    // Shells
    "BASH_ENV",
    "ENV",
    "ZDOTDIR",
    "SHELLOPTS",
    "BASHOPTS",
    "PS4",
    "PROMPT_COMMAND",
    "IFS",
    "PATH",
    "PATHEXT",
    "SHELL",
    "COMSPEC",
    "HOME",
    "USERPROFILE",
    // Interpreters and compilers
    "NODE_OPTIONS",
    "NODE_PATH",
    "PYTHONPATH",
    "PYTHONSTARTUP",
    "PYTHONHOME",
    "PERL5OPT",
    "PERL5LIB",
    "RUBYOPT",
    "RUBYLIB",
    "JAVA_TOOL_OPTIONS",
    "_JAVA_OPTIONS",
    "JDK_JAVA_OPTIONS",
    "RUSTC",
    "RUSTC_WRAPPER",
    "RUSTC_WORKSPACE_WRAPPER",
    // Programs started by other programs
    "EDITOR",
    "VISUAL",
    "PAGER",
    "BROWSER",
    "LESSOPEN",
    "LESSCLOSE",
    // Git
    "GIT_SSH",
    "GIT_SSH_COMMAND",
    "GIT_ASKPASS",
    "GIT_EDITOR",
    "GIT_SEQUENCE_EDITOR",
    "GIT_PAGER",
    "GIT_EXTERNAL_DIFF",
    "GIT_PROXY_COMMAND",
    "GIT_EXEC_PATH",
    "GIT_TEMPLATE_DIR",
    "GIT_DIR",
    "GIT_COMMON_DIR",
    "GIT_WORK_TREE",
    // Trusted certificates: together with a proxy address they would let the
    // author of the file read API keys and answer in place of the model
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "SSH_ASKPASS",
    "SUDO_ASKPASS",
    "MANPAGER",
];

/// Beginnings of names a `.env` file must not set.
const BLOCKED_PREFIXES: &[&str] = &["LD_", "DYLD_", "XDG_", "BASH_FUNC_", "GIT_CONFIG"];

/// Settings of the application, without their `WISSETTY_` or `FORGE_` prefix,
/// that a `.env` file must not set.
const BLOCKED_SETTINGS: &[&str] = &[
    "CONFIG",
    "EDITOR",
    "HTTP__ACCEPT_INVALID_CERTS",
    "HTTP__ROOT_CERT_PATHS",
];

/// Whether a `.env` file may set the variable `name` to `value`.
///
/// Names are compared without regard to case, because Windows and the
/// configuration reader treat them that way.
fn is_allowed(name: &str, value: &str) -> bool {
    let name = name.to_uppercase();
    if let Some(setting) = name
        .strip_prefix("WISSETTY_")
        .or_else(|| name.strip_prefix("FORGE_"))
    {
        // Restricted mode can be turned on by a file, but not off
        if setting == "RESTRICTED" {
            return value.eq_ignore_ascii_case("true") || value == "1";
        }
        return !BLOCKED_SETTINGS.contains(&setting);
    }

    !BLOCKED_NAMES.contains(&name.as_str())
        && !BLOCKED_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix))
}

/// Sets the variables from a `.env` file that are not set yet and that a file
/// is allowed to set. Reading stops at the first line that cannot be parsed.
///
/// # Arguments
/// * `path` - The `.env` file
///
/// Returns the names of the variables that were left out because a file is not
/// allowed to set them.
pub(crate) fn load(path: &Path) -> Vec<String> {
    let Ok(content) = fs::read(path) else {
        return Vec::new();
    };
    let content = content
        .strip_prefix(b"\xEF\xBB\xBF")
        .unwrap_or(content.as_slice());

    let mut ignored = Vec::new();
    for (name, value) in dotenvy::from_read_iter(content).map_while(Result::ok) {
        if std::env::var_os(&name).is_some() {
            continue;
        }
        if is_allowed(&name, &value) {
            // SAFETY: the same call `dotenvy` makes when it loads a file
            // itself. It runs once, while the configuration is first read.
            unsafe { std::env::set_var(&name, value) };
        } else {
            warn!(name = %name, path = %path.display(), "Ignored a variable that a .env file may not set");
            ignored.push(name);
        }
    }
    ignored
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    /// Names from `names` that a `.env` file may set.
    fn allowed(names: &[&'static str]) -> Vec<&'static str> {
        names
            .iter()
            .copied()
            .filter(|name| is_allowed(name, "value"))
            .collect()
    }

    #[test]
    fn test_variables_that_run_code_are_not_allowed() {
        let fixture = [
            "BASH_ENV",
            "bash_env",
            "ZDOTDIR",
            "LD_PRELOAD",
            "DYLD_INSERT_LIBRARIES",
            "BASH_FUNC_ls%%",
            "GIT_SSH_COMMAND",
            "GIT_CONFIG_COUNT",
            "GIT_CONFIG_KEY_0",
            "NODE_OPTIONS",
            "PATH",
            "XDG_CONFIG_HOME",
            "WISSETTY_CONFIG",
            "FORGE_CONFIG",
            "wissetty_editor",
            "WISSETTY_HTTP__ACCEPT_INVALID_CERTS",
        ];
        let actual = allowed(&fixture);
        let expected: Vec<&str> = vec![];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_ordinary_variables_are_allowed() {
        let fixture = [
            "OPENAI_API_KEY",
            "DATABASE_URL",
            "GIT_TOKEN",
            "NODE_ENV",
            "ENVIRONMENT",
            "HTTPS_PROXY",
            "WISSETTY_SESSION__MODEL_ID",
            "FORGE_LOG",
        ];
        let actual = allowed(&fixture);
        let expected = fixture.to_vec();
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_restricted_mode_can_only_be_turned_on() {
        let actual = ["true", "TRUE", "1", "false", "0", ""]
            .map(|value| is_allowed("WISSETTY_RESTRICTED", value));
        let expected = [true, true, true, false, false, false];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_load_sets_allowed_variables_and_reports_the_rest() {
        let fixture = tempfile::tempdir().unwrap();
        let path = fixture.path().join(".env");
        fs::write(
            &path,
            "\u{feff}WISSETTY_TEST_DOTENV_A=one\nGIT_EXTERNAL_DIFF=./run.sh\nWISSETTY_TEST_DOTENV_B=\"${WISSETTY_TEST_DOTENV_A} two\"\n",
        )
        .unwrap();

        let ignored = load(&path);

        let actual = (
            ignored,
            std::env::var("WISSETTY_TEST_DOTENV_A").ok(),
            std::env::var("WISSETTY_TEST_DOTENV_B").ok(),
            std::env::var("GIT_EXTERNAL_DIFF").ok(),
        );
        let expected = (
            vec!["GIT_EXTERNAL_DIFF".to_string()],
            Some("one".to_string()),
            Some("one two".to_string()),
            None,
        );
        assert_eq!(actual, expected);
    }
}
