use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use forge_app::domain::{
    CommandHook, CommandHookConfig, CommandHookFile, CommandHookInput, CommandHookOutcome,
    CommandHookStatus, McpTrustResponse,
};
use forge_app::{
    CommandHookService, CommandInfra, EnvironmentInfra, FileInfoInfra, FileReaderInfra,
    FileWriterInfra, UserInfra, compute_hash,
};
use forge_config::ForgeConfig;
use tokio::sync::OnceCell;

use crate::trust::{TrustDetails, TrustGate, trust_details};

/// Runs the commands from the `hooks.json` of the user and of the project.
pub struct ForgeCommandHookService<I> {
    infra: Arc<I>,
    trust: TrustGate<I>,
    /// Read once, so that an agent cannot change its own hooks by editing a
    /// file during a session.
    hooks: OnceCell<Vec<CommandHook>>,
}

impl<I> ForgeCommandHookService<I> {
    /// Creates the service. The files are read when the first event happens.
    pub fn new(infra: Arc<I>) -> Self {
        Self {
            trust: TrustGate::new(infra.clone()),
            infra,
            hooks: OnceCell::new(),
        }
    }
}

impl<I> ForgeCommandHookService<I>
where
    I: EnvironmentInfra<Config = ForgeConfig>
        + FileInfoInfra
        + FileReaderInfra
        + FileWriterInfra
        + UserInfra
        + CommandInfra,
{
    /// Reads the hooks of the user and then those of the project. A file that
    /// cannot be used gives a warning.
    async fn load(&self) -> CommandHookConfig {
        let mut config = CommandHookConfig::default();
        if self.is_disabled() {
            return config;
        }
        for (path, is_project) in self.paths() {
            match self.load_file(&path, is_project).await {
                Ok(file) => {
                    config.hooks.extend(file.hooks);
                    config.warnings.extend(file.warnings);
                }
                Err(err) => config
                    .warnings
                    .push(format!("Hooks in {} do not run: {err:#}", path.display())),
            }
        }
        config
    }

    fn is_disabled(&self) -> bool {
        self.infra
            .get_config()
            .is_ok_and(|config| config.disable_hooks)
    }

    /// Returns the files that can have hooks, in the order in which they run,
    /// and whether the file belongs to the project.
    fn paths(&self) -> Vec<(PathBuf, bool)> {
        let env = self.infra.get_environment();
        let user_path = env.hooks_user_path();
        let local_path = env.hooks_local_path();
        // Both are the same file when the project is the home directory
        if local_path == user_path {
            return vec![(user_path, false)];
        }
        vec![(user_path, false), (local_path, true)]
    }

    /// Reads a file without a check whether its hooks may run. Returns nothing
    /// if there is no file.
    async fn read_file(&self, path: &Path) -> anyhow::Result<Option<(String, CommandHookConfig)>> {
        if !self.infra.is_file(path).await.unwrap_or(false) {
            return Ok(None);
        }
        let content = self.infra.read_utf8(path).await?;
        let config = CommandHookConfig::parse(&content).context("The file is not valid")?;
        Ok(Some((content, config)))
    }

    async fn load_file(&self, path: &Path, is_project: bool) -> anyhow::Result<CommandHookConfig> {
        let Some((content, config)) = self.read_file(path).await? else {
            return Ok(CommandHookConfig::default());
        };
        // The question is only needed if there is something to run
        if !is_project || config.hooks.is_empty() {
            return Ok(config);
        }

        let answer = self
            .trust
            .check(
                &self.infra.get_environment().hooks_trust_path(),
                path,
                compute_hash(&content),
                "Run the hooks of this project?",
                |changed| {
                    Ok(TrustDetails {
                        text: summarize(&config.hooks),
                        commands: Some(trust_details(
                            path,
                            "Accept only if you trust these commands and the scripts they run. \
                             The scripts can change later without a new question.",
                            &list_commands(&config.hooks),
                            changed,
                        )),
                    })
                },
            )
            .await?;
        match answer {
            Some(McpTrustResponse::Accept) => Ok(config),
            Some(McpTrustResponse::Reject) => Ok(CommandHookConfig::default()),
            None => anyhow::bail!("You have not accepted the file"),
        }
    }

    /// Returns whether the hooks of a file run, without a question.
    async fn status(
        &self,
        path: &Path,
        is_project: bool,
        content: &str,
    ) -> anyhow::Result<CommandHookStatus> {
        if self.is_disabled() {
            return Ok(CommandHookStatus::Disabled);
        }
        if !is_project {
            return Ok(CommandHookStatus::Active);
        }
        let store_path = self.infra.get_environment().hooks_trust_path();
        let answer = self
            .trust
            .saved_answer(&store_path, path, &compute_hash(content))
            .await?;
        Ok(match answer {
            Some(McpTrustResponse::Accept) => CommandHookStatus::Active,
            Some(McpTrustResponse::Reject) => CommandHookStatus::Rejected,
            None => CommandHookStatus::Unanswered,
        })
    }

    async fn run_hook(&self, hook: &CommandHook, cwd: &Path, input: String) -> CommandHookOutcome {
        let output = self
            .infra
            .execute_command_with_input(
                hook.command().to_string(),
                cwd.to_path_buf(),
                input,
                hook.timeout(),
            )
            .await;
        match output {
            Ok(output) => hook.read_output(output.exit_code, &output.stdout, &output.stderr),
            Err(err) => hook.failure(&format!("{err:#}")),
        }
    }
}

#[async_trait::async_trait]
impl<I> CommandHookService for ForgeCommandHookService<I>
where
    I: EnvironmentInfra<Config = ForgeConfig>
        + FileInfoInfra
        + FileReaderInfra
        + FileWriterInfra
        + UserInfra
        + CommandInfra,
{
    async fn run_command_hooks(&self, input: CommandHookInput) -> CommandHookOutcome {
        let mut outcome = CommandHookOutcome::default();
        let hooks = self
            .hooks
            .get_or_init(|| async {
                let config = self.load().await;
                // Shown once, with the first event
                outcome.warnings = config.warnings;
                config.hooks
            })
            .await;

        for hook in hooks.iter().filter(|hook| hook.matches(&input.event)) {
            let next = match serde_json::to_string(&input) {
                Ok(json) => self.run_hook(hook, &input.cwd, json).await,
                Err(err) => hook.failure(&err.to_string()),
            };
            outcome.extend(next);
            if outcome.block.is_some() {
                break;
            }
        }
        outcome.shorten()
    }

    async fn list_command_hooks(&self) -> anyhow::Result<Vec<CommandHookFile>> {
        let mut files = Vec::new();
        for (path, is_project) in self.paths() {
            let (content, config) = match self.read_file(&path).await {
                Ok(Some(file)) => file,
                Ok(None) => continue,
                Err(err) => {
                    let warnings = vec![format!("{err:#}")];
                    (String::new(), CommandHookConfig { hooks: vec![], warnings })
                }
            };
            let status = self.status(&path, is_project, &content).await?;
            files.push(CommandHookFile { path, status, config });
        }
        Ok(files)
    }
}

/// Returns the number of hooks and their events, for the trust question.
fn summarize(hooks: &[CommandHook]) -> String {
    let mut events: Vec<_> = hooks.iter().map(|hook| hook.kind().to_string()).collect();
    // The hooks of one event are next to each other
    events.dedup();
    let count = match hooks.len() {
        1 => "1 hook is".to_string(),
        count => format!("{count} hooks are"),
    };
    format!("{count} new or changed: {}", events.join(", "))
}

/// Returns one line with the complete command for every hook.
fn list_commands(hooks: &[CommandHook]) -> String {
    let lines: Vec<_> = hooks
        .iter()
        .map(|hook| {
            let tools = hook.tools().map(|tools| format!(" ({tools})"));
            format!(
                "{}{}: {}",
                hook.kind(),
                tools.unwrap_or_default(),
                hook.command_line()
            )
        })
        .collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};
    use std::sync::Mutex;
    use std::time::Duration;

    use bytes::Bytes;
    use fake::{Fake, Faker};
    use forge_app::domain::{
        AgentId, CommandHookEvent, CommandOutput, ConfigOperation, ConversationId, Environment,
        FileInfo, ToolName,
    };
    use pretty_assertions::assert_eq;
    use serde_json::json;

    use super::*;

    /// In-memory files, the answer to the trust question and the commands that
    /// were run. A command `exit N` ends with this code, `slow` takes too long
    /// and every other one succeeds.
    struct MockInfra {
        environment: Environment,
        config: ForgeConfig,
        files: Mutex<HashMap<PathBuf, String>>,
        answer: Option<McpTrustResponse>,
        /// Chooses `Show commands` when the question offers it
        shows_commands: bool,
        prompts: Mutex<Vec<String>>,
        commands: Mutex<Vec<String>>,
    }

    impl MockInfra {
        fn new() -> Self {
            let environment: Environment = Faker.fake();
            Self {
                environment: environment
                    .cwd(PathBuf::from("/project"))
                    .base_path(PathBuf::from("/base")),
                config: ForgeConfig::default(),
                files: Default::default(),
                answer: None,
                shows_commands: false,
                prompts: Default::default(),
                commands: Default::default(),
            }
        }

        fn answer(mut self, answer: McpTrustResponse) -> Self {
            self.answer = Some(answer);
            self
        }

        fn user_hooks(self, commands: &[&str]) -> Self {
            let path = self.environment.hooks_user_path();
            self.file(path, &hooks_fixture(commands))
        }

        fn project_hooks(self, commands: &[&str]) -> Self {
            let path = self.environment.hooks_local_path();
            self.file(path, &hooks_fixture(commands))
        }

        fn file(self, path: PathBuf, content: &str) -> Self {
            self.files.lock().unwrap().insert(path, content.to_string());
            self
        }
    }

    impl EnvironmentInfra for MockInfra {
        type Config = ForgeConfig;

        fn get_env_var(&self, _key: &str) -> Option<String> {
            None
        }

        fn get_env_vars(&self) -> BTreeMap<String, String> {
            BTreeMap::new()
        }

        fn get_environment(&self) -> Environment {
            self.environment.clone()
        }

        fn get_config(&self) -> anyhow::Result<ForgeConfig> {
            Ok(self.config.clone())
        }

        async fn update_environment(&self, _ops: Vec<ConfigOperation>) -> anyhow::Result<()> {
            unimplemented!()
        }
    }

    #[async_trait::async_trait]
    impl FileInfoInfra for MockInfra {
        async fn is_binary(&self, _path: &Path) -> anyhow::Result<bool> {
            unimplemented!()
        }

        async fn is_file(&self, path: &Path) -> anyhow::Result<bool> {
            Ok(self.files.lock().unwrap().contains_key(path))
        }

        async fn exists(&self, path: &Path) -> anyhow::Result<bool> {
            self.is_file(path).await
        }

        async fn file_size(&self, _path: &Path) -> anyhow::Result<u64> {
            unimplemented!()
        }
    }

    #[async_trait::async_trait]
    impl FileReaderInfra for MockInfra {
        async fn read_utf8(&self, path: &Path) -> anyhow::Result<String> {
            let files = self.files.lock().unwrap();
            files.get(path).cloned().context("File not found")
        }

        fn read_batch_utf8(
            &self,
            _batch_size: usize,
            _paths: Vec<PathBuf>,
        ) -> impl futures::Stream<Item = (PathBuf, anyhow::Result<String>)> + Send {
            futures::stream::empty()
        }

        async fn read(&self, _path: &Path) -> anyhow::Result<Vec<u8>> {
            unimplemented!()
        }

        async fn range_read_utf8(
            &self,
            _path: &Path,
            _start_line: u64,
            _end_line: u64,
        ) -> anyhow::Result<(String, FileInfo)> {
            unimplemented!()
        }
    }

    #[async_trait::async_trait]
    impl FileWriterInfra for MockInfra {
        async fn write(&self, path: &Path, contents: Bytes) -> anyhow::Result<()> {
            let contents = String::from_utf8(contents.to_vec())?;
            self.files
                .lock()
                .unwrap()
                .insert(path.to_path_buf(), contents);
            Ok(())
        }

        async fn append(&self, _path: &Path, _contents: Bytes) -> anyhow::Result<()> {
            unimplemented!()
        }

        async fn write_temp(
            &self,
            _prefix: &str,
            _ext: &str,
            _content: &str,
        ) -> anyhow::Result<PathBuf> {
            unimplemented!()
        }
    }

    #[async_trait::async_trait]
    impl UserInfra for MockInfra {
        async fn prompt_question(&self, _question: &str) -> anyhow::Result<Option<String>> {
            unimplemented!()
        }

        async fn select_one<T: Clone + std::fmt::Display + Send + 'static>(
            &self,
            _message: &str,
            _options: Vec<T>,
        ) -> anyhow::Result<Option<T>> {
            unimplemented!()
        }

        async fn select_one_with_details<T: Clone + std::fmt::Display + Send + 'static>(
            &self,
            _message: &str,
            details: &str,
            options: Vec<T>,
        ) -> anyhow::Result<Option<T>> {
            self.prompts.lock().unwrap().push(details.to_string());
            let answer = self.answer.as_ref().map(ToString::to_string);
            let find = |text: Option<String>| {
                let mut options = options.iter();
                options.find(|option| Some(option.to_string()) == text)
            };
            let shown = find(Some("Show commands".to_string())).filter(|_| self.shows_commands);
            Ok(shown.or_else(|| find(answer)).cloned())
        }

        async fn select_many<T: std::fmt::Display + Clone + Send + 'static>(
            &self,
            _message: &str,
            _options: Vec<T>,
        ) -> anyhow::Result<Option<Vec<T>>> {
            unimplemented!()
        }
    }

    #[async_trait::async_trait]
    impl CommandInfra for MockInfra {
        async fn execute_command(
            &self,
            _command: String,
            _working_dir: PathBuf,
            _silent: bool,
            _env_vars: Option<Vec<String>>,
        ) -> anyhow::Result<CommandOutput> {
            unimplemented!()
        }

        async fn execute_command_raw(
            &self,
            _command: &str,
            _working_dir: PathBuf,
            _env_vars: Option<Vec<String>>,
        ) -> anyhow::Result<std::process::ExitStatus> {
            unimplemented!()
        }

        async fn execute_command_with_input(
            &self,
            command: String,
            _working_dir: PathBuf,
            _input: String,
            _timeout: Duration,
        ) -> anyhow::Result<CommandOutput> {
            self.commands.lock().unwrap().push(command.clone());
            if command == "slow" {
                anyhow::bail!("timed out after 1 seconds");
            }
            let exit_code = command
                .strip_prefix("exit ")
                .map_or(0, |code| code.parse().unwrap());
            Ok(CommandOutput {
                stdout: String::new(),
                stderr: String::new(),
                exit_code: Some(exit_code),
                command,
            })
        }
    }

    /// Content of a `hooks.json` that runs the commands before every tool
    fn hooks_fixture(commands: &[&str]) -> String {
        let hooks: Vec<_> = commands
            .iter()
            .map(|command| json!({ "type": "command", "command": command }))
            .collect();
        json!({ "hooks": { "PreToolUse": [{ "hooks": hooks }] } }).to_string()
    }

    fn input_fixture() -> CommandHookInput {
        CommandHookInput::new(
            ConversationId::generate(),
            PathBuf::from("/project"),
            AgentId::new("sage"),
            CommandHookEvent::PreToolUse {
                tool_name: ToolName::new("shell"),
                tool_input: json!({ "command": "ls" }),
                tool_use_id: None,
            },
        )
    }

    /// Runs the hooks of a new start of the application. Returns the outcome,
    /// the commands and the number of questions of this start.
    async fn run(infra: &Arc<MockInfra>) -> (CommandHookOutcome, Vec<String>, usize) {
        infra.commands.lock().unwrap().clear();
        infra.prompts.lock().unwrap().clear();
        let outcome = ForgeCommandHookService::new(infra.clone())
            .run_command_hooks(input_fixture())
            .await;
        let commands = infra.commands.lock().unwrap().clone();
        let prompts = infra.prompts.lock().unwrap().len();
        (outcome, commands, prompts)
    }

    fn commands(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    #[tokio::test]
    async fn test_user_hooks_run_before_project_hooks_until_a_block() {
        let fixture = Arc::new(
            MockInfra::new()
                .answer(McpTrustResponse::Accept)
                .user_hooks(&["user"])
                .project_hooks(&["exit 2", "never"]),
        );

        let actual = run(&fixture).await;

        let expected = (
            CommandHookOutcome::default().block("Blocked by the hook 'exit 2'"),
            commands(&["user", "exit 2"]),
            1,
        );
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_question_is_short_until_the_commands_are_wanted() {
        let long = "x".repeat(200);
        let mut fixture = MockInfra::new()
            .answer(McpTrustResponse::Accept)
            .project_hooks(&["first\n\u{1b}[2J", &long]);
        fixture.shows_commands = true;
        let path = fixture.environment.hooks_local_path();
        let fixture = Arc::new(fixture);

        let (_, ran, _) = run(&fixture).await;

        let actual = fixture.prompts.lock().unwrap().clone();
        let expected = vec![
            "2 hooks are new or changed: PreToolUse".to_string(),
            format!(
                "This file is new.\nAccept only if you trust these commands and the scripts they \
                 run. The scripts can change later without a new question.\n{}\n\nPreToolUse \
                 (*): first\\n\\u{{1b}}[2J\nPreToolUse (*): {long}",
                path.display()
            ),
        ];
        assert_eq!(actual, expected);
        assert_eq!(ran.len(), 2);
    }

    /// Lists the hooks of a new start as status, commands and warnings
    async fn list(infra: &Arc<MockInfra>) -> Vec<(CommandHookStatus, Vec<String>, Vec<String>)> {
        ForgeCommandHookService::new(infra.clone())
            .list_command_hooks()
            .await
            .unwrap()
            .into_iter()
            .map(|file| {
                let hooks = file.config.hooks.iter();
                let commands = hooks.map(CommandHook::command_line).collect();
                (file.status, commands, file.config.warnings)
            })
            .collect()
    }

    #[tokio::test]
    async fn test_list_shows_the_saved_answer() {
        let mut actual = Vec::new();
        for answer in [
            None,
            Some(McpTrustResponse::Accept),
            Some(McpTrustResponse::Reject),
        ] {
            let mut fixture = MockInfra::new().project_hooks(&["project"]);
            fixture.answer = answer;
            let fixture = Arc::new(fixture);
            run(&fixture).await;
            actual.extend(list(&fixture).await);
        }

        let expected = [
            CommandHookStatus::Unanswered,
            CommandHookStatus::Active,
            CommandHookStatus::Rejected,
        ]
        .map(|status| (status, commands(&["project"]), vec![]))
        .to_vec();
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_list_does_not_ask_run_or_save() {
        let fixture = Arc::new(
            MockInfra::new()
                .answer(McpTrustResponse::Accept)
                .user_hooks(&["user"])
                .project_hooks(&["project"]),
        );
        let files = fixture.files.lock().unwrap().clone();

        let actual = list(&fixture).await;

        let expected = vec![
            (CommandHookStatus::Active, commands(&["user"]), vec![]),
            (
                CommandHookStatus::Unanswered,
                commands(&["project"]),
                vec![],
            ),
        ];
        assert_eq!(actual, expected);
        assert_eq!(*fixture.files.lock().unwrap(), files);
        assert!(fixture.prompts.lock().unwrap().is_empty());
        assert!(fixture.commands.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_list_shows_disabled_hooks_and_wrong_files() {
        let mut fixture = MockInfra::new().user_hooks(&["user"]);
        fixture.config.disable_hooks = true;
        let path = fixture.environment.hooks_local_path();
        let fixture = Arc::new(fixture.file(path, "[]"));

        let actual = list(&fixture).await;

        let (status, hooks, warnings) = actual.last().unwrap();
        assert_eq!(
            actual.first().unwrap(),
            &(CommandHookStatus::Disabled, commands(&["user"]), vec![])
        );
        assert_eq!((status, hooks.len()), (&CommandHookStatus::Disabled, 0));
        assert!(
            warnings
                .first()
                .unwrap()
                .starts_with("The file is not valid")
        );
    }

    #[tokio::test]
    async fn test_saved_answer_is_used_without_a_question() {
        let fixture = Arc::new(
            MockInfra::new()
                .answer(McpTrustResponse::Accept)
                .project_hooks(&["project"]),
        );
        run(&fixture).await;

        let actual = run(&fixture).await;

        let expected = (CommandHookOutcome::default(), commands(&["project"]), 0);
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_rejected_project_hooks_do_not_run() {
        let fixture = Arc::new(
            MockInfra::new()
                .answer(McpTrustResponse::Reject)
                .user_hooks(&["user"])
                .project_hooks(&["project"]),
        );

        let actual = run(&fixture).await;

        let expected = (CommandHookOutcome::default(), commands(&["user"]), 1);
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_unanswered_project_hooks_do_not_run_and_warn_once() {
        let fixture = Arc::new(MockInfra::new().project_hooks(&["project"]));
        let service = ForgeCommandHookService::new(fixture.clone());

        let actual = (
            service.run_command_hooks(input_fixture()).await,
            service.run_command_hooks(input_fixture()).await,
            fixture.commands.lock().unwrap().clone(),
        );

        let path = fixture.environment.hooks_local_path();
        let warning = format!(
            "Hooks in {} do not run: You have not accepted the file",
            path.display()
        );
        let expected = (
            CommandHookOutcome::default().warnings(vec![warning]),
            CommandHookOutcome::default(),
            vec![],
        );
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_changed_file_is_asked_again() {
        let mut fixture = MockInfra::new()
            .answer(McpTrustResponse::Accept)
            .project_hooks(&["project"]);
        fixture.shows_commands = true;
        let fixture = Arc::new(fixture);
        run(&fixture).await;
        let path = fixture.environment.hooks_local_path();
        let content =
            r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"new"}]}]},"x":1}"#;
        fixture
            .files
            .lock()
            .unwrap()
            .insert(path, content.to_string());

        run(&fixture).await;

        let actual = fixture.prompts.lock().unwrap().clone();
        assert_eq!(actual.first().unwrap(), "1 hook is new or changed: Stop");
        let shown = actual.last().unwrap();
        assert!(shown.starts_with("This file has changed since you accepted it."));
        assert!(shown.ends_with("\n\nStop: new"));
    }

    #[tokio::test]
    async fn test_edited_file_has_no_effect_during_a_session() {
        let fixture = Arc::new(MockInfra::new().user_hooks(&["first"]));
        let service = ForgeCommandHookService::new(fixture.clone());
        service.run_command_hooks(input_fixture()).await;
        fixture.files.lock().unwrap().clear();

        service.run_command_hooks(input_fixture()).await;

        let actual = fixture.commands.lock().unwrap().clone();
        let expected = commands(&["first", "first"]);
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_disabled_hooks_do_not_run_and_do_not_ask() {
        let mut fixture = MockInfra::new()
            .user_hooks(&["user"])
            .project_hooks(&["project"]);
        fixture.config.disable_hooks = true;

        let actual = run(&Arc::new(fixture)).await;

        let expected = (CommandHookOutcome::default(), vec![], 0);
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_failed_hook_and_wrong_file_warn_and_the_rest_runs() {
        let fixture = MockInfra::new().user_hooks(&["slow", "user"]);
        let path = fixture.environment.hooks_local_path();
        let fixture = Arc::new(fixture.file(path.clone(), "[]"));

        let (actual, ran, _) = run(&fixture).await;

        assert_eq!(ran, commands(&["slow", "user"]));
        assert_eq!(actual.block, None);
        assert_eq!(actual.warnings.len(), 2);
        assert!(
            actual
                .warnings
                .first()
                .unwrap()
                .contains("The file is not valid")
        );
        assert_eq!(
            actual.warnings.last().unwrap(),
            "Hook 'slow' failed: timed out after 1 seconds"
        );
    }
}
