//! Copies text to the clipboard of the user, also over SSH.

use std::io::{IsTerminal, Write};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;

/// Way in which a text was copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyOutcome {
    /// The clipboard of this machine has the text.
    Native,
    /// The text was sent to the terminal, which does not confirm that it
    /// changed its clipboard.
    Terminal,
    /// There is neither a clipboard nor a terminal.
    Failed,
}

/// Copies a text to the clipboard of this machine. Over SSH, or if that failed,
/// also sends it to the terminal with OSC 52.
///
/// # Arguments
/// * `text` - Text to copy
pub fn copy(text: &str) -> CopyOutcome {
    let ssh = ["SSH_CONNECTION", "SSH_TTY"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()));
    let stdout = std::io::stdout();
    let terminal = stdout.is_terminal().then(|| stdout.lock());
    copy_with(text, copy_native(text), ssh, terminal)
}

#[cfg(not(target_os = "android"))]
fn copy_native(text: &str) -> bool {
    arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.set_text(text))
        .is_ok()
}

#[cfg(target_os = "android")]
fn copy_native(_text: &str) -> bool {
    false
}

fn copy_with(text: &str, native: bool, ssh: bool, terminal: Option<impl Write>) -> CopyOutcome {
    let sent = (ssh || !native)
        && terminal.is_some_and(|mut terminal| {
            terminal
                .write_all(osc52(text).as_bytes())
                .and_then(|()| terminal.flush())
                .is_ok()
        });
    // Over SSH a native success may only mean the clipboard of the remote
    // machine
    if sent {
        CopyOutcome::Terminal
    } else if native {
        CopyOutcome::Native
    } else {
        CopyOutcome::Failed
    }
}

fn osc52(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", BASE64_STANDARD.encode(text))
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_osc52_encodes_the_whole_text() {
        let fixture = "- Zażółć\nend";
        let actual = osc52(fixture);
        let expected = "\x1b]52;c;LSBaYcW8w7PFgsSHCmVuZA==\x07";
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_outcome_depends_on_what_was_written() {
        // Native success, SSH, terminal
        let fixture = [
            (true, false, true),
            (true, false, false),
            (true, true, true),
            (true, true, false),
            (false, false, true),
            (false, false, false),
            (false, true, true),
            (false, true, false),
        ];
        let actual = fixture.map(|(native, ssh, is_terminal)| {
            let mut written = Vec::new();
            let outcome = copy_with("a", native, ssh, is_terminal.then_some(&mut written));
            (outcome, String::from_utf8(written).unwrap())
        });
        let sent = "\x1b]52;c;YQ==\x07";
        let expected = [
            (CopyOutcome::Native, ""),
            (CopyOutcome::Native, ""),
            (CopyOutcome::Terminal, sent),
            (CopyOutcome::Native, ""),
            (CopyOutcome::Terminal, sent),
            (CopyOutcome::Failed, ""),
            (CopyOutcome::Terminal, sent),
            (CopyOutcome::Failed, ""),
        ]
        .map(|(outcome, written)| (outcome, written.to_string()));
        assert_eq!(actual, expected);
    }
}
