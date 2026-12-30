# MCP commands

You can manage your [MCP servers](../mcp.md) with commands such as `:mcp` and `:mcp-login`, without leaving your shell prompt or the interactive mode. This is an [experimental feature](README.md): it is off by default and can change or be removed.

## Turn the MCP commands on or off

For one start:

```bash
WISSETTY_MCP_COMMANDS=true wissetty
```

In [ZSH](../zsh.md) and [Bash](../bash.md), for all `:` commands of the current shell:

```bash
export WISSETTY_MCP_COMMANDS=true
```

In [PowerShell](../powershell.md):

```powershell
$env:WISSETTY_MCP_COMMANDS = "true"
```

Permanently, choose **MCP commands** in the list of [`/experiments` or `:experiments`](README.md#turn-an-experiment-on-or-off), or set it in the configuration file:

```toml
mcp_commands = true
```

While the experiment is off, `:help` and the completion do not show the commands and Wissetty does not know them. A [custom command](../customization.md) of your own with such a name works as before. While the experiment is on, the built-in command takes its place.

## How it works

In the interactive mode the commands start with `/`, in the shells with `:`.

| Command | Action |
| --- | --- |
| `:mcp` | List the servers, their tools and connection errors |
| `:mcp-show [name]` | Show the settings, tools and complete error of a server |
| `:mcp-login [name]` | Sign in to a remote server with [OAuth](../mcp.md#authenticate-with-oauth) |
| `:mcp-logout [name]` | Sign out of a remote server |
| `:mcp-reload` | Read the servers and tools again and list them |
| `:mcp-edit` | Open a [file with servers](../mcp.md#user-and-project-configuration) in your editor |
| `:mcp-toggle` | Turn the servers in your own file on or off |

Without a name, `mcp-show`, `mcp-login` and `mcp-logout` open a list of servers, for login and logout only the remote ones. If you close the list, nothing happens.

`:mcp-edit` asks whether you want to edit the servers of the project or your own. A missing file is created, an existing one is never overwritten. After you close the editor, the servers are loaded and listed, so Wissetty asks again about a project file that you have changed. `WISSETTY_EDITOR` sets the [editor](../configuration.md).

`:mcp-toggle` lists the servers in your own `.mcp.json`, each with `[on]` or `[off]`. Enter switches the selected server, and the list stays open until you close it with Esc. Your next message uses the new state, `:mcp-reload` is not needed. Only [`disable`](../mcp.md#connect-local-and-remote-servers) of this server changes in the file. If you have no servers of your own, the command says so. Without a terminal it prints the list and changes nothing.

The experiment also turns on three commands of the program: `wissetty mcp edit` does the same as `:mcp-edit`, `wissetty mcp toggle` the same as `:mcp-toggle`, and `wissetty select mcp [--remote] [--query <text>]` opens the list of servers and prints the chosen name. With `--remote` it shows only remote servers.

## Examples

Find a server whose name contains `track` and show its settings and its complete error:

```text
:mcp-show track
```

Sign in to a remote server that you choose from the list:

```text
:mcp-login
```

In the interactive mode, show the server `tracker` without a list:

```text
/mcp-show tracker
```

## Limits

- For `mcp-show`, `mcp-login` and `mcp-logout`, the list always opens in the shells, and the text after the command is only the search term. In the interactive mode the text is the name of the server.
- The list of these three commands also contains the servers of a project file that you have not accepted. If you choose one for a login or logout and do not accept the file, the command continues as if you had typed the name for [`wissetty mcp login` or `wissetty mcp logout`](../mcp.md#authenticate-with-oauth): it looks for the name among your own servers, and a logout with the name `all` can sign out of all servers.
- `:mcp-toggle` does not show or change the servers of a project file. If a project file that you have accepted has a server with the same name, that one is used, so switching your own has no effect in this project.
- `:mcp-toggle` takes no name and switches whole servers, not single tools.
- The values of environment variables and headers are hidden in the list and in the output of these commands, but not in the question whether you trust a project file.
- There are no commands to import or to remove servers. Use [`wissetty mcp`](../mcp.md#inspect-reload-and-remove-servers) or edit the file.

## Background

[Issue #363](https://github.com/aigentist/wissetty/issues/363) and [issue #364](https://github.com/aigentist/wissetty/issues/364).
