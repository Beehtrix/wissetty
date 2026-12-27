# 0006: Each shell has its own plugin scripts

- **Date:** 2026-12-26
- **Status:** in force
- **Source:** [#70](https://github.com/aigent-ist/wissetty/issues/70)

## Decision

The ZSH and Bash plugins are separate scripts in `shell-plugin/`. The Rust code that generates, installs and checks them is shared: a shell is one variant of `Shell` and one `ShellSpec` in `crates/forge_main/src/shell/`. A test compares the commands and aliases of all shells.

The Bash plugin works in plain Bash 4.4 or newer. `ble.sh` is supported but not required.

## Reasons

- The ZSH plugin works and does not have to change when another shell is added.
- A third shell needs its scripts and one description, not a copy of the setup and the diagnostics.
- Many servers have only plain Bash. Version 4.4 is the first that can print the prompt again, and 3.2 loses ordinary commands with the binding of the Enter key.
- The Alt keys do the same in every shell, also in the Vi modes. Only a key that the user has bound differs: Bash keeps it, because `.bashrc` can tell whether a key is free.
- In Bash, `:` commands run from `PROMPT_COMMAND`. Inside a key binding the terminal is in raw mode, and questions lose their input.

## Rejected

- **Dispatching the `:` commands in Rust for all shells:** less code later, but it would change the ZSH plugin.
- **A shell function for every command:** Bash would interpret the text of the prompt.
- **Requiring `ble.sh` or `bash-preexec`:** they are not available on many servers.
- **A separate list of the commands:** a third place to maintain. The test reads the scripts instead.
- **Moving the ZSH scripts to `shell-plugin/zsh/`:** it could break checkouts that are loaded directly. [0009](0009-2026-12-27-shell-plugin-directories.md) changed this point.
- **A right-aligned status in plain Bash:** long lines overwrite it.

## Consequences

A new `:` command must be added to the scripts of every shell; the test fails otherwise. `ble.sh` support uses internal functions of that program, so the plugin checks that they exist, and CI tests fixed versions.
