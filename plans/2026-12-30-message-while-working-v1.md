# Send a Message While the Agent Works

## Objective

Source: [#299](https://github.com/aigentist/wissetty/issues/299). With the experimental setting `message_while_working = true`, the user can write to the agent during a turn, on Linux and macOS. `:` opens an input line in a `:` prompt, any printable character in the interactive mode. The model gets the message with its next request, after all tool results. With the setting off, nothing changes.

## Out of Scope

As in the issue; no change in `shell-plugin/`.

## Status

- Done: analysis, prototype, all tasks. The listener opens `/dev/tty` itself with `O_NONBLOCK`, so a read can never block.
- Next: the user tests the feature. Then the pull request, with a decision record and without this plan.

## Implementation Plan

- [x] 1. Add the setting `message_while_working: bool` next to `ask_user`: `crates/forge_config/src/config.rs:319`, `crates/forge_config/.wissetty.toml:29`, `wissetty.schema.json:7`. Test: the variable turns it on, like `crates/forge_config/src/reader.rs:502`.
- [x] 2. Add `MessageQueue` to `forge_domain`: pending texts, "input is open" and "closed" behind one lock. Opening the input and closing the queue exclude each other: the key is read under the lock and only while the queue is not closed, so an unread `:` stays for the shell. The turn closes the queue only if nothing is pending and no input is open; otherwise it waits for the input. `ChatRequest` (`crates/forge_domain/src/chat_request.rs`) carries the queue as an optional field that is not serialized. Only the UI sets it, so subagents have none. Tests: closing with a pending text and with an open input, no opening after closing.
- [x] 3. Add a method to `AgentService` (`crates/forge_app/src/agent.rs:39`) that adds one message to a conversation: `submit_prompt` (`crates/forge_app/src/command_hooks.rs:190`) with the `UserPromptSubmit` hooks, then the rendered message, hook context and attachments of `UserPromptGenerator` (`crates/forge_app/src/user_prompt.rs:37`), without the reminder of todos and the terminal output. Test: a message with an attachment and the text of a hook is added, and earlier context stays.
- [x] 4. Deliver in `crates/forge_app/src/orch.rs:326`, after the `Request` hooks and thus after compaction. For each text: add it, save the conversation, remove it from the queue, report it as delivered. If a hook blocks it, show the reason, remove it and go on. Metrics of attachments go into the tool context, which overwrites those of the conversation (line 487). Every tool call waits for an open input after its `PreToolUse` hooks, directly before it runs (`crates/forge_app/src/command_hooks.rs:122`); `ToolCallContext` carries the queue there. Tests: the message follows all tool results, two messages keep their order, compaction in the same step keeps it, no tool starts while the input is open.
- [x] 5. Continue a turn that is about to finish. If the answer is complete, `request_count` is below `max_requests_per_turn`, and no interruption or cancelled question ends the turn, wait for an open input before the `End` and `Stop` hooks (`crates/forge_app/src/orch.rs:493`); then deliver as in task 4. If a text was added, skip these hooks and continue; if hooks blocked all, end as usual. Where the loop would end, repeat this until a text is added or the queue closes. Every other end closes it at once. Tests: a message during the last answer leads to another request, one that arrives during the hooks too, a blocked one does not, and with `max_requests_per_turn = 1` the turn ends and the text stays in the queue.
- [x] 6. Let one side at a time use the terminal: a small process-wide object in `forge_select`. Commands (`crates/forge_infra/src/executor.rs:131`) and prompts (`crates/forge_infra/src/inquire.rs:31`) register as users and wait until the listener has let go. The listener takes the terminal only when there is no user, and lets go at the next tick when one waits, except while its input line is open. Tests: each side waits for the other, users do not block each other.
- [x] 7. Add the listener to `forge_main`, for Unix only. It is polled next to the stream. While it has the terminal, `ICANON` and `ECHO` are off, `ISIG` stays on, and a read returns at once. It acts only if the three standard streams are terminals and `wissetty` is in the foreground, and sets the mode again after `Ctrl+Z` and `fg`. Other keys and escape sequences are dropped. Dropping it restores the mode. Tests in a pseudo-terminal: the opening keys of both modes, a character of several bytes, dropped arrow keys, the restored mode.
- [x] 8. Connect it in `stream_chat` (`crates/forge_main/src/ui.rs:4297`). The key opens the existing input (`crates/forge_select/src/input.rs:89`) in `spawn_blocking`, with the typed character as initial text, separate from the default answer, and a line that says that the agent waits, `Enter` sends and `Ctrl+C` closes. Meanwhile the spinner pauses and the UI reads the stream into a buffer, because the channel holds one event. It handles the buffer, also an error or the end of the turn, only after the input is closed, so the shell never gets the rest of a line. `Enter` queues the text and prints `Queued`; the delivery prints `Delivered`. One rule for both modes: empty or only `:` does nothing, a text after a leading `: ` is always a message, as in the plugins, and any other text that starts with `:`, `/` or `!` opens the input again with a hint that commands do not run now. With the setting on and in a terminal (the check of task 7), the normal prompt of the interactive mode also takes `: text` as a message (`crates/forge_main/src/input.rs:39`). The listener is dropped before the question after a limit (line 4564). Texts that were not delivered are printed at the end of the turn and after `Ctrl+C` (`crates/forge_main/src/ui.rs:609`, line 630). Test: the parse rule.
- [x] 9. Test the debug binary in `crates/forge_main/tests/message_while_working.rs` with tmux and the scripted provider, as in `crates/forge_main/tests/terminal_output.rs`: ZSH, Bash and interactive mode; a message during a command that reads the terminal; a message during the last answer; a line typed at the end of the turn and one during a provider error, which must not run as shell commands; `Ctrl+C` in the input and outside; the setting off. Each checks the terminal mode at the end.
- [x] 10. Document it: new page `docs/experimental/messages.md`, a row in `docs/experimental/README.md`, `docs/configuration.md`, `docs/zsh.md`, `docs/bash.md`, `docs/usage.md`.

## Verification Criteria

- The acceptance criteria of the issue are met on Linux. The page says if nobody tried it on macOS.
- `run-quality-check` passes.

## Decisions

- **The colon that opens the input is not shown, and the row with the animation names the key in bold (trial of the user):** the colon in the input was noise, and nothing told that a message is possible. In a `:` prompt `:model` is therefore the message `model`; only a second colon leads to the hint about commands.
- **A message leaves the queue only after the conversation is saved:** before that, an error shows it again. After that it is part of the conversation, like a prompt whose request failed, and showing it again would invite a duplicate.

## Potential Risks and Mitigations

1. **Rare cases**
   Mitigation: known limits on the page: a turn that ends with `followup` shows the messages again; a message waits for running subagents, and for the answer when a failed request is repeated; a tool that already prepares its start, such as an MCP call, does not wait for the input; other keys are dropped; text typed during a command is visible to it; a hook that reads `/dev/tty` can compete; a confirmation can break the formatting of a streamed answer; `SIGINT` from outside while the input is open; a message typed into the question after a limit is not kept.
