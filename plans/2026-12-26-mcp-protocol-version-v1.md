# Set the MCP protocol version for each server

## Objective

Implement issue #84: an optional `protocolVersion` for each server in `.mcp.json`, for local and remote servers.

| Value | Behaviour |
| --- | --- |
| not set | `initialize` with `2025-11-25` |
| `2024-11-05`, `2025-03-26`, `2025-06-18`, `2025-11-25` | `initialize` with that version |
| `2026-07-28` | `server/discover`, without a fallback |

Today every connection offers `2026-07-28` in `initialize`, because the client info does not set a version (`crates/forge_infra/src/mcp_client.rs:79`) and rmcp 3.12.0 defaults to its latest one. That version has no `initialize` handshake.

After the change:

- Existing servers work without configuration, and nothing is probed.
- An invalid value fails only its own server, and the error lists the allowed values.
- When a server rejects the handshake, the error suggests setting `protocolVersion`.
- A configuration without the field keeps its hash, so there is no new trust question.

Out of scope: automatic detection, HTTP+SSE, sampling, roots, tasks, prompts, resources and elicitation. Timeouts, pagination, result types and custom headers with OAuth belong to issue #85.

## Status

- Done: code and rmcp 3.12.0 source read; plan written, reduced to the core of the issue (Decision 8) and approved in review round 15; tasks 1–9, the field, the handshake and the errors with their tests, the docs, and the workspace checks (`cargo insta test` with `--test-runner cargo-test`, because the installed cargo-nextest 0.9.111 crashes, also on unchanged crates).
- Next: task 11, right before the merge.
- Open questions: none.

## Implementation Plan

- [x] 1. Create a domain type for the setting in `crates/forge_domain/src/mcp.rs`, with rustdoc: unset, or the JSON value from the file. See Decision 1.
- [x] 2. Give it an accessor that returns the version to use, `2025-11-25` when unset, or a `thiserror` domain error that names the field and lists the five allowed values. Document the error in its rustdoc.
- [x] 3. Write its hash by hand, so that an unset field adds nothing. See Decision 2.
- [x] 4. Put the field last in `McpStdioServer` (`crates/forge_domain/src/mcp.rs:71`) and `McpHttpServer` (`crates/forge_domain/src/mcp.rs:96`), named `protocolVersion` in JSON and skipped when unset. Derive the same setters for both, and adapt the two constructors and the tests that build these types.
- [x] 5. Validate the version first in `create_connection` (`crates/forge_infra/src/mcp_client.rs:105`), before a process starts or a request is sent.
- [x] 6. Introduce one private handshake function that maps the version to the rmcp lifecycle and the client info, and use it at all three connection points: stdio (`crates/forge_infra/src/mcp_client.rs:132`), standard HTTP (`crates/forge_infra/src/mcp_client.rs:186`) and HTTP with a token (`crates/forge_infra/src/mcp_client.rs:231`). See Decision 3.
- [x] 7. Keep typed version errors away from the OAuth check at `crates/forge_infra/src/mcp_client.rs:149`, and attach the hint to failed handshakes. See Decision 4.
- [x] 8. Add the tests listed under Verification Criteria, each in the file of the code it covers. Connection tests use a recording HTTP server and a child process for stdio, both with a time limit.
- [x] 9. Describe the field in `docs/mcp.md` with a row in the table at `docs/mcp.md:51` and a short section on the values, which also says to remove a custom `MCP-Protocol-Version` header. Extend the MCP list at `docs/troubleshooting.md:51` with a server that rejects the version, and mention `wissetty mcp reload`.
- [x] 10. Run the tests of the changed crates, review snapshots with `cargo insta review`, then `cargo insta test --accept` and the four checks from `CONTRIBUTING.md:14`. No release build.
- [ ] 11. Before the merge, move lasting decisions to `docs/decisions/`, behaviour to `docs/mcp.md` and open work to an issue, then remove this plan in the last commit (`CONTRIBUTING.md:37`).

## Verification Criteria

Configuration:

- Each allowed value parses for a local and a remote server and is returned by the accessor. An absent field gives `2025-11-25`.
- An unknown string, `null`, a number and an object parse as part of the file. Only the accessor of that server fails, with an error that contains all five values. A second, valid server in the same file still lists its tools.
- Reading and writing a configuration keeps the value and writes no field when it is unset, because `mcp import` and `mcp remove` rewrite the whole file (`crates/forge_services/src/mcp/manager.rs:188`).
- The pinned hash at `crates/forge_domain/src/mcp.rs:428` passes without a change to its expected value. The hash differs between unset and set, and between two values.

Connection:

- Unset sends `initialize` with `2025-11-25` over stdio, standard HTTP and HTTP with a stored token. An older value sends `initialize` with exactly that version on each of them. `server/discover` never appears.
- `2026-07-28` sends `server/discover` over stdio and HTTP, then lists and calls a tool. The recorded requests carry the version in their metadata. `initialize` never appears, also when the server answers discovery with "method not found".
- An invalid value with a command that does not exist gives the version error and not a start error. For a remote server no request is recorded.
- A server that answers `initialize` with another of the older versions still connects and lists its tools.

Errors:

- A JSON-RPC error and a plain-text status 400 in answer to `initialize`, and a JSON-RPC error in answer to `server/discover`, give an error that contains the hint with the version used and the allowed values. The error from rmcp stays in the chain.
- A JSON-RPC error with code `-32022` whose message contains "unauthorized" gives the hint and does not ask for `mcp login`.
- HTTP 401 still leads to the OAuth path and has no version hint.

## Decisions

1. **The setting keeps the JSON value from the file.** `McpServerConfig` is an untagged enum (`crates/forge_domain/src/mcp.rs:20`), and the whole file is parsed at once (`crates/forge_services/src/mcp/manager.rs:32`). A strict enum would turn one bad value into "did not match any variant" for every server. The value type of `serde_json` is enough, and it already supports equality and hashing. Only an absent field means unset, so `null` is an invalid value like any other. The value is checked when the server connects, so `mcp import` accepts an invalid one, like editing the file by hand.
2. **Unset adds nothing to the hash.** Trust decisions store the value of `cache_key` (`crates/forge_domain/src/mcp.rs:303`), and a derived hash of an unset `Option` would already change it. When set, the field writes a marker byte and then the value.
3. **The version selects the lifecycle.** Versions with a handshake use the `Initialize` mode of rmcp (`src/service/client.rs:749` in its source) with the version set in the client info. `2026-07-28` uses the `Discover` mode with that version as the only preferred one, and this mode never sends `initialize`. rmcp may repeat discovery once with the same version. The `Auto` mode is not used, because it probes and can wait 10 seconds.
4. **One rule for errors.** A JSON-RPC error with code `-32022` and the rmcp error for no compatible version never lead to OAuth. Every other error goes through the existing text check, unchanged and before the hint is attached. Every failed handshake that this check does not see as an authentication error gets the hint. Its text is conditional: it names the version that was used and says to set `protocolVersion` if the server does not support it.
5. **The version in the server's answer is accepted as today.** The main agent session decided this, based on the user's requirement that old servers keep working as they do now and only the new protocol is explicit.
6. **Reconnection stays as it is.** `attempt_with_retry` covers only two transport errors of an established connection (`crates/forge_infra/src/mcp_client.rs:303`), so a rejected handshake is not retried. A new connection by Wissetty goes through `create_connection` and uses the same version.
7. **Issue #85 builds on this change.** This branch merges first. The other one then rebases on the new field and the handshake function, which is the place for a connect timeout.
8. **Kept simple on purpose.** The user asked for a simple solution without overengineering. Earlier versions of this plan had more parts, which were removed because they served rare cases:
    - rejecting unsupported versions in the server's answer, which would also have stopped servers that work today
    - error classes for single HTTP statuses and wordings
    - an own JSON type with rules for unusual input
    - rewriting a configured `MCP-Protocol-Version` header
    - a new key for stored results
9. **The login tests take a port outside the system's range.** The new tests open many local connections and start processes, and `redirect_uri_fixture` in `crates/forge_infra/src/mcp_client.rs` chose a port by opening and closing a listener. The login tests then failed in some runs with "Address already in use". The fixture now checks a port below that range without a listener.

## Potential Risks and Mitigations

1. **The project asks for trust again after the update**
   Mitigation: the pinned hash must pass unchanged.

2. **OAuth detection breaks for a server that relies on it**
   Mitigation: the existing text check stays, and only typed version errors are taken out of it.

3. **A server that never answers the handshake blocks the start**
   Mitigation: this happens today as well, and nothing is probed. Issue #85 adds the connect timeout.

4. **Known limits, accepted without extra code**
   Mitigation: the effect of each is small or the same as today.
    - A server that accepts only `2026-07-28` in `initialize` stops connecting, unless it supports discovery. The specification has no handshake in that version.
    - A server may answer an older offer with `2026-07-28`. rmcp then continues with that version, as today.
    - A custom `MCP-Protocol-Version` header is sent unchanged. One set to `2026-07-28` matches the offer today and contradicts the new default, so a strict server answers with status 400. The field replaces such a header, and the docs say to remove it.
    - A version rejection without the typed code that contains a word such as "oauth" leads to the login message, as today.
    - Wissetty ignores an OAuth metadata address that is named only in the 401 answer to the handshake, as today.
    - The hint can also appear after a network error during the handshake.
    - A repeated `protocolVersion` key or a number that `serde_json` cannot read fails the whole file, like the same mistake in other fields.
    - A stored result from before the update, also a failure, can still be shown for up to one hour. `wissetty mcp reload` clears it.

## Alternative Approaches

1. Automatic detection with `server/discover` and a fallback: needs no setting, but a server that ignores the probe delays the start by up to 10 seconds. Rejected in issue #84.
2. Always the newest version: simple, but breaks older servers, which is the current problem.
3. A strict enum for the value: less code, but one typing error disables every server in the file.
4. One global setting: shorter configuration, but servers of different ages could not be used together.
