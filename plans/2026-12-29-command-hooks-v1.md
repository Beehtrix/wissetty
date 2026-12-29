# Command hooks, version 1

## Objective

Users can run their own commands when the agent calls a tool, gets a prompt or wants to stop (issue #253). A command can block the action or give the model more context. The first version has the events `PreToolUse`, `PostToolUse`, `UserPromptSubmit` and `Stop`; a later event is one more enum variant and one more call.

## Out of Scope

- `ask`, changing the input or output of a tool, asynchronous and parallel hooks, and hook types other than `command`: not needed for the first events. A hook that uses them is skipped or counts as failed, always with a warning.
- Reading a changed `hooks.json` during a session: a restart is needed, so an agent cannot switch on a hook by editing the file.
- Other shells: the command runs in the same shell as the `shell` tool, also on Windows.

## Status

- Done: all tasks; checks pass and the hooks were tried in the app with a local stand-in model
- Next: pull request with `Closes #253`, then remove this plan (its decisions are in `docs/decisions/0021`)
- Open questions: none

## Implementation Plan

- [x] 1. Add `crates/forge_domain/src/command_hook.rs`: configuration with matchers, the input written to stdin, and the outcome read from exit code and output. Add the paths of the two files and the trust store to `crates/forge_domain/src/env.rs`. Unit tests cover matchers, skipped entries and every kind of output.
- [x] 2. Add `CommandInfra::execute_command_with_input` in `crates/forge_infra/src/executor.rs`: same shell and output limit as `shell`, but no lock, colours or terminal. A guard kills the whole process tree when the time is over or the call is dropped. Tests cover stdin, a hook that does not read it, the timeout, and a child process after a timeout and after a drop.
- [x] 3. Move the trust question out of `crates/forge_services/src/mcp/manager.rs` into a shared gate and use it for the project's `hooks.json` with a store of its own. The hash and the question cover the raw file. The MCP tests stay unchanged and prove that nothing changed there.
- [x] 4. Add `CommandHookService` in `crates/forge_app/src/services.rs` and its implementation in `crates/forge_services/src/command_hook.rs`, plus the setting `disable_hooks`, which a `.env` file cannot set. Tests cover the order of the files, trust, the setting and the first block.
- [x] 5. Call the tool events in `ToolRegistry::call` in `crates/forge_app/src/tool_registry.rs`, which also covers subagents, MCP and `task`. The post event runs only when the tool really ran without an error; its text is added to the end of the first text of the result. A blocked `followup` does not end the turn. Tests cover the applied outcome and the blocked `followup`.
- [x] 6. Call the prompt event at the start of `ForgeApp::chat`. A block is an error and saves nothing. Calls from `AgentExecutor` are marked and skipped. Tests cover the prompt text and the added context.
- [x] 7. Call the stop event in `crates/forge_app/src/orch.rs` after the internal `End` hook. A block adds a message and the loop goes on, at most 8 times per turn. Tests cover the loop, its limit and the request limit.
- [x] 8. Update `docs/customization.md`, `docs/configuration.md`, `docs/security-and-privacy.md` and the configuration schema, and add a decision record. Run the full quality check and try a blocked `shell`, also in a subagent, and the stop loop in the app.

## Verification Criteria

- A `PreToolUse` hook with exit code 2 stops a `shell` call of the main agent and of a subagent, and the model gets the reason.
- A project `hooks.json` that was not accepted never runs; an accepted one also runs without a terminal.
- A `Stop` hook that always blocks ends after 8 continuations with a warning.
- Without a `hooks.json` nothing changes, and the full quality check passes.

## Decisions

- The files use the format of Claude Code, so existing hooks can be copied; the tool names are those of Wissetty, with aliases for `Bash`, `Edit` and `Write`.
- The internal `Hook` stays unchanged. Its tool events leave out `task`, and it cannot block a call.
- Text of a hook goes into the first value of a tool result that has text, also the answer of a subagent, because the Anthropic adapter sends only that one. A post hook cannot undo a call, so its block only adds the reason.
- `allow` never skips a permission rule.
- A subagent turn is recognised by its caller. The stored `initiator` is not used, because a user can open the conversation of a subagent.

## Potential Risks and Mitigations

1. **A protective hook fails and the action goes on**
   Mitigation: every failure shows a warning, and `onFailure: "block"` turns it into a block.
2. **A project runs commands without the user's knowledge**
   Mitigation: the trust question shows the whole file and says that it does not cover the scripts which the file runs.

## Alternative Approaches

1. Extend the internal `Hook` with blocking results: changes every handler and still does not see `task`.
2. Run the stop event as an `End` handler: the handler does not know whether the answer is complete or a limit is reached.
