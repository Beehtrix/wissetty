# MCP servers

The [Model Context Protocol](https://modelcontextprotocol.io/) (MCP) connects the agent to external tools, for example a browser, a database, an issue tracker or your own API. The tools of a server appear next to the [built-in tools](tools.md), and the agent uses them when they fit the task.

## User and project configuration

| Scope | File | Used |
| --- | --- | --- |
| `user` | `.mcp.json` in the [data directory](configuration.md#find-your-configuration), usually `~/.wissetty/.mcp.json` | in all projects |
| `local` | `.mcp.json` in the current directory | in this project, after you [trust](#trust-a-project-server) it |

Both files are combined. If a server has the same name in both, the project's definition is used once you have accepted the file.

To edit a file, use `wissetty mcp edit`, or [`:mcp-edit` or `/mcp-edit`](#commands-in-the-shell-and-the-interactive-mode). It asks whether you want to edit the servers of the project or your own and opens the file in your editor. A missing file is created, an existing one is never overwritten. After you close the editor, the servers are loaded and listed, so Wissetty asks again about a project file that you have changed.

You can also import JSON with a command. The default scope is `local`:

```bash
wissetty mcp import '{"mcpServers":{"playwright":{"command":"npx","args":["@playwright/mcp@latest"]}}}'
wissetty mcp import --scope user '{"mcpServers":{"docs":{"url":"https://mcp.example.com/mcp"}}}'
```

## Trust a project server

A project's `.mcp.json` can start programs on your machine, so Wissetty asks before it uses the file. The question appears when the interactive mode starts, or when Wissetty first needs the servers.

Below the question you see the settings of every server in the file, such as its command, arguments, environment variables, URL and headers, and whether the file is new or has changed since you accepted it. Scroll a long text with Shift+Up and Shift+Down or the mouse wheel. Control and invisible characters appear as codes such as `\u001b` or `\u{202e}`.

- **Accept:** the servers in the file are used. A project server replaces your own server of the same name.
- **Reject:** nothing in the file is used. Your own servers stay as they are, also when the file uses one of their names.

Wissetty remembers both answers in `.mcp_trust.json` in the data directory and asks again when the file changes. If you close the question without an answer, or there is no terminal, for example in a script, the file is not used this time, and Wissetty asks at the next start. To use a project server in a script, accept the file once in a terminal. To change an answer, delete the entry from `.mcp_trust.json`. Your user configuration is always trusted.

## Connect local and remote servers

```json
{
  "mcpServers": {
    "database": {
      "command": "npx",
      "args": ["-y", "my-database-server"],
      "env": { "DATABASE_URL": "postgres://localhost/dev" },
      "timeout": 60
    },
    "tracker": {
      "url": "https://mcp.example.com/mcp",
      "headers": { "Authorization": "Bearer {{env.TRACKER_TOKEN}}" }
    }
  }
}
```

A server with `command` is a program that Wissetty starts. A server with `url` is reached over HTTP; Wissetty detects whether it uses streamable HTTP or SSE.

| Field | For | Meaning |
| --- | --- | --- |
| `command`, `args` | local | Program and arguments |
| `env` | local | Environment variables for the program |
| `url` | remote | Address of the server. `serverUrl` is accepted too. |
| `headers` | remote | HTTP headers |
| `oauth` | remote | [OAuth settings](#authenticate-with-oauth) |
| `timeout` | both | Time limit for a call in seconds, default `tool_timeout_secs` (300). `0` means the default. |
| `connectTimeout` | both | Time limit in seconds for connecting and reading the tools, default 30. `0` means the default. |
| `disable` | both | `true` turns the server off |
| `protocolVersion` | both | [MCP protocol version](#set-the-protocol-version), default `2025-11-25` |

Write `{{env.NAME}}` in `headers`, or in the `clientId` and `clientSecret` of `oauth`, to insert an environment variable. This keeps tokens out of the file. It does not work in the other fields. If the variable is not set, the text is sent unchanged.

## Set the protocol version

Most servers need no `protocolVersion`. Set it if a server does not support the default:

```json
{
  "mcpServers": {
    "tracker": {
      "url": "https://mcp.example.com/mcp",
      "protocolVersion": "2026-07-28"
    }
  }
}
```

| Value | How Wissetty connects |
| --- | --- |
| `2024-11-05`, `2025-03-26`, `2025-06-18`, `2025-11-25` | Offers this version in the `initialize` handshake. The server may choose another one. |
| `2026-07-28` | Uses `server/discover`. The server must support this version, there is no fallback. |

Wissetty does not try other versions by itself. An invalid value stops only its own server, and the error lists the allowed values. If `headers` contains `MCP-Protocol-Version`, remove it and use this field instead.

## Authenticate with OAuth

If a remote server asks for a login, it is reported as failed until you sign in. Only `mcp login`, `:mcp-login` and `/mcp-login` open your browser:

```bash
wissetty mcp login tracker
wissetty mcp logout tracker
wissetty mcp logout all
```

The command also prints the login link, in case the browser does not open.

After you sign in, the browser returns to port 8765, or the port of your `redirectUri`, on its own computer, but Wissetty waits on the computer where it runs. If you work over SSH, forward the port before you open the link. `wissetty mcp login tracker --ssh` shows the command with the right port. Run it in a second terminal on the computer with the browser. For the default port it is:

```bash
ssh -N -L 8765:127.0.0.1:8765 user@host
```

Without forwarding, the browser shows an error page after the login. Copy its complete address and run `curl '<address>'` on the remote computer while `mcp login` still waits, at most 5 minutes.

Most servers need no settings. For a server that requires a registered client, use an `oauth` object:

```json
{
  "mcpServers": {
    "tracker": {
      "url": "https://mcp.example.com/mcp",
      "oauth": {
        "clientId": "{{env.TRACKER_CLIENT_ID}}",
        "clientSecret": "{{env.TRACKER_CLIENT_SECRET}}",
        "scopes": ["read", "write"]
      }
    }
  }
}
```

| Field | Meaning |
| --- | --- |
| `clientId`, `clientSecret` | Registered client. A secret needs an ID. |
| `scopes` | Permissions to request |
| `authUrl`, `tokenUrl` | Addresses, if the server does not announce them |
| `redirectUri` | Local callback address, default `http://127.0.0.1:8765/callback`. It must start with `http://` and name `localhost` or a loopback IP address. For a registered client, use the address exactly as it is registered: a provider can treat `localhost` and `127.0.0.1` as different, as Microsoft Entra ID does. |

The `headers` of the server are sent with OAuth too, except `Authorization`, because the token of the login takes its place.

The server and its authorization server may have private addresses, as in a company network. On a direct connection, Wissetty sends no OAuth requests to addresses of your own machine or to link-local addresses such as `169.254.169.254`, unless the URL of the server itself names such an address. A proxy decides for itself which addresses it reaches.

Set `"oauth": false` to turn OAuth off for a server. `"oauth": true` is the same as leaving the field out: Wissetty detects whether the server needs a login. Tokens are saved in `.mcp-credentials.json` in the data directory.

## Slow servers

All servers connect at the same time, in the background. A message waits at most about 2 seconds for them. The tools of a slower server are available with a later message, as soon as it is connected.

Prompts without a next message, such as `wissetty -p`, piped input, `cmd execute` and `:` commands in the shell, wait until every server is connected or has reached its `connectTimeout`. This is needed only while there is no [stored tool list](#inspect-reload-and-remove-servers).

## What the agent gets from a tool

- **Text** and the text of resources are passed on. A link to a resource is passed on as its name and address.
- **Images** are passed on as images, after the text. A model that does not support images gets a short note instead.
- **Audio** and binary resources are replaced by a short note with their type and size.
- **Structured data** is passed on as JSON if the result has no other content.
- **Long texts** and errors are cut after [`max_fetch_chars`](configuration.md) characters. The full text is saved to a file in the system's temporary directory, and the agent gets its path.

## Inspect, reload, and remove servers

```bash
wissetty mcp list                          # servers and their tools
wissetty mcp show <name>                   # settings, tools and complete error of one server
wissetty mcp reload                        # read the servers and tools again
wissetty mcp remove <name>                 # from the project file
wissetty mcp remove --scope user <name>    # from the user file
```

`mcp remove` changes only the file of the chosen scope. If the server is not in that file, the command fails and changes nothing. The error names the scope and says when the server is in the other file.

`mcp list` needs a default model. Tool lists are stored when all servers are done, including which servers failed. Run `mcp reload` after a server has got new tools or works again.

`mcp show`, `mcp login` and `mcp logout` match the server name ignoring case, so the name `mcp list` shows also works as its argument. `mcp remove` needs the name exactly as written, because it edits a single file only. When a name matches no server, the error lists the configured names.

### Commands in the shell and the interactive mode

In the interactive mode the commands start with `/`, in [ZSH](zsh.md), [Bash](bash.md) and [PowerShell](powershell.md) with `:`.

| Command | Action |
| --- | --- |
| `:mcp` | List the servers, their tools and connection errors |
| `:mcp-show [name]` | Show the settings, tools and complete error of a server |
| `:mcp-login [name]` | Sign in to a remote server with [OAuth](#authenticate-with-oauth) |
| `:mcp-logout [name]` | Sign out of a remote server |
| `:mcp-reload` | Read the servers and tools again and list them |
| `:mcp-edit` | Open a [file with servers](#user-and-project-configuration) in your editor |

Without a name, `mcp-show`, `mcp-login` and `mcp-logout` open a list of servers, for login and logout only the remote ones. If you close the list, nothing happens. In the shells the list always opens, and the text after the command is the search term: `:mcp-show track` opens it with the search `track`. In the interactive mode `/mcp-show tracker` acts on the server with this name.

The list also contains the servers of a project file that you have not accepted. The values of environment variables and headers are hidden in the list and in the output of these commands.

The agents `wissetty` and `muse` can use all MCP tools. For your own agent add `mcp_*` to its [`tools`](customization.md#define-an-agent). To give an agent only some of them, see [Limit the MCP tools](customization.md#limit-the-mcp-tools).

In [restricted mode](security-and-privacy.md#restricted-mode-and-permission-rules) calls to MCP tools are checked against the `mcp` rules in `permissions.yaml`. The rules see the name of a tool, not what it does. Connect only servers you trust. What a server returns becomes part of the conversation and is sent to your model provider.

If a server does not start, see [Troubleshooting](troubleshooting.md#shell-and-mcp-diagnostics).
