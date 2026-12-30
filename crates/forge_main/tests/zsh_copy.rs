//! Runs `:copy` of the generated plugin in a real ZSH with stand-ins for
//! Wissetty and the clipboard programs. The tests do nothing if ZSH is not
//! installed.
#![cfg(unix)]

use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use pretty_assertions::assert_eq;

/// Starts with a list item and contains a backslash, which `print` and `echo`
/// would interpret
const ANSWER: &str = "- a\\nb ż\nend";
const ANSWER_SEQUENCE: &str = "\x1b]52;c;LSBhXG5iIMW8CmVuZA==\x07";

/// Way in which `:copy` runs.
#[derive(Clone, Copy)]
struct Fixture {
    ssh: &'static str,
    terminal: bool,
    /// Whether the clipboard programs work
    native: bool,
}

/// What `:copy` did.
#[derive(Debug, PartialEq)]
struct Copied {
    sequences: Vec<String>,
    message: String,
    /// Input of the clipboard program
    native: String,
}

impl Copied {
    fn new(sequences: &[&str], message: &str, native: &str) -> Self {
        Self {
            sequences: sequences.iter().map(|text| text.to_string()).collect(),
            message: message.to_string(),
            native: native.to_string(),
        }
    }
}

fn write_program(path: &Path, script: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(path, PermissionsExt::from_mode(0o755)).unwrap();
}

/// Returns the output of the command in a pseudo terminal
fn run_in_terminal(command: CommandBuilder) -> String {
    let pair = native_pty_system().openpty(PtySize::default()).unwrap();
    let mut reader = pair.master.try_clone_reader().unwrap();
    let mut child = pair.slave.spawn_command(command).unwrap();
    drop(pair.slave);
    let mut output = Vec::new();
    // Linux reports an error when the shell has closed the terminal
    let _ = reader.read_to_end(&mut output);
    child.wait().unwrap();
    String::from_utf8(output).unwrap()
}

/// Runs `:copy`, or returns nothing without ZSH
fn copy(fixture: Fixture) -> Option<Copied> {
    if Command::new("zsh").args(["-f", "-c", ""]).output().is_err() {
        eprintln!("ZSH is missing, so the test does nothing");
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    std::fs::write(home.join("answer"), ANSWER).unwrap();
    std::fs::write(home.join("native"), "").unwrap();
    write_program(&home.join("wissetty"), "cat \"$HOME/answer\"");
    for name in ["pbcopy", "xclip", "xsel"] {
        let script = if fixture.native {
            "cat >\"$HOME/native\""
        } else {
            "echo \"no display\" >&2; exit 1"
        };
        write_program(&home.join(name), script);
    }

    let script = "eval \"$($1 zsh plugin)\"\n_WISSETTY_CONVERSATION_ID=c1\n_forge_action_copy";
    let args = ["-f", "-c", script, "zsh", env!("CARGO_BIN_EXE_wissetty")];
    let path = format!("{}:{}", home.display(), std::env::var("PATH").unwrap());
    let env = [
        ("HOME", home.to_str().unwrap()),
        ("PATH", &path),
        ("WISSETTY_BIN", home.join("wissetty").to_str().unwrap()),
        ("SSH_CONNECTION", fixture.ssh),
        ("SSH_TTY", ""),
        ("LC_ALL", "C.UTF-8"),
    ]
    .map(|(name, value)| (name, value.to_string()));
    let output = if fixture.terminal {
        let mut command = CommandBuilder::new("zsh");
        command.args(args);
        for (name, value) in &env {
            command.env(name, value);
        }
        run_in_terminal(command)
    } else {
        let output = Command::new("zsh").args(args).envs(env).output().unwrap();
        String::from_utf8(output.stdout).unwrap()
    };

    let sequences = output
        .split_inclusive('\x07')
        .filter_map(|part| part.find("\x1b]52;").map(|start| part[start..].to_string()))
        .collect();
    let text = strip_ansi_escapes::strip_str(&output);
    Some(Copied {
        sequences,
        // After the sign and the time
        message: text
            .trim()
            .split_once("] ")
            .map_or(text.trim(), |(_, message)| message)
            .to_string(),
        native: std::fs::read_to_string(home.join("native")).unwrap(),
    })
}

#[test]
fn test_ssh_sends_the_unchanged_text_to_the_terminal() {
    let fixture = Fixture { ssh: "10.0.0.1 1 10.0.0.2 22", terminal: true, native: true };
    let Some(actual) = copy(fixture) else {
        return;
    };
    let expected = Copied::new(
        &[ANSWER_SEQUENCE],
        "Sent to the terminal with OSC 52 [2 lines, 13 bytes]",
        ANSWER,
    );
    assert_eq!(actual, expected);
}

#[test]
fn test_terminal_replaces_a_clipboard_that_does_not_work() {
    let fixture = Fixture { ssh: "", terminal: true, native: false };
    let Some(actual) = copy(fixture) else {
        return;
    };
    let expected = Copied::new(
        &[ANSWER_SEQUENCE],
        "Sent to the terminal with OSC 52 [2 lines, 13 bytes]",
        "",
    );
    assert_eq!(actual, expected);
}

#[test]
fn test_redirected_output_gets_no_sequence() {
    let fixture = Fixture {
        ssh: "10.0.0.1 1 10.0.0.2 22",
        terminal: false,
        native: false,
    };
    let Some(actual) = copy(fixture) else {
        return;
    };
    let expected = Copied::new(
        &[],
        "Failed to copy: needs pbcopy, xclip or xsel, or a terminal for OSC 52",
        "",
    );
    assert_eq!(actual, expected);
}

#[test]
fn test_local_copy_gets_no_sequence() {
    let fixture = Fixture { ssh: "", terminal: true, native: true };
    let Some(actual) = copy(fixture) else {
        return;
    };
    let expected = Copied::new(&[], "Copied to clipboard [2 lines, 13 bytes]", ANSWER);
    assert_eq!(actual, expected);
}
