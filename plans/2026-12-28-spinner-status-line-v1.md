# Status line below the spinner

## Objective

Issue #215. While the agent works, a second line below the spinner shows the agent, provider, model, directory, Git branch, the use of the context window and the number of tokens at which the automatic compaction starts:

`WISSETTY · anthropic/claude-opus-5-6 · ~/projects/app · main · ctx ~123.8k/1.0M · compact at 185.0k (67%)`

This helps everyone who runs long tasks, above all with `:` prompts over SSH.

## Out of Scope

- Settings for the parts, live updates while an answer is streamed, and a status line at the prompt.
- Input and output tokens of the last request.
- Compaction limits other than tokens (`turn_threshold`, `message_threshold`, `on_turn_end`). The line shows only the token limit.
- Cleaning up rows that the terminal wraps again when the window gets narrower between two ticks. The one-line spinner has the same limit today.

## Status

- Done: tasks 1 to 8. The checks pass; the line was checked in a local terminal (tmux, mock model) with 120 and 60 columns, not in an SSH session.
- Next: before the merge, move the lasting decisions to `docs/decisions/` and remove this plan
- Open questions: none

## Implementation Plan

- [x] 1. Add the variant `ContextUsage` to `ChatResponse` in `crates/forge_domain/src/chat_response.rs`, with the used tokens (`TokenCount`), the optional compaction limit and the optional context window.
- [x] 2. Send it from the loop in `Orchestrator::run` (`crates/forge_app/src/orch.rs`), after the context of the iteration is set and before the request.
  - Tokens come from `Context::token_count` of the local `context` that the request uses, the limit from `agent.compact.token_threshold`, the window from `context_length` of the model in `self.models`.
  - Test in `crates/forge_app/src/orch_spec/orch_spec.rs`: a run with one tool call sends one event per request, with the expected limit and window. The runner in `orch_runner.rs` leaves `models` empty today, so `TestContext` gets a list of models that it passes on.
- [x] 3. Ignore the event in `crates/forge_app/src/agent_executor.rs`, so that subagents do not change the numbers of the main agent. The match there has no wildcard, so the compiler requires the arm.
- [x] 4. Let the spinner draw an optional second line in `crates/forge_spinner/src/lib.rs`.
  - `SpinnerManager` gets `set_status` with a list of parts in display order. Each part has a text and a rank. The render thread reads the list on every tick, so an update does not restart the spinner. `reset` removes it.
  - Parts with the lowest rank are left out until the line fits the width that `styled_loader_line` uses. If the last part is still too long, it is truncated. The indented row is always narrower than the terminal.
  - After drawing, the cursor returns to the first row. Clearing erases from there to the end of the screen, which covers both rows and rows that the terminal wrapped. Nothing is printed below the spinner.
  - Drawing and clearing share one lock, and the pause and stop flags are checked while it is held. Otherwise a tick can draw after `pause` has cleared the rows.
  - Tests with `RecordingPrinter`: both rows are drawn and cleared, a narrow width drops parts in order, `reset` removes the line, and nothing is written when stderr is not a terminal. Without a status only one row is drawn.
- [x] 5. Add `set_status` to `SharedSpinner` in `crates/forge_main/src/stream_renderer.rs`, and build the parts in a new file `crates/forge_main/src/status_line.rs`. Depends on tasks 1 and 4.
  - Reuse `get_git_branch` from `prompt.rs`, which gets the directory as a parameter because `-C` and `--sandbox` do not change the directory of the process. Directory and branch both use `UIState::cwd`.
  - Escape every value with `escape_control_characters` from `ui.rs`, because names of directories can contain control characters.
  - Also reuse `format_path_for_display` from `info.rs` and `humanize_number` from `utils.rs`.
  - Order of removal: directory, branch, provider with model, agent, compaction limit, context use.
  - Unknown values are left out, and a limit of 0 has no percentage. `~` marks `TokenCount::Approx`.
  - Tests: all values, no window, no branch, exact tokens, a directory with a control character.
- [x] 6. Connect it in `crates/forge_main/src/ui.rs`. Depends on task 5.
  - `on_chat` reads agent, provider and model once, and sets the status before the request starts. It removes the status on every exit, also on an error, so that a later spinner does not show it. `TaskComplete` stops the spinner and removes the status before the final message and an automatic dump.
  - `handle_dispatch` starts the spinner before `on_chat`. Without it, a run with `--event` shows neither spinner nor status during the first request.
  - `handle_chat_response` updates it on `ContextUsage` and reads the branch again, because the agent can switch it.
- [x] 7. Describe the line in `docs/usage.md` and add it to `docs/releases/v1.0.0.md`.
- [x] 8. Run all checks with the script of `run-quality-check`, and look at the line in a real terminal with 120 and 60 columns.

## Verification Criteria

- The tests named in tasks 2, 4 and 5 pass, and the full quality check reports no failure.
- In a terminal the second line appears with the spinner, and no part of it stays on the screen after text, a tool call or the end of the turn.
- With stderr redirected to a file, the file contains no part of the line.

## Decisions

- The percentage refers to the compaction limit, not to the window, because by default the limit is the lower of 100,000 tokens and 70% of the window.
- The event is sent once per iteration of the loop. A retry sends the same context, so the numbers on the screen are still right and no second event is needed. It uses `token_count` like the compaction check after the response, so the percentage shows how close the request is to the limit. The check counts the context of the conversation when it runs, which can contain a reminder from a hook.
- During a run with tools this number is an estimate from the messages, without the separate tool definitions, and is marked with `~`. When the last message is an answer with usage, it is the number of the provider.

## Potential Risks and Mitigations

1. **Two rows leave remains on the screen**
   Mitigation: every row is cut below the terminal width, and clearing erases to the end of the screen. Task 8 checks it in a real terminal.
2. **100% is reached without a compaction**
   Mitigation: known limit. The compaction waits when it would free too little; the documentation says so.

## Alternative Approaches

1. One line for everything: does not fit into 80 columns.
2. Reading the conversation from the UI on every tick: needs database access from the render thread and does not know the limit.
