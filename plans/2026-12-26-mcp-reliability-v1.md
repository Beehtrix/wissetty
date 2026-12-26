# MCP reliability

## Objective

Make MCP servers that are slow, large or unusual work without blocking the others, as agreed in issue #85. The plan covers its seven items and the per-server `timeout`, which is documented (`docs/mcp.md`) but not read by any code (`timeout` in `crates/forge_domain/src/mcp.rs`). Other behaviour stays as it is.

## Status

- Done: steps 1 to 9 and the docs of step 10. The branch is based on the merge of #84 (683bbc5e); references name functions, because lines move with every step.
- Review: Codex gave no GO. The three findings of its last round are worked in but not reviewed again; the user accepted the plan like this, because the rounds only found ever smaller details.
- Next: before the merge, remove this plan (rest of step 10).
- Open questions: none.

## Implementation Plan

- [x] 1. Read all pages of `tools/list` in `list` of `crates/forge_infra/src/mcp_client.rs` with `list_all_tools` of `rmcp`. It stops with an error after 64 pages, and the server is then reported as failed.
- [x] 2. Limit connecting to 30 s by default, with an optional `connectTimeout` in seconds per server (`McpConnectTimeout` in `crates/forge_domain/src/mcp.rs`); 0 means the default. The limit covers everything needed to connect and read the tool list in `crates/forge_infra/src/mcp_client.rs`, including OAuth metadata and retries, and its error names the field. A reconnect during a tool call has the same limit. An unset field must not change the configuration hash (`McpConfig::cache_key`), because stored trust decisions depend on it. The token refresh (`stored_access_token`) runs in its own task, so the limit does not stop it, because that could lose the login.
- [x] 3. Do not wait for slow servers in `crates/forge_services/src/mcp/service.rs`. Under the existing `init_lock`, `update_mcp` clears the maps, remembers the hash and starts one background task that connects all servers at the same time and puts the tools or the failure of each one into the existing maps when it is done. It also records which servers are done, so that a server without tools does not look like one that is still connecting. A chat request (`ToolRegistry::list`) waits for all servers, but at most until 2 s after connecting started, and uses the tools that are ready; the others appear with the next user message. The overviews (`ToolRegistry::tools_overview`) wait for all servers, so the list method gets a parameter for the wait. A one-shot prompt has no next message in its process, so `on_chat` (`crates/forge_main/src/ui.rs`), which every chat passes, first loads the overview if the program was started with a prompt, piped input, `--event` or a subcommand such as `cmd execute`. No wait holds `init_lock`. The background task writes the stored list after all servers are done, with failures as today, under a new key so that older lists are not used. It keeps a list that is already stored, as today, so a server that is down for a moment does not lose its tools. A changed configuration or `refresh_cache` waits for the end of the running task before it clears the maps, as today; it never cancels the task. The check in `crates/forge_app/src/mcp_executor.rs` uses the same list as the chat, so an unknown name fails at once. If the called tool comes from a stored list and is not connected yet, the call in `execute_mcp` waits only for its own server, and fails as soon as that server has failed or does not offer the tool. The call must not hold the lock of the tool map, because later servers write to it.
- [x] 4. Pass every kind of result on in `tool_output` of `crates/forge_infra/src/mcp_client.rs`: a text resource as its text with its address, a binary resource as a note, a resource link as text with name and address, audio as a note with type and size. Join all texts of a result into one and put it before the images, because Anthropic (`crates/forge_app/src/dto/anthropic/request.rs`) and Bedrock (`crates/forge_repo/src/provider/bedrock.rs`) send only the first text. Images can become text markers before the request, so they must not come first.
- [x] 5. Use the JSON of `structuredContent` as text when `content` is empty, in the same place. If both are missing, return a short note, because Bedrock rejects a result without text.
- [x] 6. Send the custom headers in the OAuth connection too (`connect_with_token`). The OAuth token stays the only `Authorization` header, as today, so a configured one is left out there. Also leave out the names that `rmcp` reserves (`Accept`, `Mcp-Session-Id`, `Last-Event-Id`), because `rmcp` would reject the connection.
- [x] 7. Shorten long results and errors (`isError` and JSON-RPC) in `execute_mcp` (`crates/forge_services/src/mcp/service.rs`). A text above `max_fetch_chars` keeps its beginning and gets a note with the path of a file with the full text, written with the existing `write_temp` (`FileWriterInfra`). The note suggests the shell for very long lines, because the read tool cuts them. If the file cannot be written, the full text is returned with a short note. The error status always stays.
- [x] 8. Apply the per-server `timeout` to tool calls with `mcp_call_limit` (`crates/forge_app/src/tool_registry.rs`), instead of `tool_timeout_secs` if it is set and not 0. The stored list has no timeouts, so the check of step 3 returns the name of the server, and the limit is read from the trusted configuration. The permission check stays before the time limit. The error states seconds instead of minutes (`Error::CallTimeout`).
- [x] 9. Add tests next to the changed code: several pages and an endless cursor; a hash unchanged by the update; a server that never answers; a fast and a slow server with late tools in the next list; a reload while connecting; a call to a server that is still connecting; nothing stored while a server is still connecting; a one-shot prompt and `cmd execute` with a slow server; each kind of result in the request built for Anthropic, and as the text that Bedrock sends; headers with a token; a long result, a long error and an image; a call limit per server, also with a stored list.
- [ ] 10. Update `docs/mcp.md` for all points that users can see or configure, `docs/configuration.md` for `max_fetch_chars`, and `docs/security-and-privacy.md` for the saved results. Before merging, remove this plan as `CONTRIBUTING.md` requires.

## Verification Criteria

- `cargo insta test --accept --workspace --all-features` and the check, Clippy and format commands in `CONTRIBUTING.md` pass.
- With one server that never answers, a chat starts after about 2 s with the tools of the others, and the server is reported as failed after its connect limit.
- A server that needs 5 s offers its tools with the next message.
- Existing `.mcp.json` files keep their trust decision.
- An OAuth connection sends the custom headers and one `Authorization` header.
- A long result is shortened, and the named file contains the full text.

## Decisions

- The 2 s are fixed and not a setting. One-shot prompts, which the zsh plugin uses too, wait for all servers if there is no stored list, each up to its connect limit. The user decided this; #85 states it.
- Failures are stored with the list as today; otherwise every one-shot prompt would wait again for a server that is down. A changed `connectTimeout` or `mcp reload` tries again.
- `max_fetch_chars` is reused, which already limits text from outside.
- Known limits: a tool call can be repeated after a lost connection; of two equal tool names the last one wins; a reload or a changed configuration waits for servers that are still connecting; waiting for a connection counts towards the call limit, as today.
- Known limit: a delegated agent gets its tool list once, so it can miss a slow server.
- Known limit: the end of the process can interrupt an OAuth token refresh, and a second connection during a running one can start another.
- Known limit: saving a long result counts towards the call limit.

## Potential Risks and Mitigations

1. **A server needs more than 30 s, for example for a first download**
   Mitigation: the error names `connectTimeout`, and changing it tries again.
2. **A configured `timeout` that was ignored until now is too low**
   Mitigation: the error names the limit, and the pull request mentions the change.

## Alternative Approaches

1. Only a connect limit: smaller, but a first message could take 30 s.
2. Add late tools to a running turn: needs changes in the orchestrator.
