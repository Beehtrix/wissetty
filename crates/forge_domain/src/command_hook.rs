use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use derive_setters::Setters;
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use strum_macros::{Display, EnumDiscriminants, EnumString};

use crate::{AgentId, ConversationId, ToolCallId, ToolName};

/// Time a hook may run when its configuration has no `timeout`.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(600);

/// Most characters of a hook's text that the model gets.
const MAX_TEXT_CHARS: usize = 10_000;

/// Most characters of a failure's cause that a warning shows.
const MAX_SHOWN_CAUSE_CHARS: usize = 200;

/// Most characters of a command that a message shows.
const MAX_SHOWN_COMMAND_CHARS: usize = 40;

/// Fields that change when or how a command runs and are not supported. A hook
/// with one of them is skipped, because it would do something else than its
/// author expects.
const UNSUPPORTED_FIELDS: [&str; 5] = ["if", "args", "shell", "async", "asyncRewake"];

/// Event for which a command hook runs, with the data that only this event has.
#[derive(Debug, Clone, PartialEq, Serialize, EnumDiscriminants)]
#[serde(tag = "hook_event_name")]
#[strum_discriminants(name(CommandHookKind))]
#[strum_discriminants(derive(Display, EnumString))]
#[strum_discriminants(doc = "Name of an event for which a command hook runs.")]
pub enum CommandHookEvent {
    /// The agent is about to call a tool.
    PreToolUse {
        /// Name of the tool
        tool_name: ToolName,
        /// Arguments of the call
        tool_input: Value,
        /// Id of the call
        tool_use_id: Option<ToolCallId>,
    },
    /// A tool ran without an error.
    PostToolUse {
        /// Name of the tool
        tool_name: ToolName,
        /// Arguments of the call
        tool_input: Value,
        /// Id of the call
        tool_use_id: Option<ToolCallId>,
        /// Text of the result
        tool_response: String,
    },
    /// The user sent a prompt.
    UserPromptSubmit {
        /// Text of the prompt
        prompt: String,
    },
    /// The agent has finished its answer.
    Stop {
        /// Whether the agent already works on because of a stop hook
        stop_hook_active: bool,
        /// Text of the last answer
        last_assistant_message: Option<String>,
    },
}

impl CommandHookEvent {
    /// Returns the name of the tool, if the event belongs to a tool call.
    pub fn tool_name(&self) -> Option<&ToolName> {
        match self {
            Self::PreToolUse { tool_name, .. } | Self::PostToolUse { tool_name, .. } => {
                Some(tool_name)
            }
            Self::UserPromptSubmit { .. } | Self::Stop { .. } => None,
        }
    }

    /// Returns the command from an `updatedInput`, or `None` if it is the same
    /// as before.
    ///
    /// # Errors
    ///
    /// Fails when the input asks for more than another command of the `shell`
    /// tool.
    fn changed_command(&self, updated: &Value) -> Result<Option<String>, &'static str> {
        const ERROR: &str = "'updatedInput' can change only the command of the shell tool";
        let Self::PreToolUse { tool_name, tool_input, .. } = self else {
            return Err(ERROR);
        };
        let fields = updated.as_object().ok_or(ERROR)?;
        let command = fields.get("command").and_then(Value::as_str).ok_or(ERROR)?;
        let is_rest_unchanged = fields
            .iter()
            .all(|(name, value)| name == "command" || tool_input.get(name) == Some(value));
        if tool_name.as_str() != "shell" || !is_rest_unchanged {
            return Err(ERROR);
        }
        let is_changed = tool_input.get("command").and_then(Value::as_str) != Some(command);
        Ok(is_changed.then(|| command.to_string()))
    }
}

/// Data that a command hook reads as JSON from its standard input.
#[derive(Debug, Clone, PartialEq, Serialize, Setters)]
#[setters(into)]
pub struct CommandHookInput {
    /// Id of the conversation
    pub session_id: ConversationId,
    /// Working directory, to which relative paths in the input refer
    pub cwd: PathBuf,
    /// Id of the agent
    pub agent_type: AgentId,
    /// The event and its data
    #[serde(flatten)]
    pub event: CommandHookEvent,
}

impl CommandHookInput {
    /// Creates the input for an event.
    ///
    /// # Arguments
    ///
    /// * `session_id` - Id of the conversation
    /// * `cwd` - Working directory
    /// * `agent_type` - Id of the agent
    /// * `event` - The event and its data
    pub fn new(
        session_id: ConversationId,
        cwd: PathBuf,
        agent_type: AgentId,
        event: CommandHookEvent,
    ) -> Self {
        Self { session_id, cwd, agent_type, event }
    }
}

/// Combined result of the hooks of one event.
#[derive(Debug, Clone, Default, PartialEq, Eq, Setters)]
#[setters(strip_option, into)]
pub struct CommandHookOutcome {
    /// Reason why a hook blocked the action
    pub block: Option<String>,
    /// Text for the model
    pub context: Option<String>,
    /// Command that the `shell` tool runs instead of the original one
    pub command: Option<String>,
    /// Messages about hooks that failed or were skipped, for the user
    pub warnings: Vec<String>,
}

impl CommandHookOutcome {
    /// Adds the result of the next hook. Its command replaces an earlier one.
    pub fn extend(&mut self, next: CommandHookOutcome) {
        self.block = self.block.take().or(next.block);
        self.context = join_texts([self.context.take(), next.context]);
        self.command = next.command.or(self.command.take());
        self.warnings.extend(next.warnings);
    }

    /// Shortens the texts for the model to the most characters it may get.
    pub fn shorten(self) -> Self {
        Self {
            block: self.block.map(|text| shorten(&text, MAX_TEXT_CHARS)),
            context: self.context.map(|text| shorten(&text, MAX_TEXT_CHARS)),
            ..self
        }
    }

    /// Returns the reason and the context as one text for the model.
    pub fn into_text(self) -> Option<String> {
        join_texts([self.block, self.context])
    }
}

/// What happens to the action when a hook fails.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Display)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum OnFailure {
    /// The user sees a warning and the action goes on
    #[default]
    Warn,
    /// The action is blocked
    Block,
}

/// Tools for which a hook runs.
#[derive(Debug, Clone)]
enum HookMatcher {
    All,
    Names(Vec<String>),
    Pattern(Regex),
}

impl HookMatcher {
    /// Reads a matcher. Letters, digits, `_`, `-`, spaces and the separators
    /// `,` and `|` are a list of names, everything else is a regular
    /// expression.
    fn parse(matcher: &str) -> Result<Self, regex::Error> {
        let matcher = matcher.trim();
        if matcher.is_empty() || matcher == "*" {
            return Ok(Self::All);
        }
        let is_list = matcher
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | ' ' | ',' | '|'));
        if is_list {
            let names = matcher
                .split([',', '|'])
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty())
                .collect();
            return Ok(Self::Names(names));
        }
        let pattern = RegexBuilder::new(matcher).case_insensitive(true).build()?;
        Ok(Self::Pattern(pattern))
    }

    /// Checks the name of a tool and the name Claude Code has for it.
    fn matches(&self, tool_name: &ToolName) -> bool {
        let name = tool_name.as_str();
        let alias = match name {
            "shell" => Some("Bash"),
            "patch" | "multi_patch" => Some("Edit"),
            "write" => Some("Write"),
            _ => None,
        };
        let mut names = std::iter::once(name).chain(alias);
        match self {
            Self::All => true,
            Self::Names(list) => {
                names.any(|name| list.iter().any(|item| item.eq_ignore_ascii_case(name)))
            }
            Self::Pattern(pattern) => names.any(|name| pattern.is_match(name)),
        }
    }
}

impl fmt::Display for HookMatcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::All => f.write_str("*"),
            Self::Names(names) => f.write_str(&names.join("|")),
            Self::Pattern(pattern) => f.write_str(&escape_line(pattern.as_str())),
        }
    }
}

/// One command from a `hooks.json`.
#[derive(Debug, Clone)]
pub struct CommandHook {
    kind: CommandHookKind,
    matcher: HookMatcher,
    command: String,
    timeout: Duration,
    on_failure: OnFailure,
}

impl CommandHook {
    /// Returns the command line for the shell.
    pub fn command(&self) -> &str {
        &self.command
    }

    /// Returns the event for which the hook runs.
    pub fn kind(&self) -> CommandHookKind {
        self.kind
    }

    /// Returns the tools for which the hook runs, for display, or `None` if its
    /// event does not belong to a tool.
    pub fn tools(&self) -> Option<String> {
        match self.kind {
            CommandHookKind::PreToolUse | CommandHookKind::PostToolUse => {
                Some(self.matcher.to_string())
            }
            CommandHookKind::UserPromptSubmit | CommandHookKind::Stop => None,
        }
    }

    /// Returns the complete command on one line, for display. Control and
    /// invisible characters are escaped, because a project can contain any
    /// text.
    pub fn command_line(&self) -> String {
        escape_line(&self.command)
    }

    /// Returns the complete command with its line breaks, for display. Other
    /// control and invisible characters are escaped.
    pub fn command_text(&self) -> String {
        let lines: Vec<_> = self.command.split('\n').map(escape_line).collect();
        lines.join("\n")
    }

    /// Returns what happens to the action when the hook fails.
    pub fn on_failure(&self) -> OnFailure {
        self.on_failure
    }

    /// Returns how long the command may run.
    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    /// Returns whether the hook runs for the event.
    pub fn matches(&self, event: &CommandHookEvent) -> bool {
        self.kind == CommandHookKind::from(event)
            && event
                .tool_name()
                .is_none_or(|name| self.matcher.matches(name))
    }

    /// Reads the result of the command from its exit code and output.
    ///
    /// # Arguments
    ///
    /// * `event` - Event for which the command ran
    /// * `exit_code` - Exit code, or `None` if a signal ended the command
    /// * `stdout` - Standard output: a JSON object, or plain text
    /// * `stderr` - Standard error, which is the reason for exit code 2
    pub fn read_output(
        &self,
        event: &CommandHookEvent,
        exit_code: Option<i32>,
        stdout: &str,
        stderr: &str,
    ) -> CommandHookOutcome {
        match exit_code {
            Some(0) => self.read_stdout(event, stdout.trim()),
            Some(2) => CommandHookOutcome::default().block(self.reason(stderr)),
            Some(code) => self.failure(&with_details(format!("exit code {code}"), stderr)),
            None => self.failure(&with_details("ended by a signal".to_string(), stderr)),
        }
    }

    /// Returns the result for a command that did not do its work.
    ///
    /// # Arguments
    ///
    /// * `cause` - Why the hook failed
    pub fn failure(&self, cause: &str) -> CommandHookOutcome {
        let message = |cause: &str| {
            format!(
                "{} hook failed: {cause} ({})",
                self.kind,
                self.shown_command()
            )
        };
        match self.on_failure {
            OnFailure::Warn => {
                let line = cause.split_whitespace().collect::<Vec<_>>().join(" ");
                let line = shorten(&escape_line(&line), MAX_SHOWN_CAUSE_CHARS);
                CommandHookOutcome::default().warnings(vec![message(&line)])
            }
            OnFailure::Block => CommandHookOutcome::default().block(message(cause)),
        }
    }

    fn read_stdout(&self, event: &CommandHookEvent, stdout: &str) -> CommandHookOutcome {
        if !stdout.starts_with('{') {
            let is_context = self.kind == CommandHookKind::UserPromptSubmit && !stdout.is_empty();
            return CommandHookOutcome {
                context: is_context.then(|| stdout.to_string()),
                ..Default::default()
            };
        }
        let output: HookOutput = match serde_json::from_str(stdout) {
            Ok(output) => output,
            Err(err) => return self.failure(&format!("invalid JSON output: {err}")),
        };
        if let Some(name) = output.unsupported() {
            return self.failure(&format!("{name} is not supported"));
        }

        let specific = output.hook_specific_output.unwrap_or_default();
        let command = match specific.updated_input {
            Some(updated) => match event.changed_command(&updated) {
                Ok(command) => command,
                Err(cause) => return self.failure(cause),
            },
            None => None,
        };
        let is_blocked = output.decision == Some(Decision::Block)
            || specific.permission_decision == Some(PermissionDecision::Deny);
        let reason = specific
            .permission_decision_reason
            .or(output.reason)
            .unwrap_or_default();
        CommandHookOutcome {
            block: is_blocked.then(|| self.reason(&reason)),
            context: specific
                .additional_context
                .filter(|text| !text.trim().is_empty()),
            command,
            warnings: Vec::new(),
        }
    }

    /// Returns the reason of a block, or a general one if the hook gave none.
    fn reason(&self, text: &str) -> String {
        match text.trim() {
            "" => format!("Blocked by the hook '{}'", self.shown_command()),
            text => text.to_string(),
        }
    }

    /// Returns the first line of the command, cut if it is long.
    fn shown_command(&self) -> String {
        let command = self.command.trim();
        let first = command.lines().next().unwrap_or_default();
        let shown = shorten(&escape_line(first), MAX_SHOWN_COMMAND_CHARS);
        if first.len() < command.len() && !shown.ends_with('…') {
            return format!("{shown}…");
        }
        shown
    }
}

/// Hooks of one `hooks.json`, in the order of the file.
#[derive(Debug, Clone, Default)]
pub struct CommandHookConfig {
    /// Hooks that can run
    pub hooks: Vec<CommandHook>,
    /// Messages about entries that were skipped
    pub warnings: Vec<String>,
}

impl CommandHookConfig {
    /// Reads the content of a `hooks.json`. An entry that is wrong or not
    /// supported is skipped with a warning and the others stay.
    ///
    /// # Arguments
    ///
    /// * `content` - Content of the file
    ///
    /// # Errors
    ///
    /// Fails when the content is not a JSON object with the object `hooks`.
    pub fn parse(content: &str) -> Result<Self, serde_json::Error> {
        let file: HookFile = serde_json::from_str(content)?;
        let mut config = Self::default();
        for (event, groups) in file.hooks {
            let Ok(kind) = event.parse::<CommandHookKind>() else {
                config.skip(&event, "the event is not supported");
                continue;
            };
            let groups: Vec<HookGroup> = match serde_json::from_value(groups) {
                Ok(groups) => groups,
                Err(err) => {
                    config.skip(&event, &err.to_string());
                    continue;
                }
            };
            for group in groups {
                match HookMatcher::parse(group.matcher.as_deref().unwrap_or_default()) {
                    Ok(matcher) => config.add(kind, &matcher, group.hooks),
                    Err(err) => config.skip(&event, &err.to_string()),
                }
            }
        }
        Ok(config)
    }

    fn add(&mut self, kind: CommandHookKind, matcher: &HookMatcher, entries: Vec<Value>) {
        for entry in entries {
            match HookEntry::parse(entry) {
                Ok(entry) => self.hooks.push(CommandHook {
                    kind,
                    matcher: matcher.clone(),
                    command: entry.command,
                    timeout: entry.timeout.map_or(DEFAULT_TIMEOUT, Duration::from_secs),
                    on_failure: entry.on_failure,
                }),
                Err(cause) => self.skip(&kind.to_string(), &cause),
            }
        }
    }

    fn skip(&mut self, event: &str, cause: &str) {
        self.warnings
            .push(escape_line(&format!("Skipped a hook for {event}: {cause}")));
    }
}

/// Whether a hook runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Display)]
pub enum CommandHookStatus {
    /// It runs.
    #[strum(to_string = "active")]
    Active,
    /// The user has not answered the question about the hook.
    #[strum(to_string = "inactive (not accepted yet)")]
    Unanswered,
    /// The user rejected the hook.
    #[strum(to_string = "inactive (rejected)")]
    Rejected,
    /// The setting `disable_hooks` turns off all hooks.
    #[strum(to_string = "inactive (disable_hooks)")]
    Disabled,
}

/// A `hooks.json` as it is now, for a list of the hooks.
#[derive(Debug, Clone)]
pub struct CommandHookFile {
    /// Path of the file
    pub path: PathBuf,
    /// Its hooks in the order in which they run, and whether they run
    pub hooks: Vec<(CommandHook, CommandHookStatus)>,
    /// Messages about entries that cannot be used
    pub warnings: Vec<String>,
}

#[derive(Deserialize)]
struct HookFile {
    hooks: Map<String, Value>,
}

#[derive(Deserialize)]
struct HookGroup {
    matcher: Option<String>,
    hooks: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HookEntry {
    command: String,
    timeout: Option<u64>,
    #[serde(default)]
    on_failure: OnFailure,
}

impl HookEntry {
    /// Reads one entry, or returns why it can't be used.
    fn parse(entry: Value) -> Result<Self, String> {
        let kind = entry.get("type").and_then(Value::as_str);
        if kind != Some("command") {
            return Err("only the type 'command' is supported".to_string());
        }
        let is_used = |name: &str| {
            entry
                .get(name)
                .is_some_and(|value| !matches!(value, Value::Null | Value::Bool(false)))
        };
        if let Some(name) = UNSUPPORTED_FIELDS.into_iter().find(|name| is_used(name)) {
            return Err(format!("the field '{name}' is not supported"));
        }
        serde_json::from_value(entry).map_err(|err| err.to_string())
    }
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Decision {
    Approve,
    Block,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum PermissionDecision {
    Allow,
    Deny,
    Ask,
    Defer,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HookOutput {
    #[serde(rename = "continue")]
    proceed: Option<bool>,
    decision: Option<Decision>,
    reason: Option<String>,
    hook_specific_output: Option<HookSpecificOutput>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HookSpecificOutput {
    permission_decision: Option<PermissionDecision>,
    permission_decision_reason: Option<String>,
    additional_context: Option<String>,
    updated_input: Option<Value>,
    updated_tool_output: Option<Value>,
    #[serde(rename = "updatedMCPToolOutput")]
    updated_mcp_tool_output: Option<Value>,
}

impl HookOutput {
    /// Returns what the hook asks for and does not get. Going on without it
    /// could allow something that the hook wanted to prevent.
    fn unsupported(&self) -> Option<&'static str> {
        if self.proceed == Some(false) {
            return Some("'continue: false'");
        }
        let specific = self.hook_specific_output.as_ref()?;
        match specific.permission_decision {
            Some(PermissionDecision::Ask) => return Some("the decision 'ask'"),
            Some(PermissionDecision::Defer) => return Some("the decision 'defer'"),
            Some(PermissionDecision::Allow | PermissionDecision::Deny) | None => {}
        }
        (specific.updated_tool_output.is_some() || specific.updated_mcp_tool_output.is_some())
            .then_some("a changed tool output")
    }
}

/// Adds the error output of a command to a cause, if there is any.
fn with_details(cause: String, stderr: &str) -> String {
    match stderr.trim() {
        "" => cause,
        details => format!("{cause}: {}", shorten(details, MAX_TEXT_CHARS)),
    }
}

/// Joins the texts that exist with a line break.
fn join_texts(texts: [Option<String>; 2]) -> Option<String> {
    let texts: Vec<String> = texts.into_iter().flatten().collect();
    (!texts.is_empty()).then(|| texts.join("\n"))
}

/// Puts a text on one line and replaces control and invisible characters with
/// their escape sequences.
fn escape_line(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '"' | '\'' | '\\' => ch.to_string(),
            _ => ch.escape_debug().to_string(),
        })
        .collect()
}

/// Cuts a text to at most `limit` characters and marks the cut.
fn shorten(text: &str, limit: usize) -> String {
    if text.chars().nth(limit).is_none() {
        return text.to_string();
    }
    let kept = text.chars().take(limit.saturating_sub(1));
    kept.chain(std::iter::once('…')).collect()
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use serde_json::json;

    use super::*;

    fn tool_event(name: &str) -> CommandHookEvent {
        CommandHookEvent::PreToolUse {
            tool_name: ToolName::new(name),
            tool_input: json!({"command": "ls"}),
            tool_use_id: Some(ToolCallId::new("call_1")),
        }
    }

    fn config(value: Value) -> CommandHookConfig {
        CommandHookConfig::parse(&value.to_string()).unwrap()
    }

    fn hook(event: &str, mut entry: Value) -> CommandHook {
        entry["type"] = json!("command");
        if entry["command"].is_null() {
            entry["command"] = json!("check");
        }
        config(json!({"hooks": {event: [{"hooks": [entry]}]}}))
            .hooks
            .remove(0)
    }

    #[test]
    fn test_matcher() {
        let fixture = [
            ("", "shell"),
            ("*", "remove"),
            ("bash", "shell"),
            ("Edit, Write", "multi_patch"),
            ("Edit|Write", "write"),
            ("write", "patch"),
            ("mcp_github_.*", "mcp_github_tool_search"),
            ("^Bash$", "shell"),
            ("^sh$", "shell"),
        ];

        let actual = fixture
            .map(|(matcher, tool)| {
                HookMatcher::parse(matcher)
                    .unwrap()
                    .matches(&ToolName::new(tool))
            })
            .to_vec();

        let expected = vec![true, true, true, true, true, false, true, true, false];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_hook_runs_only_for_its_event() {
        let fixture = config(json!({"hooks": {
            "PreToolUse": [{"matcher": "read", "hooks": [{"type": "command", "command": "a"}]}],
            "Stop": [{"matcher": "read", "hooks": [{"type": "command", "command": "b"}]}],
        }}));
        let stop = CommandHookEvent::Stop { stop_hook_active: false, last_assistant_message: None };

        let actual: Vec<Vec<&str>> = [tool_event("read"), tool_event("shell"), stop]
            .iter()
            .map(|event| {
                let hooks = fixture.hooks.iter().filter(|hook| hook.matches(event));
                hooks.map(CommandHook::command).collect()
            })
            .collect();

        let expected = vec![vec!["a"], vec![], vec!["b"]];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_hook_is_shown_on_one_line_without_control_characters() {
        let command = "make \"test\"\n\u{1b}[2J\u{202e}";
        let fixture = config(json!({"hooks": {
            "PreToolUse": [
                {"hooks": [{"type": "command", "command": command}]},
                {"matcher": "Bash, write", "hooks": [{"type": "command", "command": "a"}]},
                {"matcher": "mcp_.*", "hooks": [{"type": "command", "command": "b"}]},
            ],
            "Stop": [{"matcher": "read", "hooks": [{"type": "command", "command": "c"}]}],
        }}));

        let actual: Vec<_> = fixture
            .hooks
            .iter()
            .map(|hook| (hook.tools(), hook.command_line()))
            .collect();

        let tools = |text: &str| Some(text.to_string());
        let expected = vec![
            (tools("*"), r#"make "test"\n\u{1b}[2J\u{202e}"#.to_string()),
            (tools("Bash|write"), "a".to_string()),
            (tools("mcp_.*"), "b".to_string()),
            (None, "c".to_string()),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_unusable_entries_are_skipped_with_a_warning() {
        let command = |field: &str, value: Value| {
            let mut entry = json!({"type": "command", "command": "skipped"});
            entry[field] = value;
            entry
        };
        let fixture = json!({"hooks": {
            "Notification": [],
            "PostToolUse": [
                {"matcher": "(", "hooks": [{"type": "command", "command": "skipped"}]},
            ],
            "PreToolUse": [{"hooks": [
                {"type": "prompt", "prompt": "skipped"},
                command("if", json!("Bash(git *)")),
                command("args", json!(["a"])),
                command("shell", json!("powershell")),
                command("async", json!(true)),
                command("onFailure", json!("explode")),
                {"type": "command", "command": "kept", "async": false, "statusMessage": "x"},
            ]}],
        }});

        let actual = config(fixture);

        let commands: Vec<&str> = actual.hooks.iter().map(CommandHook::command).collect();
        assert_eq!(commands, vec!["kept"]);
        assert_eq!(actual.warnings.len(), 8);
    }

    #[test]
    fn test_file_without_hooks_is_an_error() {
        let fixture = ["{", "[]", "{}", r#"{"hooks": []}"#];
        let actual = fixture.map(|content| CommandHookConfig::parse(content).is_err());
        let expected = [true; 4];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_input_is_flat_json() {
        let id = ConversationId::generate();
        let fixture = CommandHookInput::new(
            id,
            PathBuf::from("/project"),
            AgentId::new("muse"),
            tool_event("shell"),
        );

        let actual = serde_json::to_value(&fixture).unwrap();

        let expected = json!({
            "hook_event_name": "PreToolUse",
            "session_id": id.to_string(),
            "cwd": "/project",
            "agent_type": "muse",
            "tool_name": "shell",
            "tool_input": {"command": "ls"},
            "tool_use_id": "call_1",
        });
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_exit_codes() {
        let fixture = hook("PreToolUse", json!({}));
        let event = tool_event("shell");

        let actual = vec![
            fixture.read_output(&event, Some(0), "", "noise"),
            fixture.read_output(&event, Some(0), "plain text", ""),
            fixture.read_output(&event, Some(2), "", " not allowed \n"),
            fixture.read_output(&event, Some(2), "", ""),
            fixture.read_output(&event, Some(1), "", "broken"),
            fixture.read_output(&event, None, "", ""),
        ];

        let warning = |text: &str| CommandHookOutcome::default().warnings(vec![text.to_string()]);
        let expected = vec![
            CommandHookOutcome::default(),
            CommandHookOutcome::default(),
            CommandHookOutcome::default().block("not allowed"),
            CommandHookOutcome::default().block("Blocked by the hook 'check'"),
            warning("PreToolUse hook failed: exit code 1: broken (check)"),
            warning("PreToolUse hook failed: ended by a signal (check)"),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_warning_is_one_short_line() {
        let long = "x".repeat(MAX_SHOWN_COMMAND_CHARS + 1);
        let fixture = [
            json!({"command": "first\nsecond"}),
            json!({"command": long}),
        ]
        .map(|fields| hook("PreToolUse", fields));

        let actual =
            fixture.map(|hook| hook.read_output(&tool_event("shell"), Some(1), "", "one\n  two\n"));

        let cut = "x".repeat(MAX_SHOWN_COMMAND_CHARS - 1);
        let expected = ["first".to_string(), cut].map(|command| {
            CommandHookOutcome::default().warnings(vec![format!(
                "PreToolUse hook failed: exit code 1: one two ({command}…)"
            )])
        });
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_json_decisions() {
        let fixture = hook("PreToolUse", json!({}));
        let event = CommandHookEvent::PreToolUse {
            tool_name: ToolName::new("shell"),
            tool_input: json!({"command": "git push", "cwd": "/project"}),
            tool_use_id: None,
        };
        let read = |output: Value| fixture.read_output(&event, Some(0), &output.to_string(), "");
        let update = |input: Value| read(json!({"hookSpecificOutput": {"updatedInput": input}}));

        let actual = vec![
            read(json!({"decision": "block", "reason": "no"})),
            read(json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": "denied",
            }})),
            read(json!({"hookSpecificOutput": {
                "permissionDecision": "allow",
                "additionalContext": "note",
            }})),
            update(json!({"command": "rtk git push", "cwd": "/project"})),
            update(json!({"command": "rtk git push"})),
            update(json!({"command": "git push"})),
        ];

        let expected = vec![
            CommandHookOutcome::default().block("no"),
            CommandHookOutcome::default().block("denied"),
            CommandHookOutcome::default().context("note"),
            CommandHookOutcome::default().command("rtk git push"),
            CommandHookOutcome::default().command("rtk git push"),
            CommandHookOutcome::default(),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_output_that_is_not_understood_blocks_when_configured() {
        let fixture = hook("PreToolUse", json!({"onFailure": "block"}));
        let update =
            |input: Value| json!({"hookSpecificOutput": {"updatedInput": input}}).to_string();
        let outputs = [
            json!({"continue": false}).to_string(),
            json!({"decision": "maybe"}).to_string(),
            json!({"hookSpecificOutput": {"permissionDecision": "ask"}}).to_string(),
            json!({"hookSpecificOutput": {"permissionDecision": "defer"}}).to_string(),
            update(json!({})),
            update(json!("rtk ls")),
            update(json!({"command": 1})),
            update(json!({"command": "rtk ls", "cwd": "/other"})),
            json!({"hookSpecificOutput": {"updatedToolOutput": "x"}}).to_string(),
            "{broken".to_string(),
        ];

        let other_event = CommandHookEvent::PostToolUse {
            tool_name: ToolName::new("shell"),
            tool_input: json!({"command": "ls"}),
            tool_use_id: None,
            tool_response: String::new(),
        };
        let changed = update(json!({"command": "rtk ls"}));

        let mut actual = outputs
            .map(|output| {
                fixture
                    .read_output(&tool_event("shell"), Some(0), &output, "")
                    .block
            })
            .to_vec();
        for event in [tool_event("read"), other_event] {
            actual.push(fixture.read_output(&event, Some(0), &changed, "").block);
        }

        assert!(actual.iter().all(Option::is_some), "{actual:?}");
    }

    #[test]
    fn test_plain_text_is_context_for_a_prompt() {
        let fixture = hook("UserPromptSubmit", json!({}));
        let event = CommandHookEvent::UserPromptSubmit { prompt: "Hi".to_string() };
        let actual = fixture.read_output(&event, Some(0), "branch: main\n", "");
        let expected = CommandHookOutcome::default().context("branch: main");
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_outcomes_are_combined_and_shortened() {
        let mut fixture = CommandHookOutcome::default().context("a").command("first");
        fixture.extend(CommandHookOutcome::default().command("second"));
        fixture.extend(CommandHookOutcome::default().warnings(vec!["w".to_string()]));
        fixture.extend(
            CommandHookOutcome::default()
                .context("b")
                .block("ż".repeat(MAX_TEXT_CHARS + 1)),
        );

        let actual = fixture.shorten();

        let expected = CommandHookOutcome::default()
            .context("a\nb")
            .command("second")
            .block(format!("{}…", "ż".repeat(MAX_TEXT_CHARS - 1)))
            .warnings(vec!["w".to_string()]);
        assert_eq!(actual, expected);
    }
}
