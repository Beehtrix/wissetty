use include_dir::{Dir, include_dir};

use super::style::PromptStyle;

/// Embeds the plugin files of the ZSH integration
static ZSH_PLUGIN_LIB: Dir<'static> =
    include_dir!("$CARGO_MANIFEST_DIR/../../shell-plugin/zsh/lib");

/// Embeds the plugin files of the Bash integration
static BASH_PLUGIN_LIB: Dir<'static> =
    include_dir!("$CARGO_MANIFEST_DIR/../../shell-plugin/bash/lib");

/// Shells that Wissetty integrates with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Shell {
    /// Z shell
    Zsh,
    /// Bash
    Bash,
}

/// Everything the shared code needs to know about one shell.
pub struct ShellSpec {
    /// Name shown to the user.
    pub name: &'static str,
    /// Executable, which is also the name of the `wissetty` subcommand.
    pub command: &'static str,
    /// Plugin files, joined in the order of their paths.
    pub plugin_lib: &'static Dir<'static>,
    /// Shell code placed before the plugin files.
    pub plugin_prologue: &'static str,
    /// Shell code placed after the completions.
    pub plugin_epilogue: &'static str,
    /// Theme script.
    pub theme: &'static str,
    /// Content of the marked block in the startup file.
    pub setup_block: &'static str,
    /// Diagnostics script.
    pub doctor: &'static str,
    /// Script that prints the keyboard shortcuts.
    pub keyboard: &'static str,
    /// Startup file that setup edits.
    pub startup_file: &'static str,
    /// Environment variable that names the directory of the startup file when
    /// it is not the home directory.
    pub startup_dir_variable: Option<&'static str>,
    /// Option that keeps the shell from reading its startup files.
    pub no_startup_option: &'static str,
    /// Command that replaces the running shell with a fresh one.
    pub reload_command: &'static str,
    /// Generator of the command line completions.
    pub completions: clap_complete::Shell,
    /// Markup of the status text.
    pub prompt_style: PromptStyle,
}

static ZSH: ShellSpec = ShellSpec {
    name: "ZSH",
    command: "zsh",
    plugin_lib: &ZSH_PLUGIN_LIB,
    plugin_prologue: "",
    plugin_epilogue: "",
    theme: include_str!("../../../../shell-plugin/zsh/theme.zsh"),
    setup_block: include_str!("../../../../shell-plugin/zsh/setup.zsh"),
    doctor: include_str!("../../../../shell-plugin/zsh/doctor.zsh"),
    keyboard: include_str!("../../../../shell-plugin/zsh/keyboard.zsh"),
    startup_file: ".zshrc",
    startup_dir_variable: Some("ZDOTDIR"),
    no_startup_option: "-f",
    reload_command: "exec zsh",
    completions: clap_complete::Shell::Zsh,
    prompt_style: PromptStyle::Zsh,
};

static BASH: ShellSpec = ShellSpec {
    name: "Bash",
    command: "bash",
    plugin_lib: &BASH_PLUGIN_LIB,
    plugin_prologue: include_str!("../../../../shell-plugin/bash/prologue.bash"),
    plugin_epilogue: include_str!("../../../../shell-plugin/bash/epilogue.bash"),
    theme: include_str!("../../../../shell-plugin/bash/theme.bash"),
    setup_block: include_str!("../../../../shell-plugin/bash/setup.bash"),
    doctor: include_str!("../../../../shell-plugin/bash/doctor.bash"),
    keyboard: include_str!("../../../../shell-plugin/bash/keyboard.bash"),
    startup_file: ".bashrc",
    startup_dir_variable: None,
    no_startup_option: "--norc",
    reload_command: "exec bash",
    completions: clap_complete::Shell::Bash,
    prompt_style: PromptStyle::Bash,
};

impl Shell {
    /// Returns the description of this shell.
    pub fn spec(self) -> &'static ShellSpec {
        match self {
            Shell::Zsh => &ZSH,
            Shell::Bash => &BASH,
        }
    }
}
