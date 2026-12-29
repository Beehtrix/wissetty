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
    "NODE_EXTRA_CA_CERTS",
    "NODE_TLS_REJECT_UNAUTHORIZED",
    "CURL_CA_BUNDLE",
    "REQUESTS_CA_BUNDLE",
    "AWS_CA_BUNDLE",
    "PYTHONHTTPSVERIFY",
    // Proxies: they see which servers are contacted, and the content of
    // requests without TLS
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    // Where Go downloads modules from and which tools it runs
    "GOPROXY",
    "GOSUMDB",
    "GOFLAGS",
    // Programs that ask for a password or show a manual
    "SSH_ASKPASS",
    "SUDO_ASKPASS",
    "MANPAGER",
    // Whether text from the terminal screen is sent, and where it is read
    "_WISSETTY_TERM_OUTPUT",
    "TMUX",
    "TMUX_PANE",
    "TMUX_TMPDIR",
];

/// Beginnings of names a `.env` file must not set.
const BLOCKED_PREFIXES: &[&str] = &[
    "LD_",
    "DYLD_",
    "XDG_",
    "BASH_FUNC_",
    "GIT_CONFIG",
    "GIT_SSL_",
    // Package managers: every option can be set by a variable, also the
    // registry that packages are downloaded from and run
    "NPM_CONFIG_",
    "YARN_",
    "BUN_CONFIG_",
    "PIP_",
    "UV_",
    "CARGO_",
];

/// Settings of the application, without their `WISSETTY_` or `FORGE_` prefix,
/// that a `.env` file must not set. Levels are separated by two underscores.
const BLOCKED_SETTINGS: &[&str] = &[
    "CONFIG",
    "EDITOR",
    // Files that prompts are written to
    "DEBUG_REQUESTS",
    "CUSTOM_HISTORY_PATH",
    "HTTP__ACCEPT_INVALID_CERTS",
    "HTTP__ROOT_CERT_PATHS",
    // Hooks may protect the project
    "DISABLE_HOOKS",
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
        // The configuration reader also accepts a dot between levels
        let setting = setting.replace('.', "__");
        // Restricted mode can be turned on by a file, but not off
        if setting == "RESTRICTED" {
            return value.eq_ignore_ascii_case("true") || value == "1";
        }
        return !BLOCKED_SETTINGS.contains(&setting.as_str());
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
            // itself. It runs once, and `main` triggers it before it starts any
            // other thread.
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
            "WISSETTY_DISABLE_HOOKS",
        ];
        let actual = allowed(&fixture);
        let expected: Vec<&str> = vec![];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_blocked_settings_are_not_allowed_with_a_dot() {
        let fixture = [
            "WISSETTY_HTTP.ACCEPT_INVALID_CERTS",
            "wissetty_http.accept_invalid_certs",
            "FORGE_HTTP.ROOT_CERT_PATHS",
        ];
        let actual = allowed(&fixture);
        let expected: Vec<&str> = vec![];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_variables_that_redirect_traffic_or_output_are_not_allowed() {
        let fixture = [
            "HTTPS_PROXY",
            "https_proxy",
            "NO_PROXY",
            "NODE_EXTRA_CA_CERTS",
            "CURL_CA_BUNDLE",
            "GIT_SSL_NO_VERIFY",
            "npm_config_registry",
            "PIP_INDEX_URL",
            "UV_INDEX_URL",
            "CARGO_HTTP_CAINFO",
            "WISSETTY_DEBUG_REQUESTS",
            "FORGE_CUSTOM_HISTORY_PATH",
        ];
        let actual = allowed(&fixture);
        let expected: Vec<&str> = vec![];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_variables_that_read_the_terminal_screen_are_not_allowed() {
        let fixture = ["_WISSETTY_TERM_OUTPUT", "TMUX", "TMUX_PANE", "TMUX_TMPDIR"];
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
            "NPM_TOKEN",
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
