# 0010: PowerShell integration only in the Windows program

- **Date:** 2026-12-27
- **Status:** in force
- **Source:** [#87](https://github.com/aigent-ist/wissetty/issues/87)

## Decision

The Windows program contains only the PowerShell integration, the programs for Linux and macOS only ZSH and Bash. PowerShell 7.4 or newer is required. The cargo feature `powershell` adds the integration on other systems, but only so that its tests can run there; no release enables it.

The plugin is written in PowerShell. Its handler for Enter stores a `:` line, and a wrapper around `PSConsoleHostReadLine` returns an internal command instead, so an action runs like any other command. [PowerShell integration](../powershell.md) describes the behaviour.

## Reasons

- ZSH and Bash cannot run in `cmd.exe` or PowerShell, and PowerShell is mainly a shell for Windows.
- PowerShell must not interpret a prompt, so the line has to be taken before it is parsed.
- An action that ran inside the key handler overwrote its own output on the screen.

## Rejected

- **Only `CommandNotFoundAction`:** PowerShell interprets quotes, `$` and `|` before it is called.
- **Moving the `:` commands of all shells to Rust:** a large change to ZSH and Bash, which already work.
- **Windows PowerShell 5.1:** it passes arguments with quotes incorrectly. It shows one message that names the required version.

## Consequences

- Git Bash and MSYS2 have no `:` commands with the Windows program. WSL uses the program for Linux.
- To recognise a paste, the plugin reads a private field of PSReadLine. If an update renames it, only waiting for more keys remains.
- There are no Alt keys as in ZSH and Bash; `:edit` replaces them.
- The block must stay last in the profile, because a later `EditMode` or prompt replaces the keys or the status.
