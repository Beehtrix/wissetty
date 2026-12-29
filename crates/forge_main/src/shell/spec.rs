//! Descriptions of the shells.
//!
//! The Windows binary contains only the PowerShell integration, the other
//! binaries only ZSH and Bash.

use include_dir::{Dir, include_dir};

use super::style::PromptStyle;

/// Embeds the plugin files of the ZSH integration
#[cfg(not(windows))]
static ZSH_PLUGIN_LIB: Dir<'static> =
    include_dir!("$CARGO_MANIFEST_DIR/../../shell-plugin/zsh/lib");

/// Embeds the plugin files of the Bash integration
#[cfg(not(windows))]
static BASH_PLUGIN_LIB: Dir<'static> =
    include_dir!("$CARGO_MANIFEST_DIR/../../shell-plugin/bash/lib");

/// Embeds the plugin files of the PowerShell integration
#[cfg(any(windows, feature = "powershell"))]
static POWERSHELL_PLUGIN_LIB: Dir<'static> =
    include_dir!("$CARGO_MANIFEST_DIR/../../shell-plugin/powershell/lib");

/// Shells that Wissetty integrates with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
// PowerShell is a name
#[allow(clippy::enum_variant_names)]
pub enum Shell {
    /// Z shell
    #[cfg(not(windows))]
    Zsh,
    /// Bash
    #[cfg(not(windows))]
    Bash,
    /// PowerShell 7.4 or later
    #[cfg(any(windows, feature = "powershell"))]
    #[value(name = "powershell")]
    PowerShell,
}

/// Everything the shared code needs to know about one shell.
pub struct ShellSpec {
    /// Name shown to the user.
    pub name: &'static str,
    /// Name of the `wissetty` subcommand.
    pub subcommand: &'static str,
    /// Executable.
    pub command: &'static str,
    /// Arguments of the executable before the text of a script. They keep the
    /// shell from reading its startup files.
    pub script_arguments: &'static [&'static str],
    /// How to get the executable, added to the error when it cannot be
    /// started.
    pub install_hint: &'static str,
    /// Plugin files, joined in the order of their paths.
    pub plugin_lib: &'static Dir<'static>,
    /// Shell code placed before the plugin files.
    pub plugin_prologue: &'static str,
    /// Shell code placed after the completions.
    pub plugin_epilogue: &'static str,
    /// Shell code that marks the plugin as loaded.
    pub plugin_loaded: &'static str,
    /// Theme script.
    pub theme: &'static str,
    /// Shell code that marks the theme as loaded.
    pub theme_loaded: &'static str,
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
    #[cfg(not(windows))]
    pub startup_dir_variable: Option<&'static str>,
    /// Whether setup asks for the font and the editor, which it writes as
    /// `export` lines.
    pub asks_for_exports: bool,
    /// What to do after setup to load the plugin.
    pub reload_hint: &'static str,
    /// Generator of the command line completions.
    pub completions: clap_complete::Shell,
    /// Markup of the status text.
    pub prompt_style: PromptStyle,
}

/// Marks the plugin as loaded, with the time
#[cfg(not(windows))]
const POSIX_PLUGIN_LOADED: &str = "\n_WISSETTY_PLUGIN_LOADED=$(date +%s)\n";

/// Marks the theme as loaded, with the time
#[cfg(not(windows))]
const POSIX_THEME_LOADED: &str = "\n_WISSETTY_THEME_LOADED=$(date +%s)\n";

#[cfg(not(windows))]
static ZSH: ShellSpec = ShellSpec {
    name: "ZSH",
    subcommand: "zsh",
    command: "zsh",
    script_arguments: &["-c"],
    install_hint: "",
    plugin_lib: &ZSH_PLUGIN_LIB,
    plugin_prologue: "",
    plugin_epilogue: "",
    plugin_loaded: POSIX_PLUGIN_LOADED,
    // The theme also works without the plugin, so it brings the status function
    theme: concat!(
        include_str!("../../../../shell-plugin/zsh/lib/prompt.zsh"),
        "\n",
        include_str!("../../../../shell-plugin/zsh/theme.zsh")
    ),
    theme_loaded: POSIX_THEME_LOADED,
    setup_block: include_str!("../../../../shell-plugin/zsh/setup.zsh"),
    doctor: include_str!("../../../../shell-plugin/zsh/doctor.zsh"),
    keyboard: include_str!("../../../../shell-plugin/zsh/keyboard.zsh"),
    startup_file: ".zshrc",
    startup_dir_variable: Some("ZDOTDIR"),
    asks_for_exports: true,
    reload_hint: "run `exec zsh` now (or open a new terminal window) to load the updated shell config",
    completions: clap_complete::Shell::Zsh,
    prompt_style: PromptStyle::Zsh,
};

#[cfg(not(windows))]
static BASH: ShellSpec = ShellSpec {
    name: "Bash",
    subcommand: "bash",
    command: "bash",
    script_arguments: &["-c"],
    install_hint: "",
    plugin_lib: &BASH_PLUGIN_LIB,
    plugin_prologue: include_str!("../../../../shell-plugin/bash/prologue.bash"),
    plugin_epilogue: include_str!("../../../../shell-plugin/bash/epilogue.bash"),
    plugin_loaded: POSIX_PLUGIN_LOADED,
    theme: include_str!("../../../../shell-plugin/bash/theme.bash"),
    theme_loaded: POSIX_THEME_LOADED,
    setup_block: include_str!("../../../../shell-plugin/bash/setup.bash"),
    doctor: include_str!("../../../../shell-plugin/bash/doctor.bash"),
    keyboard: include_str!("../../../../shell-plugin/bash/keyboard.bash"),
    startup_file: ".bashrc",
    startup_dir_variable: None,
    asks_for_exports: true,
    reload_hint: "run `exec bash` now (or open a new terminal window) to load the updated shell config",
    completions: clap_complete::Shell::Bash,
    prompt_style: PromptStyle::Bash,
};

#[cfg(any(windows, feature = "powershell"))]
static POWERSHELL: ShellSpec = ShellSpec {
    name: "PowerShell",
    subcommand: "powershell",
    command: "pwsh",
    // A command is not subject to the execution policy, unlike a script file
    script_arguments: &["-NoLogo", "-NoProfile", "-Command"],
    install_hint: ". PowerShell 7.4 or later is required: https://aka.ms/powershell",
    plugin_lib: &POWERSHELL_PLUGIN_LIB,
    plugin_prologue: include_str!("../../../../shell-plugin/powershell/prologue.ps1"),
    plugin_epilogue: include_str!("../../../../shell-plugin/powershell/epilogue.ps1"),
    plugin_loaded: "",
    theme: include_str!("../../../../shell-plugin/powershell/theme.ps1"),
    theme_loaded: "",
    setup_block: include_str!("../../../../shell-plugin/powershell/setup.ps1"),
    doctor: include_str!("../../../../shell-plugin/powershell/doctor.ps1"),
    keyboard: include_str!("../../../../shell-plugin/powershell/keyboard.ps1"),
    // PowerShell reports the path itself
    startup_file: "$PROFILE",
    #[cfg(not(windows))]
    startup_dir_variable: None,
    asks_for_exports: false,
    reload_hint: "open a new PowerShell 7 window (`pwsh`) to load the updated profile; \
                  the `:` commands do not work in cmd.exe",
    completions: clap_complete::Shell::PowerShell,
    prompt_style: PromptStyle::PowerShell,
};

impl Shell {
    /// Returns the description of this shell.
    pub fn spec(self) -> &'static ShellSpec {
        match self {
            #[cfg(not(windows))]
            Shell::Zsh => &ZSH,
            #[cfg(not(windows))]
            Shell::Bash => &BASH,
            #[cfg(any(windows, feature = "powershell"))]
            Shell::PowerShell => &POWERSHELL,
        }
    }
}
