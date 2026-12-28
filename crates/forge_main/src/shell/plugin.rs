use std::path::Path;

use anyhow::Result;
use clap::CommandFactory;
use clap_complete::generate;

use super::{Shell, normalize_script};
use crate::cli::Cli;

/// Text in the plugin files that stands for the path of the executable.
const EXECUTABLE_PLACEHOLDER: &str = "@@WISSETTY_EXECUTABLE@@";

impl Shell {
    /// Generates the complete plugin by combining the embedded files and the
    /// clap completions.
    ///
    /// # Errors
    ///
    /// Returns error if the path of the running executable is unknown, or if an
    /// embedded file or the completions are not UTF-8
    pub fn plugin(self) -> Result<String> {
        self.plugin_for(&std::env::current_exe()?)
    }

    /// Generates the plugin for an executable at the given path, which only the
    /// PowerShell plugin contains.
    fn plugin_for(self, executable: &Path) -> Result<String> {
        let spec = self.spec();

        // Generate clap completions for the CLI
        let mut cmd = Cli::command();
        let mut completions = Vec::new();
        generate(spec.completions, &mut cmd, "wissetty", &mut completions);
        // PowerShell accepts `using` only at the start of a script
        let (usings, completions): (Vec<_>, Vec<_>) = std::str::from_utf8(&completions)?
            .split_inclusive('\n')
            .partition(|line| line.starts_with("using namespace "));

        let mut output = usings.concat();
        output.push_str(&strip_comments(spec.plugin_prologue).replace(
            EXECUTABLE_PLACEHOLDER,
            &escape_powershell(&executable.to_string_lossy()),
        ));

        // Join the embedded files
        for file in forge_embed::files(spec.plugin_lib) {
            output.push_str(&strip_comments(std::str::from_utf8(file.contents())?));
        }

        // Append completions to the output with clear separator
        output.push_str("\n# --- Clap Completions ---\n");
        output.push_str(&completions.concat());

        // Set a variable to indicate the plugin is loaded (with timestamp)
        output.push_str(spec.plugin_loaded);
        output.push_str(&strip_comments(spec.plugin_epilogue));

        Ok(output)
    }

    /// Generates the theme that shows the status in the prompt.
    pub fn theme(self) -> String {
        let spec = self.spec();
        let mut content = normalize_script(spec.theme);

        // Set a variable to indicate the theme is loaded (with timestamp)
        content.push_str(spec.theme_loaded);
        content
    }
}

/// Escapes a text for a PowerShell string in single quotes. PowerShell treats
/// typographic quotes like the plain one.
fn escape_powershell(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            let repeat = matches!(c, '\'' | '\u{2018}'..='\u{201b}');
            std::iter::repeat_n(c, if repeat { 2 } else { 1 })
        })
        .collect()
}

/// Returns a script without its comment lines and empty lines.
fn strip_comments(content: &str) -> String {
    normalize_script(content)
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            !trimmed.is_empty() && !trimmed.starts_with('#')
        })
        .flat_map(|line| [line, "\n"])
        .collect()
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn test_generated_plugin_wraps_zle_commands_with_osc133_markers() {
        let fixture = Shell::Zsh.plugin().unwrap();

        // The markers B and C, and the call that keeps the output visible, come
        // before the action
        let actual = fixture.contains(
            "    _forge_osc133_emit \"B\"\n    _forge_osc133_emit \"C\"\n    _forge_begin_output\n",
        )
            // The buffer is drawn with cursor at end so user input stays visible
            && fixture.contains("CURSOR=${#BUFFER}\n    zle -R")
            // The case dispatch follows the buffer redisplay
            && fixture.contains("    case \"$user_action\" in")
            // D and A markers follow the action. A line that the action did not change is
            // cleared at the end
            && fixture.contains(
                "    local action_status=$?\n    _forge_osc133_emit \"D;$action_status\"\n    _forge_osc133_emit \"A\"\n    [[ \"$BUFFER\" != \"$typed_buffer\" ]] || _forge_reset",
            );
        let expected = true;
        assert_eq!(actual, expected);
    }

    /// Plugin managers such as zinit load the plugin inside a function, where
    /// `typeset` without `-g` declares a local variable.
    #[cfg(not(windows))]
    #[test]
    fn test_zsh_plugin_declares_global_variables() {
        let fixture = Shell::Zsh.plugin().unwrap();

        let actual = fixture
            .lines()
            .filter(|line| line.starts_with("typeset ") && !line.starts_with("typeset -g"))
            .collect::<Vec<_>>();

        let expected: Vec<&str> = vec![];
        assert_eq!(actual, expected);
    }

    /// `zle reset-prompt` moves up by the height of the prompt and erases the
    /// output of an action. Only widgets without output may call it.
    #[cfg(not(windows))]
    #[test]
    fn test_zsh_actions_do_not_reset_the_prompt() {
        let fixture = Shell::Zsh.plugin().unwrap();

        let actual = fixture
            .split("\nfunction ")
            .filter(|function| function.contains("zle reset-prompt\n"))
            .filter_map(|function| function.split("()").next())
            .collect::<Vec<_>>();

        let expected = vec!["forge-bracketed-paste", "forge-completion"];
        assert_eq!(actual, expected);
    }

    /// `zle redisplay` before `zle reset-prompt` erases the lines above a
    /// prompt with several lines.
    #[cfg(not(windows))]
    #[test]
    fn test_zsh_plugin_draws_a_paste_once() {
        let fixture = Shell::Zsh.plugin().unwrap();

        let actual = fixture.contains("zle redisplay");
        let expected = false;
        assert_eq!(actual, expected);
    }

    /// The list must stay untouched when zsh-autosuggestions is not loaded yet,
    /// otherwise it would skip its default entries.
    #[cfg(not(windows))]
    #[test]
    fn test_zsh_plugin_clears_the_suggestion_after_enter() {
        let fixture = Shell::Zsh.plugin().unwrap();

        let actual = fixture.contains(
            "if (( ${+ZSH_AUTOSUGGEST_CLEAR_WIDGETS} )) &&\n    \
             (( ! ${ZSH_AUTOSUGGEST_CLEAR_WIDGETS[(Ie)forge-accept-line]} )); then\n    \
             ZSH_AUTOSUGGEST_CLEAR_WIDGETS+=(forge-accept-line)\nfi\n",
        );
        let expected = true;
        assert_eq!(actual, expected);
    }

    #[cfg(not(windows))]
    #[test]
    fn test_generated_plugin_binds_alt_shortcuts() {
        let fixture = Shell::Zsh.plugin().unwrap();

        let actual = [
            r#"bindkey -M "$keymap" '^[:' forge-colon-prefix"#,
            r#"bindkey -M "$keymap" '^[;' forge-colon-prefix"#,
            r#"bindkey -M "$keymap" '^[e' forge-edit-line"#,
        ]
        .map(|binding| fixture.contains(binding));

        let expected = [true, true, true];
        assert_eq!(actual, expected);
    }

    /// Regression: forge keybindings must survive zsh-vi-mode's `zvm_init`
    /// by re-applying via `zvm_after_init_commands` (#2681).
    #[cfg(not(windows))]
    #[test]
    fn test_generated_plugin_registers_zvm_after_init_hook() {
        let fixture = Shell::Zsh.plugin().unwrap();
        let actual = fixture.contains("function _forge_apply_keybindings()")
            && fixture.contains("typeset -ga zvm_after_init_commands")
            && fixture.contains("zvm_after_init_commands+=('_forge_apply_keybindings')");
        let expected = true;
        assert_eq!(actual, expected);
    }

    /// The widget must be read before Tab gets its new binding, and never be
    /// `forge-completion` itself, which would start a loop.
    #[cfg(not(windows))]
    #[test]
    fn test_zsh_plugin_keeps_the_previous_tab_widget() {
        let fixture = Shell::Zsh.plugin().unwrap();

        let actual = [
            "function _forge_apply_keybindings() {\n    _forge_capture_tab_widget\n",
            "[[ -n \"$_WISSETTY_TAB_WIDGET\" ]] && return 0",
            "[[ \"$widget\" == (forge-completion|undefined-key) ]] && return 0",
            "zle \"${_WISSETTY_TAB_WIDGET:-expand-or-complete}\" -w\n",
        ]
        .map(|part| fixture.contains(part));

        let expected = [true, true, true, true];
        assert_eq!(actual, expected);
    }

    /// The plugin text without the clap completions, which change with every
    /// CLI option.
    #[cfg(not(windows))]
    #[test]
    fn test_zsh_plugin_snapshot() {
        let fixture = Shell::Zsh.plugin().unwrap();
        let (plugin, rest) = fixture.split_once("# --- Clap Completions ---").unwrap();

        insta::assert_snapshot!("zsh_plugin", plugin);
        assert!(rest.ends_with("\n_WISSETTY_PLUGIN_LOADED=$(date +%s)\n"));
    }

    #[cfg(not(windows))]
    #[test]
    fn test_zsh_theme_snapshot() {
        insta::assert_snapshot!("zsh_theme", Shell::Zsh.theme());
    }

    /// The PowerShell plugin without the clap completions.
    #[cfg(any(windows, feature = "powershell"))]
    #[test]
    fn test_powershell_plugin_snapshot() {
        let fixture = Shell::PowerShell
            .plugin_for(Path::new("C:\\it's here\\wissetty.exe"))
            .unwrap();
        let (plugin, rest) = fixture.split_once("# --- Clap Completions ---").unwrap();

        insta::assert_snapshot!("powershell_plugin", plugin);
        assert!(rest.contains("Register-ArgumentCompleter -Native -CommandName 'wissetty'"));
        assert!(!rest.contains("using namespace"));
    }

    #[cfg(any(windows, feature = "powershell"))]
    #[test]
    fn test_powershell_theme_snapshot() {
        insta::assert_snapshot!("powershell_theme", Shell::PowerShell.theme());
    }

    #[test]
    fn test_escape_powershell() {
        let actual = escape_powershell("C:\\it's ‘a’ \"$b`");
        let expected = "C:\\it''s ‘‘a’’ \"$b`";
        assert_eq!(actual, expected);
    }
}
