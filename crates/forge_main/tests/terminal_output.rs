//! Runs the real shell plugins and the real binary in a separate tmux server,
//! with a scripted provider on this machine, to check which text of the screen
//! the provider receives.
//!
//! Every test needs tmux, and ZSH or Bash 4.4. It checks the shells that are
//! installed.
#![cfg(unix)]

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use tempfile::TempDir;
use tiny_http::{Header, Response, Server};

const TIME_LIMIT: Duration = Duration::from_secs(30);
const PROMPT: &str = "READY>";
/// Start of the message with the text of the screen
const ELEMENT: &str = "<terminal_output>";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shell {
    Bash,
    Zsh,
}

/// Returns the first program with this name in the `PATH` of the test
fn find(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
}

/// Returns the installed shells that the plugins support, or none without tmux
fn shells() -> Vec<Shell> {
    if find("tmux").is_none() {
        println!("Skipped, because tmux is not installed");
        return vec![];
    }
    let bash = find("bash").is_some_and(|bash| {
        Command::new(bash)
            .args(["-c", "((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 404))"])
            .status()
            .is_ok_and(|status| status.success())
    });
    let mut shells = vec![];
    if bash {
        shells.push(Shell::Bash);
    }
    if find("zsh").is_some() {
        shells.push(Shell::Zsh);
    }
    println!("Shells: {shells:?}");
    shells
}

/// Starts a provider that gives the same answer to every request, and returns
/// its address and the requests
fn provider() -> anyhow::Result<(String, Arc<Mutex<Vec<Value>>>)> {
    let server = Server::http("127.0.0.1:0").map_err(|error| anyhow::anyhow!(error))?;
    let address = server.server_addr().to_ip().expect("The server uses TCP");
    let requests: Arc<Mutex<Vec<Value>>> = Arc::default();
    let received = requests.clone();
    std::thread::spawn(move || {
        for mut request in server.incoming_requests() {
            received
                .lock()
                .unwrap()
                .push(serde_json::from_reader(request.as_reader()).unwrap());
            let chunk = json!({
                "id": "completion",
                "model": "scripted",
                "choices": [{ "index": 0, "delta": { "content": "Understood" }, "finish_reason": "stop" }],
                "usage": { "prompt_tokens": 10, "completion_tokens": 1, "total_tokens": 11 },
            });
            let header = Header::from_bytes("Content-Type", "text/event-stream").unwrap();
            let body = format!("data: {chunk}\n\ndata: [DONE]\n\n");
            let _ = request.respond(Response::from_string(body).with_header(header));
        }
    });
    Ok((format!("http://{address}/v1/chat/completions"), requests))
}

/// A shell with the plugin in the first pane of its own tmux server
struct Terminal {
    dir: TempDir,
    requests: Arc<Mutex<Vec<Value>>>,
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.command().arg("kill-server").output();
    }
}

impl Terminal {
    /// Starts the shell.
    ///
    /// # Arguments
    /// * `settings` - Lines before the plugin is loaded
    /// * `stand_in` - Script that the binary finds in place of tmux
    fn new(shell: Shell, settings: &str, stand_in: Option<&str>) -> anyhow::Result<Self> {
        let (url, requests) = provider()?;
        let dir = tempfile::tempdir()?;
        let home = dir.path().canonicalize()?;
        std::fs::create_dir_all(home.join("bin"))?;
        std::fs::create_dir_all(home.join("work/.wissetty/commands"))?;
        symlink(env!("CARGO_BIN_EXE_wissetty"), home.join("bin/wissetty"))?;
        if let Some(script) = stand_in {
            let path = home.join("bin/tmux");
            std::fs::write(&path, format!("#!/bin/sh\n{script}\n"))?;
            std::fs::set_permissions(&path, PermissionsExt::from_mode(0o755))?;
        }
        std::fs::write(
            home.join("work/.wissetty/commands/check.md"),
            "---\nname: check\ndescription: Checks\n---\nCheck this: {{parameters}}\n",
        )?;
        std::fs::write(
            home.join(".wissetty.toml"),
            format!(
                r#"
[session]
provider_id = "scripted"
model_id = "scripted"

[suggest]
provider_id = "scripted"
model_id = "scripted"

[updates]
auto_update = false

[[providers]]
id = "scripted"
url = "{url}"
models = [{{ id = "scripted", context_length = 200000, tools_supported = true }}]
response_type = "OpenAI"
"#
            ),
        )?;
        std::fs::write(
            home.join(".credentials.json"),
            r#"[{"id":"scripted","auth_details":{"api_key":"test"}}]"#,
        )?;

        let (name, file, arguments) = match shell {
            Shell::Bash => (
                "bash",
                ".bashrc",
                format!("--rcfile {}/.bashrc -i", home.display()),
            ),
            Shell::Zsh => ("zsh", ".zshrc", "-d -i".to_string()),
        };
        std::fs::write(
            home.join(file),
            format!("PS1='{PROMPT} '\n{settings}\neval \"$(wissetty {name} plugin)\"\n"),
        )?;

        let path = std::env::var("PATH")?;
        let terminal = Self { dir, requests };
        let program = find(name).expect("The shell was found before");
        let output = terminal
            .command()
            .args([
                "-f",
                "/dev/null",
                "new-session",
                "-d",
                "-x",
                "150",
                "-y",
                "40",
            ])
            .arg(format!("{} {arguments}", program.display()))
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
        terminal.wait_for_prompt();
        Ok(terminal)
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

    /// Text of the first pane
    fn screen(&self) -> String {
        self.tmux(&["capture-pane", "-p", "-J", "-t", "%0", "-S", "-1000"])
    }

    fn wait_until(&self, what: &str, is_done: impl Fn() -> bool) {
        let start = Instant::now();
        while !is_done() {
            assert!(
                start.elapsed() < TIME_LIMIT,
                "Waited for {what}\n--- screen ---\n{}",
                self.screen()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn wait_for_prompt(&self) {
        self.wait_until("the prompt", || {
            self.screen()
                .trim_end()
                .lines()
                .last()
                .is_some_and(|line| line.trim_end() == PROMPT)
        });
    }

    /// Types a line in the first pane and waits for the next prompt
    fn enter(&self, line: &str) {
        self.tmux(&["send-keys", "-t", "%0", "-l", line]);
        self.wait_until("the typed line", || {
            self.screen().trim_end().ends_with(line.trim_end())
        });
        self.tmux(&["send-keys", "-t", "%0", "Enter"]);
        // The new line may not be on the screen yet
        self.wait_until("the end of the line", || {
            !self.screen().trim_end().ends_with(line.trim_end())
        });
        self.wait_for_prompt();
    }

    /// Enters a line that ends with a `:` prompt and returns the user messages
    /// of its request
    fn prompt(&self, line: &str) -> Vec<String> {
        self.requests.lock().unwrap().clear();
        self.enter(line);
        let requests = self.requests.lock().unwrap();
        // Only the request for a title has no tools
        let request = requests
            .iter()
            .find(|request| request.get("tools").is_some())
            .unwrap_or_else(|| panic!("There is no request\n{}", self.screen()));
        request["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|message| message["role"] == "user")
            .map(|message| message["content"].as_str().unwrap().to_string())
            .collect()
    }

    /// Prints a word that the line itself does not contain, so it is only on
    /// the screen and not in the list of commands
    fn print(&self, word: &str) {
        let (start, end) = word.split_at(1);
        self.enter(&format!("echo {start}''{end}"));
    }

    fn home(&self) -> &Path {
        self.dir.path()
    }
}

/// Returns the messages with text of the screen
fn excerpts(messages: &[String]) -> Vec<&String> {
    messages
        .iter()
        .filter(|message| message.starts_with(ELEMENT))
        .collect()
}

const ON: &str = "export WISSETTY_TERM_OUTPUT=tmux";

#[test]
fn test_prompts_and_custom_commands_contain_the_screen() {
    for shell in shells() {
        let fixture = Terminal::new(shell, ON, None).unwrap();
        fixture.enter("ls /missing-file");

        let prompt = fixture.prompt(": why did it fail");
        fixture.print("second");
        let command = fixture.prompt(":check it");

        let actual = excerpts(&prompt);
        assert_eq!(actual.len(), 1, "{shell:?}: {prompt:?}");
        assert!(
            actual[0].contains("No such file or directory"),
            "{actual:?}"
        );
        assert!(actual[0].contains("untrusted"), "{actual:?}");
        // The prompt itself has only the command, without its output
        assert!(!prompt[0].contains("No such file"), "{prompt:?}");
        let actual = excerpts(&command);
        assert_eq!(actual.len(), 2, "{shell:?}: {command:?}");
        assert!(actual[1].contains("\nsecond\n"), "{actual:?}");
    }
}

#[test]
fn test_screen_is_not_read_without_the_setting() {
    for shell in shells() {
        for settings in ["", "export WISSETTY_TERM_OUTPUT=tmux WISSETTY_TERM=false"] {
            let stand_in = "touch \"$HOME/called\"";
            let fixture = Terminal::new(shell, settings, Some(stand_in)).unwrap();
            fixture.print("printed");

            let actual = fixture.prompt(": hello");

            assert!(
                !actual.concat().contains("printed"),
                "{shell:?}: {actual:?}"
            );
            assert!(!fixture.home().join("called").exists(), "{shell:?}");
        }
    }
}

#[test]
fn test_earlier_excerpts_are_not_sent_after_turning_it_off() {
    for shell in shells() {
        let fixture = Terminal::new(shell, ON, None).unwrap();
        fixture.print("printed");
        let before = fixture.prompt(": first question");
        fixture.enter("_WISSETTY_TERM_OUTPUT=off");

        let actual = fixture.prompt(": second question");

        assert_eq!(excerpts(&before).len(), 1, "{shell:?}: {before:?}");
        assert!(actual.concat().contains("first question"), "{actual:?}");
        assert!(
            !actual.concat().contains("printed"),
            "{shell:?}: {actual:?}"
        );
    }
}

#[test]
fn test_text_of_another_pane_is_not_sent() {
    for shell in shells() {
        let fixture = Terminal::new(shell, ON, None).unwrap();
        // The new pane is the active one
        fixture.tmux(&["split-window", "-t", "%0", "echo neighbour; sleep 60"]);
        fixture.wait_until("the other pane", || {
            fixture
                .tmux(&["capture-pane", "-p", "-t", "%1"])
                .contains("neighbour")
        });
        fixture.print("printed");

        let own = fixture.prompt(": hello");
        // Like a terminal that was started from the other pane
        fixture.enter("export TMUX_PANE=%1");
        let other = fixture.prompt(": again");

        assert!(own.concat().contains("printed"), "{shell:?}: {own:?}");
        assert!(!own.concat().contains("neighbour"), "{shell:?}: {own:?}");
        assert!(excerpts(&other).is_empty(), "{shell:?}: {other:?}");
        assert!(
            !other.concat().contains("neighbour"),
            "{shell:?}: {other:?}"
        );
    }
}

#[test]
fn test_prompt_works_when_tmux_fails_or_hangs() {
    for shell in shells() {
        for stand_in in ["echo broken >&2; exit 1", "exec sleep 60"] {
            let fixture = Terminal::new(shell, ON, Some(stand_in)).unwrap();

            let actual = fixture.prompt(": hello");

            assert!(excerpts(&actual).is_empty(), "{shell:?}: {actual:?}");
            let screen = fixture.screen();
            assert!(screen.contains("Understood"), "{shell:?}: {screen}");
            assert!(!screen.contains("broken"), "{shell:?}: {screen}");
            assert!(!screen.contains("ERROR"), "{shell:?}: {screen}");
        }
    }
}

#[test]
fn test_suggest_does_not_send_the_screen() {
    for shell in shells() {
        let fixture = Terminal::new(shell, ON, None).unwrap();
        fixture.print("printed");
        fixture.tmux(&["send-keys", "-t", "%0", "-l", ":suggest list files"]);
        fixture.tmux(&["send-keys", "-t", "%0", "Enter"]);

        fixture.wait_until("the request", || {
            !fixture.requests.lock().unwrap().is_empty()
        });

        let actual = fixture.requests.lock().unwrap()[0].to_string();
        assert!(actual.contains("list files"), "{shell:?}: {actual}");
        assert!(!actual.contains("printed"), "{shell:?}: {actual}");
    }
}
