# PowerShell integration

## Objective

Issue #87: the `:` commands, completion, prompt status and diagnostics of the ZSH plugin work in PowerShell 7.4 or later on Windows, Linux and macOS. ZSH and Bash stay as they are.

## Out of Scope

- Windows PowerShell 5.1. It gets one clear message.
- Live highlighting of `:` lines (PSReadLine has no API) and terminal marks (OSC 133).
- Wrapping dropped file paths in `@[...]`: PSReadLine reports no paste.
- Porting the dispatch to Rust, or changing the global `shell` value, which the tool executor uses.

## Status

- **Done:** prototype on PowerShell 7.4.22 and 7.7.1 (Linux; Emacs, Vi and Windows modes): line taken over unchanged, 300 pasted lines sent as one prompt, text placed in the next prompt line, terminal output kept, exit code kept.
- **Next:** task 1.
- **Open questions:** none. Windows can only be tested in CI, after a push.

## Implementation Plan

- [ ] 1. Add `Shell::PowerShell` to the shell layer (`crates/forge_main/src/shell/{spec,detect,plugin,script}.rs`, `cli.rs`, `ui.rs`). `ShellSpec` gets a subcommand name (`powershell`) apart from the executable (`pwsh`), and the POSIX lines that mark a loaded plugin or theme become part of the spec. Detection knows `pwsh` and `.exe` names; on Windows the fallback is PowerShell. Scripts run with `pwsh -NoProfile -Command`, which no execution policy blocks. Proof: unit tests for detection and parsing; the ZSH and Bash snapshots do not change.
- [ ] 2. Generate the plugin from `shell-plugin/powershell/`: `using namespace` lines first (clap needs them there), then a version check in syntax that 5.1 can parse, then one module that holds all state and is replaced when it is loaded again. It does nothing without PSReadLine, which is only loaded in interactive sessions. The generator writes the path of the running executable into the plugin, because the `.cmd` file of an npm installation would interpret prompts. `WISSETTY_BIN` has priority. Proof: snapshot; tests for `-Command`, `-File` and loading twice.
- [ ] 3. Take over `:` lines (`lib/bindings.ps1`). Every key bound to `AcceptLine` or `ViAcceptLine` gets a handler that stores a matching line, adds it to the history and submits an internal command. A wrapper around the existing `PSConsoleHostReadLine` returns that command, so it also covers Enter handlers of the user. If more keys are waiting (private field `_queuedKeys`, else `Console.KeyAvailable`), Enter inserts a line break. Keys with a handler of the user stay. Proof: terminal tests with quotes, `$`, backticks, `>`, `|`, `;`, non-ASCII text and a multi-line paste in all three edit modes; tests that `prompt`, a key binding and a wrapper of the user survive, also after unloading.
- [ ] 4. Port all actions (`lib/dispatcher.ps1`, `lib/actions/*.ps1`, `lib/helpers.ps1`) with the behaviour of the Bash files. Output goes straight to the terminal; captured output and pickers use `ProcessStartInfo` with UTF-8 and only stdout redirected. `$PSNativeCommandArgumentPassing` is `Standard` inside the module. Session values reach only child processes. Proof: a test in `shell/mod.rs` compares the dispatch with ZSH and with `built_in_commands.json`; terminal tests check the arguments the binary receives.
- [ ] 5. Place results in the prompt line: `:suggest`, `:edit`, `:commit-preview` through the `PowerShell.OnIdle` event, and with Enter if the event has not run yet. `:copy` uses `Set-Clipboard`. The commit message is quoted with PowerShell's own escape function, which also covers typographic quotes. Alt+E, Alt+: and Alt+; work as in Bash. Proof: terminal tests for each command and key.
- [ ] 6. Completion: Tab opens the picker for `:command` and for `@` words on `:` lines, otherwise it calls the function that Tab had. The clap generator completes the CLI. Proof: terminal tests for the three cases, with `MenuComplete` set by the user.
- [ ] 7. Context and status: the wrapper records recent commands, exit codes and times, without the internal command; the theme puts agent, model and tokens in front of the user's prompt and keeps `$?` and `$LASTEXITCODE`. `PromptStyle` gets a variant with plain ANSI. Proof: unit test for the style; terminal tests for context and status.
- [ ] 8. `setup`, `doctor`, `keyboard` for PowerShell (`shell/setup.rs`, `ui.rs`, `shell-plugin/powershell/*.ps1`). `pwsh` reports its version, `$PROFILE` and execution policy; setup creates the folder, keeps a backup, line endings and a UTF-8 BOM, writes the block last, and explains `Restricted` and `AllSigned` with the command that fixes them. The block checks version and PSReadLine and reads the plugin as UTF-8. If only `powershell.exe` exists, setup names the required version. Proof: snapshots; tests with the real binary for rerun, backup, policy and missing `pwsh`.
- [ ] 9. Fix what is wrong on Windows. `command_generator.rs` uses a shell name passed by the plugin for `:suggest` only, and its template gets a PowerShell rule. The preview in `forge_select` runs programs directly instead of `/bin/sh -c`, and files are read in-process if `bat` is missing. Proof: snapshot of the generator prompt; unit tests of the preview with quotes in names.
- [ ] 10. Tests in CI and documentation. `crates/forge_main/tests/powershell/` uses `portable-pty` (ConPTY and Unix) and a small recording program in place of the binary. `forge_ci` generates a job for Linux and Windows with 7.4.22 and 7.7.1, checked by checksum, and one 5.1 check. Write `docs/powershell.md`, update the pages that name the shells, README, startup tip, release notes and a decision record. Proof: workflow test of `forge_ci`, documentation tests.

## Verification Criteria

- All acceptance criteria of issue #87 have a test, except those that need a person at Windows Terminal; the final report names them.
- Workspace tests, both clippy runs and the format check pass.
- The PowerShell tests pass locally on 7.4.22 and 7.7.1.

## Decisions

- One module instead of global functions: private state, clean unloading, no name clashes.
- Actions run as a normal command after the line is accepted, not in the key handler: the prototype showed wrong cursor positions and overwritten output there.
- Status in front of the prompt as in Bash; text at the right edge is overwritten by long lines.
- The plugin must be the last part of the profile: setting `EditMode` later removes key handlers.

## Potential Risks and Mitigations

1. **A PSReadLine update renames `_queuedKeys`**
   Mitigation: without the field, `Console.KeyAvailable` remains and a paste may arrive in parts; the terminal test on the newest version shows it.
2. **Windows behaves differently from Linux**
   Mitigation: the same terminal tests run on Windows in CI. Until a push this is reported as untested.
3. **A profile loads another prompt after the plugin**
   Mitigation: known limit; the status disappears, commands keep working. Documented.

## Alternative Approaches

1. Only `CommandNotFoundAction` instead of a key handler: PowerShell would parse the prompt first and interpret its special characters.
2. Execute the action inside the key handler: rejected after the prototype.
3. Text of the next line through terminal answers as in Bash: .NET reads the answers itself.
