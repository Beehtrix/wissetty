# Wissetty shell plugins

This directory holds the source of the plugins and themes that `wissetty setup` installs. The files are part of the `wissetty` binary and are not loaded from here: PowerShell on Windows, ZSH and Bash on the other systems.

Every shell has its own directory, `zsh/`, `bash/` or `powershell/`, with the same file names:

| File | Content |
| --- | --- |
| `lib/` | The plugin: all files are joined in the order of their paths |
| `prologue`, `epilogue` | Code before and after the plugin, only if the shell needs it |
| `theme` | The status in the prompt. The ZSH theme also contains `lib/prompt.zsh` |
| `setup` | The block that setup writes to the startup file |
| `doctor` | The diagnostics |
| `keyboard` | The list of keyboard shortcuts |

`crates/forge_main/src/shell/spec.rs` embeds the files. For setup, commands, settings and troubleshooting, read [ZSH integration](../docs/zsh.md), [Bash integration](../docs/bash.md) and [PowerShell integration](../docs/powershell.md).
