use std::fmt::{Display, Formatter};
use std::path::Path;

use glob::Pattern;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::operation::PermissionOperation;

/// Rule for write operations with a glob pattern
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct WriteRule {
    pub write: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
}

/// Rule for read operations with a glob pattern
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct ReadRule {
    pub read: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
}

/// Rule for execute operations with a command pattern
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct ExecuteRule {
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
}

/// Rule for network fetch operations with a URL pattern
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct Fetch {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
}

/// Rule for calls of MCP tools with a pattern for the tool name
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct McpRule {
    pub mcp: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
}

/// Rules that define what operations are covered by a policy
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Rule {
    /// Rule for write operations with a glob pattern
    Write(WriteRule),
    /// Rule for read operations with a glob pattern
    Read(ReadRule),
    /// Rule for execute operations with a command pattern
    Execute(ExecuteRule),
    /// Rule for network fetch operations with a URL pattern
    Fetch(Fetch),
    /// Rule for calls of MCP tools with a pattern for the tool name
    Mcp(McpRule),
}

impl Rule {
    /// Check if this rule matches the given operation
    pub fn matches(&self, operation: &PermissionOperation) -> bool {
        match (self, operation) {
            (Rule::Write(rule), PermissionOperation::Write { path, cwd, message: _ }) => {
                let pattern_matches = match_file(&rule.write, path, cwd);
                let dir = match &rule.dir {
                    Some(wd_pattern) => match_pattern(wd_pattern, cwd),
                    None => true, /* If no working directory pattern is specified, it matches any
                                   * directory */
                };
                pattern_matches && dir
            }
            (Rule::Read(rule), PermissionOperation::Read { path, cwd, message: _ }) => {
                let pattern_matches = match_file(&rule.read, path, cwd);
                let dir_matches = match &rule.dir {
                    Some(wd_pattern) => match_pattern(wd_pattern, cwd),
                    None => true, /* If no working directory pattern is specified, it matches any
                                   * directory */
                };
                pattern_matches && dir_matches
            }

            (Rule::Execute(rule), PermissionOperation::Execute { command: cmd, cwd }) => {
                let command_matches = match_pattern(&rule.command, cmd);
                let dir_matches = match &rule.dir {
                    Some(wd_pattern) => match_pattern(wd_pattern, cwd),
                    None => true, /* If no working directory pattern is specified, it matches any
                                   * directory */
                };
                command_matches && dir_matches
            }
            (Rule::Fetch(rule), PermissionOperation::Fetch { url, cwd, message: _ }) => {
                let url_matches = match_url(&rule.url, url);
                let dir_matches = match &rule.dir {
                    Some(wd_pattern) => match_pattern(wd_pattern, cwd),
                    None => true, /* If no working directory pattern is specified, it matches any
                                   * directory */
                };
                url_matches && dir_matches
            }
            (Rule::Mcp(rule), PermissionOperation::Mcp { tool, cwd }) => {
                let tool_matches = match_pattern(&rule.mcp, tool);
                let dir_matches = match &rule.dir {
                    Some(wd_pattern) => match_pattern(wd_pattern, cwd),
                    None => true, /* If no working directory pattern is specified, it matches any
                                   * directory */
                };
                tool_matches && dir_matches
            }
            _ => false,
        }
    }

    /// Checks if this rule matches a command only because a wildcard also
    /// covers shell syntax that can run another command, for example `git *`
    /// for `git status; rm -rf .`.
    ///
    /// Exact commands and the patterns that stand for every command do not
    /// count.
    ///
    /// # Arguments
    /// * `operation` - The operation that this rule matches
    pub(super) fn may_cover_other_commands(&self, operation: &PermissionOperation) -> bool {
        let (Rule::Execute(rule), PermissionOperation::Execute { command, .. }) = (self, operation)
        else {
            return false;
        };
        let pattern = rule.command.as_str();
        let is_exact = pattern == command || pattern == Pattern::escape(command);
        let is_everything = ["*", "**", "**/*"].contains(&pattern);
        !is_exact && !is_everything && command.contains(COMMAND_SYNTAX)
    }
}

/// Characters that can start another command or redirect output in one of the
/// supported shells. `(` covers `$(...)`, `=(...)` of zsh and `(...)` of
/// PowerShell.
const COMMAND_SYNTAX: [char; 9] = [';', '&', '|', '<', '>', '`', '(', '\n', '\r'];

/// Helper function to match a glob pattern against a path or string
fn match_pattern<P: AsRef<Path>>(pattern: &str, target: P) -> bool {
    match Pattern::new(pattern) {
        Ok(glob_pattern) => {
            let target_str = target.as_ref().to_string_lossy();
            glob_pattern.matches(&target_str)
        }
        Err(_) => false, // Invalid pattern doesn't match anything
    }
}

/// Matches a file by its path and, if it is in `cwd`, by its path relative to
/// `cwd`. A `./` at the start of the pattern is ignored.
fn match_file(pattern: &str, path: &Path, cwd: &Path) -> bool {
    let pattern = pattern.strip_prefix("./").unwrap_or(pattern);
    match_pattern(pattern, path)
        || path.strip_prefix(cwd).is_ok_and(|relative| {
            if relative.as_os_str().is_empty() {
                match_pattern(pattern, ".")
            } else {
                match_pattern(pattern, relative)
            }
        })
}

/// Matches a URL as it was written and in its normalized form, which has a
/// lower-case host, no default port and a `/` after the host.
fn match_url(pattern: &str, url: &str) -> bool {
    match_pattern(pattern, url)
        || url::Url::parse(url).is_ok_and(|url| match_pattern(pattern, url.as_str()))
}

impl Display for WriteRule {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if let Some(wd) = &self.dir {
            write!(f, "write '{}' in '{}'", self.write, wd)
        } else {
            write!(f, "write '{}'", self.write)
        }
    }
}

impl Display for ReadRule {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if let Some(wd) = &self.dir {
            write!(f, "read '{}' in '{}'", self.read, wd)
        } else {
            write!(f, "read '{}'", self.read)
        }
    }
}

impl Display for ExecuteRule {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if let Some(wd) = &self.dir {
            write!(f, "execute '{}' in '{}'", self.command, wd)
        } else {
            write!(f, "execute '{}'", self.command)
        }
    }
}

impl Display for Fetch {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if let Some(wd) = &self.dir {
            write!(f, "fetch '{}' in '{}'", self.url, wd)
        } else {
            write!(f, "fetch '{}'", self.url)
        }
    }
}

impl Display for McpRule {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if let Some(wd) = &self.dir {
            write!(f, "mcp '{}' in '{}'", self.mcp, wd)
        } else {
            write!(f, "mcp '{}'", self.mcp)
        }
    }
}

impl Display for Rule {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Rule::Write(rule) => write!(f, "{rule}"),
            Rule::Read(rule) => write!(f, "{rule}"),
            Rule::Execute(rule) => write!(f, "{rule}"),
            Rule::Fetch(rule) => write!(f, "{rule}"),
            Rule::Mcp(rule) => write!(f, "{rule}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_mcp_rule_matches_tool_name_and_directory() {
        let fixture = |mcp: &str, dir: Option<&str>| {
            Rule::Mcp(McpRule { mcp: mcp.to_string(), dir: dir.map(str::to_string) })
        };
        let operation = PermissionOperation::Mcp {
            tool: "mcp_github_tool_create_issue".to_string(),
            cwd: PathBuf::from("/home/user/project"),
        };

        let actual = [
            fixture("*", None),
            fixture("mcp_github_*", None),
            fixture("mcp_github_*", Some("/home/user/*")),
            fixture("mcp_github_*", Some("/srv/*")),
            fixture("mcp_notes_*", None),
            Rule::Execute(ExecuteRule { command: "*".to_string(), dir: None }),
        ]
        .map(|rule| rule.matches(&operation));

        let expected = [true, true, true, false, false, false];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_file_rule_matches_relative_and_absolute_patterns() {
        let fixture = |read: &str| Rule::Read(ReadRule { read: read.to_string(), dir: None });
        let operation = PermissionOperation::Read {
            path: PathBuf::from("/w/secrets/key"),
            cwd: PathBuf::from("/w"),
            message: String::new(),
        };

        let actual = [
            "secrets/**",
            "./secrets/**",
            "/w/secrets/**",
            "**/secrets/**",
            "src/**",
            "/secrets/**",
        ]
        .map(|pattern| fixture(pattern).matches(&operation));

        let expected = [true, true, true, true, false, false];
        assert_eq!(actual, expected);
    }

    fn fixture_write_operation() -> PermissionOperation {
        PermissionOperation::Write {
            path: PathBuf::from("src/main.rs"),
            cwd: PathBuf::from("/home/user/project"),
            message: "Create/overwrite file: src/main.rs".to_string(),
        }
    }

    fn fixture_patch_operation() -> PermissionOperation {
        PermissionOperation::Write {
            path: PathBuf::from("src/main.rs"),
            cwd: PathBuf::from("/home/user/project"),
            message: "Modify file: src/main.rs".to_string(),
        }
    }

    fn fixture_read_operation() -> PermissionOperation {
        PermissionOperation::Read {
            path: PathBuf::from("config/dev.yml"),
            cwd: PathBuf::from("/home/user/project"),
            message: "Read file: config/dev.yml".to_string(),
        }
    }

    fn fixture_execute_operation() -> PermissionOperation {
        PermissionOperation::Execute {
            command: "cargo build".to_string(),
            cwd: PathBuf::from("/home/user/project"),
        }
    }

    fn fixture_net_fetch_operation() -> PermissionOperation {
        PermissionOperation::Fetch {
            url: "https://api.example.com/data".to_string(),
            cwd: PathBuf::from("/home/user/project"),
            message: "Fetch content from URL: https://api.example.com/data".to_string(),
        }
    }

    #[test]
    fn test_rule_matches_write_operation() {
        let fixture = Rule::Write(WriteRule { write: "src/**/*.rs".to_string(), dir: None });
        let operation = fixture_write_operation();

        let actual = fixture.matches(&operation);

        assert_eq!(actual, true);
    }

    #[test]
    fn test_rule_matches_write_operation_with_patch_scenario() {
        let fixture = Rule::Write(WriteRule { write: "src/**/*.rs".to_string(), dir: None });
        let operation = fixture_patch_operation();

        let actual = fixture.matches(&operation);

        assert_eq!(actual, true);
    }

    #[test]
    fn test_rule_does_not_match_different_operation() {
        let fixture = Rule::Read(ReadRule { read: "config/*.yml".to_string(), dir: None });
        let operation = fixture_write_operation();

        let actual = fixture.matches(&operation);

        assert_eq!(actual, false);
    }

    #[test]
    fn test_match_pattern_exact_match() {
        let actual = match_pattern("src/main.rs", "src/main.rs");

        assert_eq!(actual, true);
    }

    #[test]
    fn test_match_pattern_glob_wildcard() {
        let actual = match_pattern("src/**/*.rs", "src/lib/main.rs");

        assert_eq!(actual, true);
    }

    #[test]
    fn test_match_pattern_no_match() {
        let actual = match_pattern("src/**/*.rs", "docs/readme.md");

        assert_eq!(actual, false);
    }

    #[test]
    fn test_execute_command_pattern_match() {
        let fixture = Rule::Execute(ExecuteRule { command: "cargo *".to_string(), dir: None });
        let operation = fixture_execute_operation();

        let actual = fixture.matches(&operation);

        assert_eq!(actual, true);
    }

    #[test]
    fn test_may_cover_other_commands_of_each_syntax() {
        let fixture = Rule::Execute(ExecuteRule { command: "git *".to_string(), dir: None });

        let actual = [
            "git status",
            "git log --format=$HOME",
            "git status; ls",
            "git status && ls",
            "git status | sh",
            "git diff > file",
            "git apply < file",
            "git log `ls`",
            "git log $(ls)",
            "git log =(ls)",
            "git status\nls",
            "git status\rls",
        ]
        .map(|command| {
            fixture.may_cover_other_commands(&PermissionOperation::Execute {
                command: command.to_string(),
                cwd: PathBuf::from("/home/user/project"),
            })
        });

        let expected = [
            false, false, true, true, true, true, true, true, true, true, true, true,
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_read_config_pattern_match() {
        let fixture = Rule::Read(ReadRule { read: "config/*.yml".to_string(), dir: None });
        let operation = fixture_read_operation();

        let actual = fixture.matches(&operation);

        assert_eq!(actual, true);
    }

    #[test]
    fn test_net_fetch_url_pattern_match() {
        let fixture =
            Rule::Fetch(Fetch { url: "https://api.example.com/*".to_string(), dir: None });
        let operation = fixture_net_fetch_operation();

        let actual = fixture.matches(&operation);

        assert_eq!(actual, true);
    }

    #[test]
    fn test_execute_working_directory_pattern_match() {
        let fixture = Rule::Execute(ExecuteRule {
            command: "cargo *".to_string(),
            dir: Some("/home/user/*".to_string()),
        });
        let operation = fixture_execute_operation();

        let actual = fixture.matches(&operation);

        assert_eq!(actual, true);
    }

    #[test]
    fn test_execute_working_directory_pattern_no_match() {
        let fixture = Rule::Execute(ExecuteRule {
            command: "cargo *".to_string(),
            dir: Some("/different/path/*".to_string()),
        });
        let operation = fixture_execute_operation();

        let actual = fixture.matches(&operation);

        assert_eq!(actual, false);
    }

    #[test]
    fn test_execute_no_working_directory_pattern_matches_any() {
        let fixture = Rule::Execute(ExecuteRule { command: "cargo *".to_string(), dir: None });
        let operation = fixture_execute_operation();

        let actual = fixture.matches(&operation);

        assert_eq!(actual, true);
    }
}
