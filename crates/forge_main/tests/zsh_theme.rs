//! Loads the generated ZSH theme and plugin in a real ZSH and checks the
//! prompt. The tests do nothing if ZSH is not installed.
#![cfg(unix)]

use std::process::Command;

use pretty_assertions::assert_eq;

/// Returns the output of a script, or nothing without ZSH.
///
/// # Arguments
/// * `script` - Script that finds the binary in `$1` and `argument` in `$2`
/// * `argument` - Text for the script
/// * `locale` - Value of `LC_ALL`
fn run_zsh(script: &str, argument: &str, locale: &str) -> Option<String> {
    let output = Command::new("zsh")
        .args(["-f", "-c", script, "zsh"])
        .arg(env!("CARGO_BIN_EXE_wissetty"))
        .arg(argument)
        .env("LC_ALL", locale)
        .output();
    let Ok(output) = output else {
        eprintln!("ZSH is missing, so the test does nothing");
        return None;
    };
    assert!(output.status.success(), "{output:?}");
    Some(String::from_utf8(output.stdout).unwrap())
}

/// Returns the prompt after the theme was loaded, or nothing without ZSH.
///
/// # Arguments
/// * `prompt` - Prompt of the user
/// * `settings` - Lines before the theme is loaded
/// * `locale` - Value of `LC_ALL`
fn themed(prompt: &str, settings: &str, locale: &str) -> Option<String> {
    let script =
        format!("PROMPT=$2\n{settings}\neval \"$($1 zsh theme)\"\nprint -rn -- \"$PROMPT\"");
    run_zsh(&script, prompt, locale)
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

#[test]
fn test_status_functions_with_plugin_or_theme() {
    // Stand-ins for the binary and for Powerlevel10k print how they are called
    let script = r#"
        status_stub() { print -r -- " $* $_WISSETTY_ACTIVE_AGENT" }
        p10k() { print -r -- "p10k|${(j:|:)@}" }
        WISSETTY_BIN=status_stub
        for part in ${=2}; do eval "$($1 zsh $part)"; done
        _WISSETTY_ACTIVE_AGENT=sage
        wissetty_prompt_info
        _forge_prompt_info
        prompt_wissetty
        status_stub() { }
        prompt_wissetty
    "#;

    for fixture in ["plugin", "theme", "plugin theme", "theme plugin"] {
        let Some(actual) = run_zsh(script, fixture, "C.UTF-8") else {
            return;
        };
        let expected = " zsh rprompt sage\n zsh rprompt sage\np10k|segment|-t|zsh rprompt sage\n";
        assert_eq!(actual, expected, "{fixture}");
    }
}
