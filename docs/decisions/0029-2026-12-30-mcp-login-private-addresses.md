# 0029: The MCP login allows private addresses

- **Date:** 2026-12-30
- **Status:** in force
- **Source:** [#368](https://github.com/aigentist/wissetty/issues/368)

## Decision

OAuth requests for a configured MCP server may go to private addresses, always and without a setting. `mcp login` always prints the login link. It shows the command that forwards the callback port over SSH only with `--ssh`.

## Reasons

- The user has configured the server, and Wissetty already connects to it at that address. The `fetch` tool reaches the local network as well.
- On a direct connection `rmcp` still refuses link-local addresses, such as the metadata service of a cloud machine, and loopback addresses for a server that is not local.
- Over SSH, opening the browser can succeed on the remote computer without the user seeing it, so the link must not depend on an error.
- Most logins happen on the computer with the browser, where the SSH command is only noise.

## Rejected

- **An option `allowPrivateAddresses`, off by default:** every internal server would fail first.
- **Private addresses only if the server itself resolves to one:** this needs a DNS lookup of our own, whose answer can differ from the one that is used.
- **Reading a pasted callback address from the terminal:** a forwarded port or `curl` does the same.

## Consequences

- A malicious MCP server can name a private address as its authorization server, and Wissetty sends OAuth requests there. This is accepted and documented in [Security and privacy](../security-and-privacy.md).
- Behind a proxy, the proxy resolves host names and decides which addresses it reaches.
