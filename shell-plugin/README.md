# Wissetty shell plugins

This directory holds the source of the plugins and themes that `wissetty zsh setup` and `wissetty bash setup` install. The files are part of the `wissetty` binary and are not loaded from here.

Every shell has its own directory, `zsh/` or `bash/`, with the same file names:

| File | Content |
| --- | --- |
| `lib/` | The plugin: all files are joined in the order of their paths |
| `prologue`, `epilogue` | Code before and after the plugin, only if the shell needs it |
| `theme` | The status in the prompt |
| `setup` | The block that setup writes to the startup file |
| `doctor` | The diagnostics |
| `keyboard` | The list of keyboard shortcuts |

`crates/forge_main/src/shell/spec.rs` embeds the files. For setup, commands, settings and troubleshooting, read [ZSH integration](../docs/zsh.md) and [Bash integration](../docs/bash.md).
