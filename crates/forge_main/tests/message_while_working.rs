//! Runs the real shell plugins and the interactive mode of the real binary in
//! a separate tmux server, with a scripted provider on this machine, to check
//! what happens with text that is typed while the agent works.
//!
//! Every test needs tmux and the shell; without them it is skipped.
#![cfg(unix)]

mod scripted_provider;

use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use pretty_assertions::assert_eq;
use scripted_provider::{Provider, Reply};
use serde_json::{Value, json};
use tempfile::TempDir;

const TIME_LIMIT: Duration = Duration::from_secs(30);
const PROMPT: &str = "READY>";
/// Prompt of the interactive mode
const CHEVRON: &str = "\u{f013e}";
/// Title of the input for a message
const INPUT: &str = "Message to the agent";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Bash,
    Zsh,
    Interactive,
}

/// Returns the first program with this name in the `PATH` of the test
fn find(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
}

fn text(message: &Value) -> &str {
    message["content"].as_str().unwrap_or_default()
}

/// A shell in the first pane of its own tmux server
struct Terminal {
    dir: TempDir,
    mode: Mode,
    provider: Provider,
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.command().arg("kill-server").output();
    }
}

impl Terminal {
    /// Starts the shell, or returns nothing if a program for it is missing
    fn new(mode: Mode, setting: bool) -> anyhow::Result<Option<Self>> {
        let name = if mode == Mode::Zsh { "zsh" } else { "bash" };
        let (Some(_), Some(shell)) = (find("tmux"), find(name)) else {
            println!("Skipped {mode:?}, because tmux or {name} is not installed");
            return Ok(None);
        };
        let provider = Provider::start()?;
        let dir = tempfile::tempdir()?;
        let home = dir.path().canonicalize()?;
        std::fs::create_dir_all(home.join("bin"))?;
        std::fs::create_dir_all(home.join("work"))?;
        symlink(env!("CARGO_BIN_EXE_wissetty"), home.join("bin/wissetty"))?;
        std::fs::write(
            home.join(".wissetty.toml"),
            format!(
                r#"
message_while_working = {setting}

[session]
provider_id = "scripted"
model_id = "scripted"

[retry]
max_attempts = 1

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
        let completion = if mode == Mode::Zsh {
            "autoload -Uz compinit && compinit -u\n"
        } else {
            ""
        };
        let startup = format!("{completion}PS1='{PROMPT} '\neval \"$(wissetty {name} plugin)\"\n");
        std::fs::write(home.join(format!(".{name}rc")), startup)?;
        let arguments = if mode == Mode::Zsh {
            "-d -i".to_string()
        } else {
            format!("--rcfile {}/.bashrc -i", home.display())
        };

        let path = std::env::var("PATH")?;
        let terminal = Self { dir, mode, provider };
        let output = terminal
            .command()
            .args(["-f", "/dev/null", "new-session", "-d"])
            .args(["-x", "150", "-y", "40"])
            .arg(format!("{} {arguments}", shell.display()))
            .current_dir(home.join("work"))
            .env_clear()
            .env("PATH", format!("{}:{path}", home.join("bin").display()))
            .env("HOME", &home)
            .env("ZDOTDIR", &home)
            .env("WISSETTY_CONFIG", &home)
            .env("TERM", "xterm-256color")
            .env("LANG", "C.UTF-8")
            .output()?;
        anyhow::ensure!(output.status.success(), "tmux failed: {output:?}");
        terminal.wait_for_shell();
        terminal.line("stty -g >before");
        terminal.wait_for_file("before");
        if mode == Mode::Interactive {
            terminal.line("wissetty");
            terminal.wait_for_text(CHEVRON);
        }
        Ok(Some(terminal))
    }

    /// The real tmux with the server of this test
    fn command(&self) -> Command {
        let mut command = Command::new(find("tmux").expect("tmux was found before"));
        command.arg("-S").arg(self.dir.path().join("socket"));
        command
    }

    fn tmux(&self, arguments: &[&str]) -> String {
        let output = self.command().args(arguments).output().unwrap();
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    /// Visible text of the first pane
    fn screen(&self) -> String {
        self.tmux(&["capture-pane", "-p", "-J", "-t", "%0"])
    }

    fn wait_until(&self, what: &str, mut is_done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !is_done() {
            assert!(
                start.elapsed() < TIME_LIMIT,
                "{:?}: waited for {what}\n--- screen ---\n{}",
                self.mode,
                self.screen()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn wait_for_text(&self, text: &str) {
        self.wait_until(text, || self.screen().contains(text));
    }

    fn wait_for_shell(&self) {
        self.wait_until("the shell", || {
            self.screen()
                .trim_end()
                .lines()
                .last()
                .is_some_and(|line| line.trim_end() == PROMPT)
        });
    }

    fn wait_for_file(&self, name: &str) -> String {
        let path = self.dir.path().join("work").join(name);
        let read = || std::fs::read_to_string(&path).unwrap_or_default();
        self.wait_until(name, || read().ends_with('\n'));
        read()
    }

    /// Waits for the next request and returns its messages without the system
    /// prompt
    fn wait_for_request(&self) -> Vec<Value> {
        let mut requests = vec![];
        self.wait_until("a request", || {
            requests.extend(self.provider.take_requests());
            !requests.is_empty()
        });
        assert_eq!(requests.len(), 1, "{:?}", self.mode);
        let mut messages = requests.remove(0);
        messages.retain(|message| message["role"] != "system");
        messages
    }

    fn write(&self, text: &str) {
        self.tmux(&["send-keys", "-t", "%0", "-l", text]);
    }

    fn key(&self, key: &str) {
        self.tmux(&["send-keys", "-t", "%0", key]);
    }

    fn line(&self, text: &str) {
        self.write(text);
        self.wait_for_text(text);
        self.key("Enter");
    }

    /// Starts a turn
    fn prompt(&self, text: &str) {
        if self.mode == Mode::Interactive {
            self.line(text);
        } else {
            self.line(&format!(": {text}"));
        }
    }

    /// Opens the input with the first key and writes the text without Enter
    fn write_message(&self, text: &str) {
        let key = if self.mode == Mode::Interactive {
            &text[..1]
        } else {
            ":"
        };
        // A key that is typed while a command ends goes to the command
        self.wait_until("the input", || {
            self.write(key);
            std::thread::sleep(Duration::from_millis(300));
            self.screen().contains(INPUT)
        });
        // The key can have been typed more than once before the input opened
        self.key("C-u");
        self.write(text);
        self.wait_for_text(&format!("{INPUT}: {text}"));
    }

    fn wait_for_the_end_of_input(&self) {
        self.wait_until("the end of the input", || !self.screen().contains(INPUT));
    }

    fn send_message(&self, text: &str) {
        self.write_message(text);
        self.key("Enter");
        self.wait_for_the_end_of_input();
        self.wait_for_text("Queued");
    }

    /// Checks that the program and the shell work normally after the turn and
    /// that nothing typed was run as a command
    fn check_the_end(&self) {
        if self.mode == Mode::Interactive {
            self.wait_until("the prompt of the interactive mode", || {
                self.screen()
                    .trim_end()
                    .lines()
                    .last()
                    .is_some_and(|line| line.starts_with(CHEVRON))
            });
            self.line("/exit");
        }
        self.wait_for_shell();
        let screen = self.screen();
        assert!(!screen.contains("command not found"), "{screen}");
        self.line("stty -g >after");
        let actual = self.wait_for_file("after");
        let expected = self.wait_for_file("before");
        assert_eq!(actual, expected, "{:?}", self.mode);
    }
}

/// The role and the text of the last messages of a request
fn last(messages: &[Value], count: usize) -> Vec<(&str, &str)> {
    messages
        .iter()
        .skip(messages.len().saturating_sub(count))
        .map(|message| (message["role"].as_str().unwrap(), text(message)))
        .collect()
}

fn check_delivery(mode: Mode) {
    let Some(fixture) = Terminal::new(mode, true).unwrap() else {
        return;
    };
    let provider = &fixture.provider;

    // During the request, before the tool call
    let mut script = provider.script.lock().unwrap();
    fixture.prompt("start");
    fixture.wait_for_request();
    fixture.send_message("use tabs");
    let command = "echo asking; read -r line </dev/tty; echo \"got $line\"";
    script.push(Reply::Calls(vec![(
        "shell",
        json!({ "command": command, "description": "Asks" }),
    )]));
    drop(script);

    // The command gets what is typed, also a colon
    fixture.wait_for_text("asking");
    std::thread::sleep(Duration::from_millis(300));
    let screen = fixture.screen();
    assert!(!screen.contains("to write a message"), "{screen}");
    let script = provider.script.lock().unwrap();
    fixture.write(":answer");
    fixture.key("Enter");
    let request = fixture.wait_for_request();
    let actual = last(&request, 2);
    assert_eq!(actual[0].0, "tool", "{mode:?}: {actual:?}");
    assert!(actual[0].1.contains("got :answer"), "{mode:?}: {actual:?}");
    assert_eq!(actual[1].0, "user", "{mode:?}: {actual:?}");
    assert!(actual[1].1.contains("use tabs"), "{mode:?}: {actual:?}");

    // During the last answer, with an input that is open when it ends
    fixture.write_message("and add");
    let mut script = script;
    script.push(Reply::Text("Finished the work"));
    drop(script);
    std::thread::sleep(Duration::from_millis(700));
    assert!(provider.take_requests().is_empty(), "{mode:?}");
    assert!(fixture.screen().contains(INPUT), "{mode:?}");
    let mut script = provider.script.lock().unwrap();
    fixture.write(" tests");
    fixture.key("Enter");
    let request = fixture.wait_for_request();
    let actual = last(&request, 2);
    assert_eq!(actual[0], ("assistant", "Finished the work"), "{mode:?}");
    assert!(
        actual[1].1.contains("and add tests"),
        "{mode:?}: {actual:?}"
    );
    script.push(Reply::Text("Added the tests"));
    drop(script);
    fixture.wait_for_text("Added the tests");

    fixture.check_the_end();
}

#[test]
fn test_messages_are_delivered_in_bash() {
    check_delivery(Mode::Bash);
}

#[test]
fn test_messages_are_delivered_in_zsh() {
    check_delivery(Mode::Zsh);
}

#[test]
fn test_messages_are_delivered_in_the_interactive_mode() {
    check_delivery(Mode::Interactive);
}

fn check_error(mode: Mode) {
    let Some(fixture) = Terminal::new(mode, true).unwrap() else {
        return;
    };

    let mut script = fixture.provider.script.lock().unwrap();
    fixture.prompt("start");
    fixture.wait_for_request();
    fixture.write_message("touch");
    script.push(Reply::Refuse);
    drop(script);
    std::thread::sleep(Duration::from_millis(700));
    fixture.write(" unwanted");
    fixture.key("Enter");
    fixture.wait_for_the_end_of_input();
    fixture.wait_for_text("Not delivered");

    fixture.check_the_end();
    let actual = fixture.dir.path().join("work/unwanted").exists();
    assert!(!actual, "{mode:?}");
}

#[test]
fn test_text_typed_during_an_error_is_shown_in_bash() {
    check_error(Mode::Bash);
}

#[test]
fn test_text_typed_during_an_error_is_shown_in_zsh() {
    check_error(Mode::Zsh);
}

#[test]
fn test_text_typed_during_an_error_is_shown_in_the_interactive_mode() {
    check_error(Mode::Interactive);
}

fn check_ctrl_c(mode: Mode) {
    let Some(fixture) = Terminal::new(mode, true).unwrap() else {
        return;
    };

    // In the input it only closes the input
    let script = fixture.provider.script.lock().unwrap();
    fixture.prompt("start");
    fixture.wait_for_request();
    fixture.write_message("forget this");
    fixture.key("C-c");
    fixture.wait_for_the_end_of_input();
    fixture.send_message("keep this");
    assert!(!fixture.screen().contains("Not delivered"), "{mode:?}");

    // Outside it ends the turn
    fixture.key("C-c");
    fixture.wait_for_text("Not delivered");
    let screen = fixture.screen();
    assert!(!screen.contains("forget this"), "{mode:?}: {screen}");

    fixture.check_the_end();
    drop(script);
}

#[test]
fn test_ctrl_c_in_bash() {
    check_ctrl_c(Mode::Bash);
}

#[test]
fn test_ctrl_c_in_zsh() {
    check_ctrl_c(Mode::Zsh);
}

#[test]
fn test_ctrl_c_in_the_interactive_mode() {
    check_ctrl_c(Mode::Interactive);
}

#[test]
fn test_the_colon_only_opens_the_input() {
    let Some(fixture) = Terminal::new(Mode::Bash, true).unwrap() else {
        return;
    };

    let mut script = fixture.provider.script.lock().unwrap();
    fixture.prompt("start");
    fixture.wait_for_request();
    fixture.wait_for_text("\":\" to write a message · Ctrl+C to interrupt");
    fixture.write(":");
    fixture.wait_for_text(INPUT);
    let actual = fixture.screen();
    assert!(!actual.contains(&format!("{INPUT}: :")), "{actual}");
    // With a space from habit, as in the shell
    fixture.write(" the disk is full");
    fixture.key("Enter");
    fixture.wait_for_text("Queued the disk is full");
    script.push(Reply::Text("Finished the work"));
    script.push(Reply::Text("Cleaned up"));
    drop(script);
    fixture.wait_for_text("Cleaned up");

    fixture.check_the_end();
}

#[test]
fn test_a_command_opens_the_input_again() {
    let Some(fixture) = Terminal::new(Mode::Bash, true).unwrap() else {
        return;
    };

    let mut script = fixture.provider.script.lock().unwrap();
    fixture.prompt("start");
    fixture.wait_for_request();
    fixture.write_message("use tabs");
    fixture.key("C-u");
    fixture.write(":model");
    fixture.key("Enter");
    fixture.wait_for_text("Commands do not run while the agent works");
    fixture.key("C-c");
    fixture.wait_for_the_end_of_input();
    script.push(Reply::Text("Finished the work"));
    drop(script);
    fixture.wait_for_text("Finished the work");

    fixture.check_the_end();
    let actual = fixture.provider.take_requests().len();
    assert_eq!(actual, 0);
}

#[test]
fn test_no_input_opens_without_the_setting() {
    let Some(fixture) = Terminal::new(Mode::Bash, false).unwrap() else {
        return;
    };

    let mut script = fixture.provider.script.lock().unwrap();
    fixture.prompt("start");
    fixture.wait_for_request();
    fixture.write(":");
    std::thread::sleep(Duration::from_millis(500));
    let actual = fixture.screen();
    assert!(!actual.contains(INPUT), "{actual}");
    assert!(!actual.contains("to write a message"), "{actual}");
    fixture.key("BSpace");
    script.push(Reply::Text("Finished the work"));
    drop(script);
    fixture.wait_for_text("Finished the work");

    fixture.check_the_end();
}

fn check_switch(mode: Mode) {
    let Some(fixture) = Terminal::new(mode, false).unwrap() else {
        return;
    };

    for is_on in [true, false] {
        let command = if mode == Mode::Interactive {
            "/experiments"
        } else {
            ":experiments"
        };
        fixture.line(command);
        fixture.wait_for_text("Messages while the agent works");
        fixture.write("Messages while");
        std::thread::sleep(Duration::from_millis(500));
        fixture.key("Enter");
        let config = fixture.dir.path().join(".wissetty.toml");
        fixture.wait_until("the saved setting", || {
            std::fs::read_to_string(&config)
                .unwrap()
                .contains(&format!("message_while_working = {is_on}"))
        });
        std::thread::sleep(Duration::from_millis(500));
        fixture.key("Escape");
        std::thread::sleep(Duration::from_millis(700));

        let mut script = fixture.provider.script.lock().unwrap();
        fixture.prompt(&format!("start {is_on}"));
        fixture.wait_for_request();
        std::thread::sleep(Duration::from_millis(700));
        let actual = fixture.screen().contains("to write a message");
        assert_eq!(actual, is_on, "{mode:?}: {}", fixture.screen());
        let answer = if is_on {
            "First answer"
        } else {
            "Second answer"
        };
        script.push(Reply::Text(answer));
        drop(script);
        fixture.wait_for_text(answer);
        std::thread::sleep(Duration::from_millis(700));
    }

    fixture.check_the_end();
}

#[test]
fn test_switch_applies_to_the_next_prompt_in_bash() {
    check_switch(Mode::Bash);
}

#[test]
fn test_switch_applies_to_the_next_prompt_in_zsh() {
    check_switch(Mode::Zsh);
}

#[test]
fn test_switch_applies_to_the_next_prompt_in_the_interactive_mode() {
    check_switch(Mode::Interactive);
}
