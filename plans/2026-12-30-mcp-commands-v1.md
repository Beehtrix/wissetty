# Manage MCP servers with `:` commands

## Objective

Issue #363: the six commands `mcp`, `mcp-show`, `mcp-login`, `mcp-logout`, `mcp-reload` and `mcp-edit` work with `:` in the plugins for ZSH, Bash and PowerShell and with `/` in the interactive mode. Without a name, show, login and logout open a list of servers. In the plugins the text after the command is the search term. `wissetty mcp edit` is new; the other `wissetty mcp` commands stay as they are, except that `mcp show` prints more settings.

## Status

- Done: analysis of the issue and the code; Codex approved the plan in round 3.
- All tasks are done; the plugin tests also ran with a real PowerShell. A real OAuth login was not tried.
- Next: the user tries the commands, then a pull request.
- Open questions: none.

## Implementation Plan

- [x] 1. Add the picker `select mcp [--remote] [--query <text>]` to `SelectCommand` (`crates/forge_main/src/cli.rs:231`) and to its handling in `crates/forge_main/src/ui.rs:1050`. One function in `ui.rs` builds the rows from `read_mcp_config(None)`, the same read that `mcp show` uses, and is shared with the interactive mode. It connects to no server and asks nothing. `--remote` keeps only servers with a URL. The raw value of a row is the exact name; the visible text is the name with its command or URL from `format_mcp_server`, with control characters escaped. The handling skips `init_state` like `File`. Without a matching server it says so on stderr, because the plugins capture stdout. Tests in `ui.rs`: rows for all and for remote servers, a name with spaces, hidden environment values. Test in `cli.rs`: parsing. Test in `tests/network.rs`: the message is on stderr and stdout is empty.
- [x] 2. Add `mcp edit` to `McpCommand` (`cli.rs:529`), modelled on `on_hooks_edit` (`ui.rs:1923`). Reuse its choice type under a neutral name. The choices are the project and the user `.mcp.json`, or one if both paths are equal. A missing file is created with an empty `mcpServers` object by a call that fails if the file exists, so nothing is overwritten. After the editor the servers are listed with `on_show_mcp_servers`; this loads the servers, so a changed project file is asked about again. Tests in `ui.rs`: a missing file is created and parses as `McpConfig`; an existing file keeps its content.
- [x] 3. Add the six commands to `AppCommand` and `name()` in `crates/forge_main/src/model.rs` and to `on_command` in `ui.rs`. Show, login and logout take the rest of the line as an optional name, its words joined with a space as in `ConversationRename`. With a name they act on that server, without one they open the list of task 1, for login and logout with remote servers only, and closing it does nothing. Move the bodies of `McpCommand::Show` and `McpCommand::Reload` (`ui.rs:914`) into functions, so that CLI and interactive mode share them. Show prints the block that `on_show_mcp_servers` prints for a server (type, command or URL, headers with hidden values, status, tools) and then the complete error. `/mcp-reload` lists the servers after the reload, because the reload only clears the stored tools. Tests in `model.rs`: parsing without a name, with one and with a name of two words. Test in `ui.rs`: the block hides the values.
- [x] 4. Add the actions in a new file `mcp` under `shell-plugin/{zsh,bash,powershell}/lib/actions` and the entries in the three dispatchers. Show, login and logout pick a server with `select mcp` through the existing picker helper (`_forge_select_with_query`, `_wissetty_select_with_query`, `_wissetty_select`), which returns the name, then call `mcp show|login|logout -- <name>`; an empty choice ends the action. Login and logout pass `--remote` to the picker. `:mcp-reload` calls `mcp reload` and then `mcp list`. All calls of `mcp` use the interactive helper in ZSH and Bash (`_forge_exec_interactive`, `_wissetty_exec_interactive`), so that the question about a project file can be answered. PowerShell needs no such helper. The tests in `crates/forge_main/src/shell/mod.rs:87-185` compare the commands of all shells and the help. Accept the two plugin snapshots. Tests in `crates/forge_main/tests/bash/plugin.rs` and `crates/forge_main/tests/powershell/plugin.rs`: a picked name with a space reaches the program as one argument, an empty choice runs nothing.
- [x] 5. Update `docs/mcp.md`, `docs/cli.md` (`mcp edit`, `select mcp`), `docs/usage.md`, `docs/zsh.md`, `docs/bash.md` and `docs/powershell.md`. The Bash and PowerShell pages link to the command table of the ZSH page, so they get one line about the MCP commands with a link instead of a second table.
- [x] 6. Run all checks, then try the commands by hand with `scripts/dev.sh --data` and a temporary directory in the three shells and the interactive mode, with a local test server. Hand over to the user for a trial before a pull request.

## Verification Criteria

- All six commands work in ZSH, Bash, PowerShell and the interactive mode, and `:help` and the completion show them.
- Closing a list or the choice of a file changes nothing.
- Without servers, or without remote ones for login and logout, the command says so.
- A new or changed project `.mcp.json` leads to the question, and it can be answered, after `:mcp`, `:mcp-show`, `:mcp-reload` and `:mcp-edit`.
- The settings shown in the list, `:mcp` and `:mcp-show` hide the values of environment variables and headers.
- `:mcp-edit` leaves an existing file as it is.
- The existing tests for `wissetty mcp` pass unchanged.

## Potential Risks and Mitigations

1. **Other branches change the login and logout handlers in `ui.rs`**
   Mitigation: this change only calls these handlers and does not edit them. It is merged after the open changes to them and takes over their behaviour.
2. **ZSH owns the terminal while a command runs, so a question could hang or stay invisible**
   Mitigation: every call goes through the interactive helper, and task 6 tries the question in each shell.

## Out of Scope

- Commands to turn servers on or off, to import or to remove them, and MCP prompts as `:` commands.
- Known limit: the list also shows servers of a project file that is not accepted. The command that follows treats them as `wissetty mcp show`, `login` and `logout` do.
- Known limit, as in `mcp list` today: if a rejected project file and the user file have a server of the same name, the output shows the settings of the project with the tools of the user's server.
- Known limit, as in `mcp list` today: an error is printed completely, also when the server repeats a value from the request in it.
- Known limit: a server name with a line break at its end cannot be picked in a shell.

## Decisions

- The list asks nothing about trust and reads the same data as `mcp show`. A question inside the picker would run in a process whose output the shell captures, and would come a second time in the command that follows.
- The question about a project file keeps showing the full definition, because the user decides about exactly this content. The hidden values concern the output of `:mcp` and `:mcp-show`.
- The server list asks about the project file before it starts its spinner, which otherwise covers the question. `mcp list` had this problem before. Without servers the list says so on stderr.
- `/mcp-logout all` means the same as `mcp logout all`.
- `mcp show`, `login` and `logout` keep their required name on the command line. A list there would change what scripts get today.
