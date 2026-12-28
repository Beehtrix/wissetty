# Stop the agent loop when a turn limit is reached (#229)

## Objective

After `max_requests_per_turn` or `max_tool_failure_per_turn` is reached, the agent sends one interrupt and no further request, unless the user chooses to continue. Today the End hook can restart the loop after a limit, because a reminder about open todos sets `should_yield` back to `false`.

## Out of Scope

- The interface code in `crates/forge_main/src/ui.rs`: once the loop ends, the stream ends too, so "no" stops the agent and "yes" starts the only loop.
- The rule that decides when `PendingTodosHandler` adds a reminder.
- Known limit: `crates/forge_app/src/app.rs:192` saves the same conversation once more after the interrupt is sent. This local write ends long before a person has answered the question.

## Status

- Done: three reviews; one blocking finding is left
- Next: the user decides on the open question, then task 1
- Open questions: skip the save in `crates/forge_app/src/app.rs:192` when `Orchestrator::run` succeeded? It repeats the last save of the loop and could, if it is delayed, overwrite a continued turn. Recommended: yes, and then remove the known limit.

## Implementation Plan

- [ ] 1. Add three tests to `crates/forge_app/src/orch_spec/orch_spec.rs` and see them fail.
  - All start with one open todo. They compare the number of requests and of interrupts with the expected values.
  - Request limit: with `max_requests_per_turn` of 2, a model that keeps calling a tool gets 2 requests and causes 1 interrupt.
  - Reminder at the request limit: with a limit of 1, a model that stops in its first answer gets 1 request and causes 1 interrupt, because the reminder asks for more work.
  - Tool failure limit: the runner allows 3 failures (`crates/forge_app/src/orch_spec/orch_runner.rs:138`), so failing calls of one tool give 3 requests and 1 interrupt.
- [ ] 2. Stop the loop in `Orchestrator::run` in `crates/forge_app/src/orch.rs`. Depends on task 1, whose tests prove it.
  - Keep the reason of the interruption in a local variable where the two interrupts are sent today (lines 401 and 431), instead of sending them there.
  - After the End hook (line 463), continue only when there is no reason yet and `request_count` is below the limit. When the hook added a message and the request limit is reached, the request limit becomes the reason. This also covers a model that stopped or asked a follow-up question in its last allowed request.
  - After the loop and its last save, send the interrupt if there is a reason, otherwise `TaskComplete` when `is_complete` is true, as today.
- [ ] 3. Add one line on this to the section "Editing and terminal" of `docs/releases/v1.0.0.md`, which also lists fixes compared with ForgeCode.
- [ ] 4. Run all checks of the `run-quality-check` skill, then remove this plan in the last commit.

## Verification Criteria

- The three new tests fail before task 2 and pass after it.
- `test_todo_enforcement_injects_reminder` still passes: without a limit, a reminder continues the loop.
- All checks of `run-quality-check` pass.

## Decisions

- The End hook still runs after a limit, so that the title is saved and the reminder is in the context if the user continues.
- The interrupt is sent after the End hook and the save, so that a continued turn loads the complete conversation. This needs no change in the interface.
- The request limit causes an interrupt only when there is more to do. A model that finishes in its last allowed request without a reminder ends normally, as today.
- `docs/configuration.md` and `docs/troubleshooting.md` stay as they are, because they already describe the behaviour after the fix.

## Potential Risks and Mitigations

1. **The agent stops with open todos more often than before**
   Mitigation: this happens only at a limit. In a terminal the user can choose to continue; without one the run ends.

## Alternative Approaches

1. Leave the loop with `break` at the limit. Rejected: it skips the metrics update and the End hook.
2. Set a flag where the interrupts are sent. Rejected after the first review: it misses a reminder after the last allowed request.
3. Start the next turn in the interface only after the stream has ended. Rejected: sending the interrupt after the save solves this in one place.
