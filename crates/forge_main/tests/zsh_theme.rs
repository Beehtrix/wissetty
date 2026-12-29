//! Loads the generated ZSH theme in a real ZSH and checks the prompt. The tests
//! do nothing if ZSH is not installed.
#![cfg(unix)]

use std::process::Command;

use pretty_assertions::assert_eq;

/// Returns the prompt after the theme was loaded, or nothing without ZSH.
///
/// # Arguments
/// * `prompt` - Prompt of the user
/// * `settings` - Lines before the theme is loaded
/// * `locale` - Value of `LC_ALL`
fn themed(prompt: &str, settings: &str, locale: &str) -> Option<String> {
    let script =
        format!("PROMPT=$1\n{settings}\neval \"$($2 zsh theme)\"\nprint -rn -- \"$PROMPT\"");
    let output = Command::new("zsh")
        .args(["-f", "-c", &script, "zsh", prompt])
        .arg(env!("CARGO_BIN_EXE_wissetty"))
        .env("LC_ALL", locale)
        .output();
    let Ok(output) = output else {
        eprintln!("ZSH is missing, so the test does nothing");
        return None;
    };
    assert!(output.status.success(), "{output:?}");
    Some(String::from_utf8(output.stdout).unwrap())
}

/// Checks prompts of the user and what the theme makes of them.
fn check(settings: &str, locale: &str, prompts: &[(&str, &str)]) {
    for (fixture, expected) in prompts {
        let Some(actual) = themed(fixture, settings, locale) else {
            return;
        };
        assert_eq!(actual, *expected, "{fixture:?}");
    }
}

#[test]
fn test_theme_splits_the_prompt() {
    check(
        "",
        "C.UTF-8",
        &[
            ("%m%# ", "%m\n%(!.#.❯) "),
            ("%F{green}%n:%~$%f ", "%F{green}%n:%~%f\n%(!.#.❯) "),
            ("%B%~ %(!.#.$)%b ", "%B%~ %b\n%(!.#.❯) "),
            ("%~ %{\x1b[0m%}%% ", "%~ %{\x1b[0m%}\n%(!.#.❯) "),
            ("%30>..>%~%>> ", "%30>..>%~%>>\n%(!.#.❯) "),
            ("\n%~ %# ", "\n%~\n%(!.#.❯) "),
            ("$(print -n dir) ", "$(print -n dir)\n%(!.#.❯) "),
            ("> ", "%(!.#.❯) "),
        ],
    );
}

#[test]
fn test_prompt_with_several_lines_is_kept() {
    check(
        "",
        "C.UTF-8",
        &[
            ("%~\n%# ", "%~\n%# "),
            // Like Starship, whose lines appear only when ZSH expands the
            // prompt
            ("$(print -n '\\ndir\\n> ')", "$(print -n '\\ndir\\n> ')"),
        ],
    );
}

#[test]
fn test_inline_layout_keeps_the_prompt() {
    check(
        "WISSETTY_PROMPT_LAYOUT=inline",
        "C.UTF-8",
        &[("%m%# ", "%m%# ")],
    );
}

#[test]
fn test_sign_without_utf8() {
    check("", "C", &[("%m%# ", "%m\n%(!.#.%%) ")]);
}
