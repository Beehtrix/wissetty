# PowerShell integration

## Objective

Issue #87: the `:` commands, completion, prompt status and diagnostics of the ZSH plugin work in PowerShell 7.4 or later on Windows. The Windows binary contains only the PowerShell integration, the other binaries only ZSH and Bash, whose behaviour does not change.

## Out of Scope

- Windows PowerShell 5.1, which gets one clear message, and hosts other than the console, such as the VS Code extension.
- PowerShell on Linux and macOS, and ZSH or Bash with the Windows binary (Git Bash, MSYS2). WSL uses the Linux binary.
- Live highlighting of `:` lines and wrapping dropped file paths, terminal marks (OSC 133).
- Porting the dispatch to Rust, or changing the global `shell` value.

## Status

- **Done:** prototype on PowerShell 7.4.22 and 7.7.1 on Linux.
- **Next:** task 1. Codex approved the plan in the fifth review.
- **Open questions:** none. Windows is tested only in CI.

## Implementation Plan

- [ ] 1. Add `Shell::PowerShell` to the shell layer (`crates/forge_main/src/shell/{spec,detect,plugin,script}.rs`, `cli.rs`, `ui.rs`). Variants, subcommands and embedded scripts of ZSH and Bash are compiled with `cfg(not(windows))`, those of PowerShell with `cfg(any(windows, feature = "powershell"))`. Unit tests follow the same conditions. The feature is off by default, no release enables it; it only lets tests run on Linux. `ShellSpec` gets a subcommand name (`powershell`) apart from the executable (`pwsh`), and the POSIX lines that mark a loaded plugin or theme. On Windows `wissetty setup` and `doctor` always mean PowerShell, also in `cmd.exe`. Scripts run with `pwsh -NoProfile -Command`, which no execution policy blocks. Proof: unit tests for parsing and detection; a Linux build without the feature rejects `wissetty powershell`; the ZSH and Bash snapshots do not change.
- [ ] 2. Generate the plugin from `shell-plugin/powershell/`: `using namespace` lines first, then a version check that 5.1 can parse, then one module, replaced when it is loaded again. It does nothing without PSReadLine or when the session was started for a command or script (`-Command`, `-File`, without `-NoExit`). The generator writes the path of the running executable into the plugin, because npm's `.cmd` file would interpret prompts. `WISSETTY_BIN` has priority. Proof: snapshot; tests for `-Command` and `-File` with PSReadLine in the profile, and for loading twice.
- [ ] 3. Take over `:` lines (`lib/bindings.ps1`). Enter and every key bound to a function that accepts the line get a handler. It stores a matching line, adds it to the history and submits an internal command, which a wrapper around the existing `PSConsoleHostReadLine` returns. For all other lines it calls what the key had before: the function, or the script block of the user, read from PSReadLine's key table. On a `:` line Enter inserts a line break if more keys are queued (private field `_queuedKeys`) or arrive within 50 ms. Proof: terminal tests with quotes, `$`, backticks, `>`, `|`, `;`, non-ASCII text and a multi-line paste, also in delayed parts, in all three edit modes; tests that `prompt`, a wrapper and an Enter script block of the user survive, also with an unmatched quote.
- [ ] 4. Port all actions (`lib/dispatcher.ps1`, `lib/actions/*.ps1`, `lib/helpers.ps1`) with the behaviour of the Bash files. Output goes straight to the terminal; captured output and pickers use `ProcessStartInfo` with UTF-8, only stdout redirected and `WorkingDirectory` set to the current location. `$PSNativeCommandArgumentPassing` is `Standard` inside the module. Session values reach only child processes. Proof: a test in `shell/mod.rs` compares names, aliases and actions with ZSH, and shared names with `AppCommand`, which replaced `built_in_commands.json`; terminal tests check the received arguments, also with `Legacy` in the profile, and the directory after `Set-Location`.
- [ ] 5. Place results in the prompt line: `:suggest`, `:edit`, `:commit-preview` through the `PowerShell.OnIdle` event. `:copy` uses `Set-Clipboard`. PowerShell's escape function quotes the commit message. No Alt keys: `:edit` covers them. Without a configured editor `notepad.exe` opens. Proof: terminal tests.
- [ ] 6. Completion: Tab opens the picker for `:command`, for `@` words on `:` lines and for a lone `@` elsewhere; otherwise it calls what Tab had, so splatting (`@name`) still completes. The clap generator completes the CLI. Proof: terminal tests.
- [ ] 7. Context and status: the wrapper records recent commands, exit codes and times, but only commands that PSReadLine's `AddToHistoryHandler` admits to the history file, and none with `HistorySaveStyle` `SaveNothing`; it obeys `WISSETTY_TERM` and `WISSETTY_TERM_MAX_COMMANDS`; the theme puts agent, model and tokens in front of the user's prompt and keeps `$?` and `$LASTEXITCODE`. `PromptStyle` gets a variant with plain ANSI. Proof: unit test for the style; terminal tests for status, context, its settings and both exclusions.
- [ ] 8. `setup`, `doctor`, `keyboard` for PowerShell (`shell/setup.rs`, `ui.rs`, `shell-plugin/powershell/*.ps1`). `pwsh` reports its version, `$PROFILE` (current user, console host) and the effective execution policy. The existing setup code writes block and backup and now also creates the folder; the questions about fonts and editor, which write `export` lines, are skipped. If the policy is `Restricted` or `AllSigned`, setup prints the command that changes it. The block checks version and PSReadLine and reads the plugin as UTF-8. Without `pwsh`, setup names the required version. Proof: snapshots; tests with the real binary for rerun, backup, policy and missing `pwsh`.
- [ ] 9. Windows fixes. `command_generator.rs` uses a shell name passed by the plugin for `:suggest` only, and its template gets a PowerShell rule. The preview in `forge_select` no longer takes a shell string: the conversation picker passes its two programs with arguments, the file picker a path, shown as a directory listing, with `bat`, or read in-process. Proof: snapshot of the generator prompt; unit tests of both previews with quotes in names, also on Windows.
- [ ] 10. Tests in CI and documentation. `crates/forge_main/tests/powershell/` needs the feature on Linux and uses `portable-pty` (ConPTY and Unix) and a recording stand-in for the binary. `forge_ci` generates a job for Linux and Windows with 7.4.22 and 7.7.1, checked by checksum, and one 5.1 check; on Windows it checks that `wissetty zsh` does not exist. Write `docs/powershell.md`, update pages that name the shells, README, startup tip, release notes and a decision record. Proof: workflow test of `forge_ci`.

## Verification Criteria

- All acceptance criteria of issue #87 within this scope have a test.
- All checks of `run-quality-check` pass; the PowerShell tests on 7.4.22 and 7.7.1.

## Decisions

- The user wants a simple solution. Rare cases (signed or downloaded profiles, unloading the plugin) are documented limits.
- The user split the shells by platform.
- Actions run as a normal command, not in the key handler, where the prototype overwrote output.
- The plugin must be the last part of the profile: setting `EditMode` later removes key handlers, and a later prompt hides the status.

## Potential Risks and Mitigations

1. **A PSReadLine update renames the private fields**
   Mitigation: waiting for keys still works, and handlers of the user keep their keys. A stall over 50 ms can still split a paste from the terminal, because PSReadLine has no bracketed paste; its own `Paste` (Ctrl+V) inserts everything.
2. **Windows behaves differently from Linux**
   Mitigation: the same terminal tests run there in CI.

## Alternative Approaches

1. Only `CommandNotFoundAction` instead of a key handler: PowerShell would interpret the prompt first.
