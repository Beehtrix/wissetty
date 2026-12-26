# 0007: Slow MCP servers do not hold up a message

- **Date:** 2026-12-26
- **Status:** in force
- **Source:** [#85](https://github.com/aigent-ist/wissetty/issues/85)

## Decision

All MCP servers connect at the same time, in the background. A message waits about 2 seconds for them, and the tools of a slower server come with a later message. The 2 seconds are fixed. How long a server may take to connect is set per server with `connectTimeout`.

One-shot prompts, such as `wissetty -p` and the `:` commands of the shell plugins, wait for all servers if there is no stored tool list.

The list is stored when all servers are done, including which servers failed. [MCP](../mcp.md) describes the behaviour.

## Reasons

- One slow or dead server must not block the others.
- A one-shot prompt has no later message in which the missing tools could appear.
- Without stored failures, every one-shot prompt would wait again for a server that is down. `mcp reload` or a changed configuration tries again.

## Rejected

- **Only a limit for connecting:** smaller, but the first message could take 30 seconds.
- **Adding late tools to a running turn:** needs changes in the orchestrator.
- **A setting for the 2 seconds:** one more option without a known need.

## Consequences

- A delegated agent gets its tool list once, so it can miss a slow server.
- A reload or a changed configuration waits for servers that are still connecting.
