use anyhow::Result;
use clap::CommandFactory;
use clap_complete::generate;

use super::{Shell, normalize_script};
use crate::cli::Cli;

impl Shell {
    /// Generates the complete plugin by combining the embedded files and the
    /// clap completions.
    ///
    /// # Errors
    ///
    /// Returns error if an embedded file or the completions are not UTF-8
    pub fn plugin(self) -> Result<String> {
        let spec = self.spec();
        let mut output = strip_comments(spec.plugin_prologue);

        // Join the embedded files
        for file in forge_embed::files(spec.plugin_lib) {
            output.push_str(&strip_comments(std::str::from_utf8(file.contents())?));
        }

        // Generate clap completions for the CLI
        let mut cmd = Cli::command();
        let mut completions = Vec::new();
        generate(spec.completions, &mut cmd, "wissetty", &mut completions);

        // Append completions to the output with clear separator
        output.push_str("\n# --- Clap Completions ---\n");
        output.push_str(&String::from_utf8(completions)?);

        // Set a variable to indicate the plugin is loaded (with timestamp)
        output.push_str("\n_WISSETTY_PLUGIN_LOADED=$(date +%s)\n");
        output.push_str(&strip_comments(spec.plugin_epilogue));

        Ok(output)
    }

    /// Generates the theme that shows the status in the prompt.
    pub fn theme(self) -> String {
        let mut content = normalize_script(self.spec().theme);

        // Set a variable to indicate the theme is loaded (with timestamp)
        content.push_str("\n_WISSETTY_THEME_LOADED=$(date +%s)\n");
        content
    }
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
            // D and A markers follow the action, with _forge_reset at the end
            && fixture.contains(
                "    local action_status=$?\n    _forge_osc133_emit \"D;$action_status\"\n    _forge_osc133_emit \"A\"\n    _forge_reset",
            );
        let expected = true;
        assert_eq!(actual, expected);
    }

    /// `zle reset-prompt` moves up by the height of the prompt and erases the
    /// output of an action. Only widgets without output may call it.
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
    #[test]
    fn test_generated_plugin_registers_zvm_after_init_hook() {
        let fixture = Shell::Zsh.plugin().unwrap();
        let actual = fixture.contains("function _forge_apply_keybindings()")
            && fixture.contains("typeset -ga zvm_after_init_commands")
            && fixture.contains("zvm_after_init_commands+=('_forge_apply_keybindings')");
        let expected = true;
        assert_eq!(actual, expected);
    }

    /// The plugin text without the clap completions, which change with every
    /// CLI option.
    #[test]
    fn test_zsh_plugin_snapshot() {
        let fixture = Shell::Zsh.plugin().unwrap();
        let (plugin, rest) = fixture.split_once("# --- Clap Completions ---").unwrap();

        insta::assert_snapshot!("zsh_plugin", plugin);
        assert!(rest.ends_with("\n_WISSETTY_PLUGIN_LOADED=$(date +%s)\n"));
    }

    #[test]
    fn test_zsh_theme_snapshot() {
        insta::assert_snapshot!("zsh_theme", Shell::Zsh.theme());
    }
}
