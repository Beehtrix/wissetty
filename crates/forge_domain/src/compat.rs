//! Compatibility with the names used before the application was renamed.
//!
//! Every lookup prefers the current name, so the old one only matters for
//! setups that have not been updated yet.

use std::path::{Path, PathBuf};

const PREFIX: &str = "WISSETTY_";
const LEGACY_PREFIX: &str = "FORGE_";

/// Returns the name an environment variable had before the rename.
///
/// # Arguments
/// * `name` - Current name, starting with `WISSETTY_` or `_WISSETTY_`
pub fn legacy_env_name(name: &str) -> String {
    name.replacen(PREFIX, LEGACY_PREFIX, 1)
}

/// Reads an environment variable, falling back to its name from before the
/// rename. Returns `None` when neither is set to valid unicode.
///
/// # Arguments
/// * `name` - Current name, starting with `WISSETTY_` or `_WISSETTY_`
pub fn env_var(name: &str) -> Option<String> {
    env_var_with(name, |name| std::env::var(name).ok())
}

/// Same as [`env_var`], but reads the variables through `get`.
///
/// # Arguments
/// * `name` - Current name, starting with `WISSETTY_` or `_WISSETTY_`
/// * `get` - Returns the value of the variable with the given name
pub fn env_var_with(name: &str, get: impl Fn(&str) -> Option<String>) -> Option<String> {
    get(name).or_else(|| get(&legacy_env_name(name)))
}

/// Returns the path of `name` inside `dir`, or of `legacy_name` when only that
/// file exists. A directory created before the rename is thus used in place.
///
/// # Arguments
/// * `dir` - Directory containing the file
/// * `name` - Current file name
/// * `legacy_name` - File name from before the rename
pub fn prefer_existing(dir: &Path, name: &str, legacy_name: &str) -> PathBuf {
    let path = dir.join(name);
    let legacy = dir.join(legacy_name);
    if !path.exists() && legacy.exists() {
        legacy
    } else {
        path
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    fn fixture_env(vars: &'static [(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        |name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        }
    }

    #[test]
    fn test_legacy_env_name() {
        let actual = [
            legacy_env_name("WISSETTY_EDITOR"),
            legacy_env_name("_WISSETTY_TERM_COMMANDS"),
        ];
        let expected = ["FORGE_EDITOR", "_FORGE_TERM_COMMANDS"].map(String::from);
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_env_var_prefers_current_name() {
        let fixture = fixture_env(&[("FORGE_EDITOR", "vim"), ("WISSETTY_EDITOR", "nano")]);
        let actual = env_var_with("WISSETTY_EDITOR", fixture);
        let expected = Some("nano".to_string());
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_env_var_falls_back_to_legacy_name() {
        let fixture = fixture_env(&[("FORGE_EDITOR", "vim")]);
        let actual = env_var_with("WISSETTY_EDITOR", fixture);
        let expected = Some("vim".to_string());
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_prefer_existing() {
        let fixture = tempfile::tempdir().unwrap();
        let dir = fixture.path();

        let neither = prefer_existing(dir, "new", "old");
        std::fs::write(dir.join("old"), "").unwrap();
        let only_old = prefer_existing(dir, "new", "old");
        std::fs::write(dir.join("new"), "").unwrap();
        let both = prefer_existing(dir, "new", "old");

        let actual = [neither, only_old, both];
        let expected = [dir.join("new"), dir.join("old"), dir.join("new")];
        assert_eq!(actual, expected);
    }
}
