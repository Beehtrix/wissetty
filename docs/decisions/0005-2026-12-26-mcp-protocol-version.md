# 0005: The new MCP protocol is set explicitly

- **Date:** 2026-12-26
- **Status:** in force
- **Source:** [#102](https://github.com/aigent-ist/wissetty/pull/102), [#103](https://github.com/aigent-ist/wissetty/pull/103)

## Decision

Wissetty connects to an MCP server with `initialize` and version `2025-11-25`, and accepts another version in the answer. Version `2026-07-28`, which starts with `server/discover`, is used only when `protocolVersion` of that server says so. There is no fallback between the two. [MCP](../mcp.md) describes the setting.

An invalid value fails only its own server.

## Reasons

- Existing servers keep working without configuration.
- Nothing is probed, so no server delays the start for that reason.
- All servers are read from one file. If a wrong value made the file invalid, one typing error would disable every server. The value is therefore kept as written and checked when the server connects.
- Trust decisions depend on a hash of the configuration. A field that is not set adds nothing to it, so an update does not ask for trust again.

## Rejected

- **Automatic detection:** a server that ignores the probe can delay the start by up to 10 seconds.
- **Always the newest version:** it breaks older servers.
- **One setting for all servers:** servers of different ages could not be used together.
