//! Runs the interactive mode of the real binary in a separate tmux server, with
//! a scripted provider on this machine, to check which agent gets a message.
//!
//! The test needs tmux.
#![cfg(unix)]

// The agents of this test call no tools
#[allow(dead_code)]
mod scripted_provider;

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use pretty_assertions::assert_eq;
use scripted_provider::{Provider, Reply};
use tempfile::TempDir;

const TIME_LIMIT: Duration = Duration::from_secs(30);

/// Interactive mode in its own tmux server
struct Terminal {
    dir: TempDir,
    provider: Provider,
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.command().arg("kill-server").output();
    }
}

impl Terminal {
    /// Starts the interactive mode with the agents `first` and `second`.
    ///
    /// # Arguments
    /// * `arguments` - Arguments of the binary
    fn new(arguments: &str) -> anyhow::Result<Self> {
        let provider = Provider::start()?;
        *provider.script.lock().unwrap() = vec![Reply::Text("Understood"); 10];
        let dir = tempfile::tempdir()?;
        let home = dir.path().canonicalize()?;
        std::fs::create_dir(home.join("work"))?;
        std::fs::create_dir(home.join("agents"))?;
        for id in ["first", "second"] {
            std::fs::write(
                home.join(format!("agents/{id}.md")),
                format!(
                    "---\nid: {id}\ntitle: {id}\ndescription: {id}\ntools: [read]\n---\nYou are {id}.\n"
                ),
            )?;
        }
        std::fs::write(
            home.join(".wissetty.toml"),
            format!(
                r#"
[session]
provider_id = "scripted"
model_id = "scripted"

[updates]
auto_update = false

[[providers]]
id = "scripted"
url = "{}"
models = [{{ id = "scripted", context_length = 200000, tools_supported = true }}]
response_type = "OpenAI"
"#,
                provider.url
            ),
        )?;
        std::fs::write(
            home.join(".credentials.json"),
            r#"[{"id":"scripted","auth_details":{"api_key":"test"}}]"#,
        )?;

        let terminal = Self { dir, provider };
        let output = terminal
            .command()
            .args(["-f", "/dev/null", "new-session", "-d"])
            .args(["-x", "150", "-y", "50"])
            .arg(format!("'{}' {arguments}", env!("CARGO_BIN_EXE_wissetty")))
            .current_dir(home.join("work"))
            .env_clear()
            .env("PATH", std::env::var("PATH")?)
            .env("HOME", &home)
            .env("WISSETTY_CONFIG", &home)
            .env("TERM", "xterm-256color")
            .env("LANG", "C.UTF-8")
            .output()?;
        anyhow::ensure!(output.status.success(), "tmux failed: {output:?}");
        terminal.wait_for_prompt();
        Ok(terminal)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(tmux().expect("tmux was found before"));
        command.arg("-S").arg(self.dir.path().join("socket"));
        command
    }

    fn tmux(&self, arguments: &[&str]) -> String {
        let output = self.command().args(arguments).output().unwrap();
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn screen(&self) -> String {
        self.tmux(&["capture-pane", "-p", "-J"])
    }

    fn wait_until(&self, what: &str, is_done: impl Fn(&str) -> bool) {
        let start = Instant::now();
        loop {
            let screen = self.screen();
            if is_done(screen.trim_end()) {
                return;
            }
            assert!(
                start.elapsed() < TIME_LIMIT,
                "Waited for {what}\n--- screen ---\n{screen}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Waits for the last line of the prompt, which is only a symbol
    fn wait_for_prompt(&self) {
        self.wait_until("the prompt", |screen| {
            screen
                .lines()
                .last()
                .is_some_and(|line| line.trim().chars().count() == 1)
        });
    }

    /// Types a line and waits for the next prompt
    fn enter(&self, line: &str) {
        self.tmux(&["send-keys", "-l", line]);
        self.wait_until("the typed line", |screen| screen.ends_with(line));
        self.tmux(&["send-keys", "Enter"]);
        self.wait_until("the end of the line", |screen| !screen.ends_with(line));
        self.wait_for_prompt();
    }

    /// Sends a message and returns the agent whose system prompt the provider
    /// received
    fn answering_agent(&self) -> &'static str {
        self.provider.take_requests();
        self.enter("hello");
        let requests = self.provider.take_requests();
        let request = serde_json::to_string(&requests).unwrap();
        match (
            request.contains("You are first."),
            request.contains("You are second."),
        ) {
            (true, false) => "first",
            (false, true) => "second",
            _ => panic!("There is not one agent in {request}\n{}", self.screen()),
        }
    }
}

/// Returns the tmux in the `PATH` of the test
fn tmux() -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join("tmux"))
        .find(|path| path.is_file())
}

#[test]
fn test_switch_stays_after_a_start_with_an_agent() {
    if tmux().is_none() {
        println!("Skipped, because tmux is not installed");
        return;
    }
    let fixture = Terminal::new("--agent first").unwrap();

    let mut actual = vec![fixture.answering_agent()];
    fixture.enter("/agent-second");
    actual.push(fixture.answering_agent());
    actual.push(fixture.answering_agent());
    // A new conversation starts with the agent of the command line again
    fixture.enter("/new");
    actual.push(fixture.answering_agent());
    // Also a switch before the first message stays
    fixture.enter("/new");
    fixture.enter("/agent-second");
    actual.push(fixture.answering_agent());

    let expected = vec!["first", "second", "second", "first", "second"];
    assert_eq!(actual, expected);
}
