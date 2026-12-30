# Turn MCP servers on and off from a list

## Objective

Issue #364: `wissetty mcp toggle`, `/mcp-toggle` in the interactive mode and `:mcp-toggle` in ZSH, Bash and PowerShell open a list of the servers in the user's `.mcp.json` with their state. Enter switches the selected server and the list stays open, Esc closes it. Only the `disable` setting of the selected server changes in the file.

Since the issue was written, #375 has put all `mcp` commands of the shells and the interactive mode behind the experiment `mcp_commands`. The new command joins this experiment, so `:help` and the completion show it only while the experiment is on, and `wissetty mcp toggle` is refused while it is off, like `wissetty mcp edit`.

## Out of Scope

- Servers in the `.mcp.json` of a project, and single tools of a server. The issue excludes both. A project file is never written, so the saved trust answer stays valid.
- A name as an argument of the command.

## Status

Tasks 1 to 6 are done, except the point in the release notes, which needs the link of the pull request. Task 7 is open.

## Implementation Plan

- [x] 1. Add a function to `crates/forge_domain/src/mcp.rs` that takes the text of a configuration file, a server name and the wanted state and returns the new text. It finds the server with borrowed `RawValue` slices of `serde_json` (its feature `raw_value` is already on), replaces the value of `disable`, or inserts the setting before the first one with the same whitespace when it is absent. Everything else stays byte for byte. It fails when the server is not in the text. Tests in the same file: value replaced, setting inserted in a file with and without line breaks, unknown settings, order and other servers unchanged, name with escapes, missing server.
- [x] 2. Add a method to `McpConfigManager` and `API` that reads the user file, applies the function and writes the file. It is implemented in `crates/forge_services/src/mcp/manager.rs` and passed through in `forge_app/src/services.rs` and `forge_api`. The file is read again at each switch, so an edit saved before the switch is kept. The mock in `mcp/service.rs` gets the method too. Test in `manager.rs`: the user file changes only in `disable`, and a project file with a server of the same name stays as it is.
- [x] 3. Add the list to `crates/forge_main/src/ui.rs`, following `on_experiments`: rows with `[on]` or `[off]` and the escaped name, built from the user scope. After each switch it calls the existing `reload_mcp`, so that a running session drops its tools. Without a terminal the rows are printed and nothing changes. Without servers a message on stderr names the user file. Test in the same file: the rows for a server that is on and one that is off.
- [x] 4. Add `McpCommand::Toggle` in `cli.rs` and `AppCommand::McpToggle` in `model.rs`, both behind the experiment and both handled by the function of task 3. Extend the tests in `model.rs` for parsing and for the list of commands. Tests in `crates/forge_main/tests/network.rs`: refused while the experiment is off; without a terminal the list is printed and the file is unchanged; without user servers the message appears.
- [x] 5. Add `mcp-toggle` to the dispatcher and the MCP actions of the three plugins in `shell-plugin/`, in the same way as `mcp-edit`. Extend the tests `tests/bash/plugin.rs` and `tests/powershell/plugin.rs` and accept the snapshots of the ZSH and PowerShell plugins after a look at the difference.
- [x] 6. Describe the command completely in `docs/experimental/mcp-commands.md`, including the limits below, correct its statement that there is no such command, limit its statements about the list to the commands that pick a server, and add it to the lists in `docs/cli.md`, `docs/usage.md`, `docs/zsh.md`, `docs/bash.md`, `docs/powershell.md` and `docs/mcp.md`. The point in `docs/releases/v1.2.0.md` follows with the link in a second commit, after the pull request is open, as `AGENTS.md` says.
- [ ] 7. Move the decisions below to a new record in `docs/decisions/` and remove this plan.

## Verification Criteria

- In a terminal, Enter switches the selected server, the list stays open on it, and Esc closes it. Closing without a choice does not write the file.
- The next message uses the new state without `mcp reload`, in the shells and in a running interactive session.
- `:help` and the completion show the command while the experiment is on, and not while it is off.
- The complete quality check passes.

## Decisions

- **Only the user file is changed.** If a project file that is accepted has a server of the same name, that definition still wins, so the switch has no effect in this project. This is a documented limit.
- **The text is edited in place.** Writing the parsed configuration, as `mcp import` does, sorts the servers, adds `disable` to all of them and drops settings that Wissetty does not know.
- **A switch reloads the servers itself.** The comparison in `ensure_mcp_initialized` uses the project file even if it was rejected, so without `reload_mcp` a running session would miss a switch of a server that such a file also names.
- **The file is written like by `mcp import` and `mcp remove`.** The helper for an atomic replacement is meant for files with secrets and would change the rights of the file. Another way to write all configuration files is a separate change.
- **The list shows no command or URL.** The name and the state are enough to choose, and arguments can contain secrets.

## Potential Risks and Mitigations

1. **The edit damages the file**
   Mitigation: the slices come from the JSON parser and not from a text search, and the tests compare the complete text.
