# One compaction summary with a size limit

## Objective

Fixes [#138](https://github.com/aigent-ist/wissetty/issues/138). Every compaction adds a summary and never touches the earlier ones, so in very long sessions the summaries fill the context. After this change a conversation has one summary: a compaction absorbs the previous one and keeps the result below a fixed size. Long agent runs then compact at a steady pace.

## Out of Scope

- Summaries written by a model: a separate feature request.
- Lost answers to `followup` questions: [#156](https://github.com/aigent-ist/wissetty/issues/156).
- Summaries that older versions stored have no data to absorb. They stay as they are, next to the new one.
- A new setting for the limit.

## Status

- Done: tasks 1 to 6. In the simulation, 900 and 3,000 turns kept one summary of at most 25,000 tokens, with about 15 responses between compactions.
- Next: task 7
- Open questions: none

## Implementation Plan

- [x] 1. Store the data of a summary with its message: a new optional field `summary` of type `ContextSummary` in `TextMessage` (`crates/forge_domain/src/context.rs:298`) and in `TextMessageRecord` (`crates/forge_repo/src/conversation/conversation_record.rs:305`).
  - Conversations without the field load as before, and data that cannot be read leaves a plain message.
  - Test: a conversation record with a summary survives saving and loading; a record without the field loads.
- [x] 2. Let `ContextSummary::from` (`crates/forge_domain/src/compact/summary.rs`) continue from a message that has summary data: take over its blocks and its task list, so later task changes are compared with the right state. Depends on task 1.
  - Test: a context with a summary, new calls and a changed task gives one combined summary.
- [x] 3. Shorten long contents with a new transformer in `crates/forge_app/src/transformers/`, added to `SummaryTransformer` (`crates/forge_app/src/transformers/compaction.rs`): user messages above 2000 characters lose their middle, shell commands are cut to 200 characters. It runs after the exit codes are read, because these are found with the full command.
  - Test: long and short contents, characters of several bytes, and a second run that changes nothing.
- [x] 4. Limit the summary with a function in the same directory that removes entries until the rendered text fits. Order, always the oldest first:
  1. reads, searches, fetches and file changes that a later change of the same file replaces
  2. successful commands and other tools
  3. texts of the agent, except the last three
  4. failed calls and calls without a result
  5. messages of the user
  6. what is left: the last change of each file, the current task list and the last three texts of the agent
  - The changes of the task list become one entry with the current state.
  - Test: one test per step of the order, and one for a summary that already fits.
- [x] 5. Use both in `Compactor` (`crates/forge_app/src/compact.rs:68`). Depends on tasks 2 to 4.
  - The range starts at the previous summary if there is one, so user messages between it and the first answer are absorbed too. Its token usage is added to the new entry.
  - The limit is a quarter of `token_threshold`, or 25,000 tokens without a threshold, estimated as four characters per token like `token_count_approx`.
  - The introduction in `templates/wissetty-partial-summary-frame.md` no longer announces more summaries.
  - Test: two compactions leave one summary with the content and usage of both; a run of 900 turns keeps one summary below the limit and an even distance between compactions.
- [x] 6. Change the end-to-end test `crates/forge_main/tests/compaction.rs`, which expects one more summary after each compaction, to expect exactly one.
- [ ] 7. Update `docs/configuration.md`, `docs/usage.md` and `docs/releases/v1.0.0.md`. Record the decision as `docs/decisions/0010-2026-12-27-one-compaction-summary.md`, correct the consequence in record 0008 that no longer holds, and remove this plan.

## Verification Criteria

- After any number of automatic compactions, a new conversation contains one summary message.
- The rendered summary is never larger than the limit.
- In the simulation of 900 turns (before: 152 summaries, 117,612 tokens with a limit of 100,000) the context falls below the limit after each compaction, and the distance between compactions does not shrink over time.
- All checks of `run-quality-check` pass.

## Decisions

- The data is stored next to the text, because parsing the rendered Markdown would be fragile.
- The limit is checked on the rendered text, not on an estimate per entry, so it is a hard limit.
- The first prompt of the user is not at risk: it stands before the summary and is never compacted.

## Potential Risks and Mitigations

1. **Old details are lost in very long sessions**
   Mitigation: the order of removal keeps changed files, the task list, failures and user messages longest. The files themselves can be read again.
2. **The new text of the summary invalidates the prompt cache of the provider**
   Mitigation: this happens only at a compaction, which already changes the messages today, and compactions become rarer.
3. **A very small `token_threshold` leaves almost no room for the summary**
   Mitigation: known limit, described in the documentation of the setting.

## Alternative Approaches

1. Drop the oldest summaries: simple, but loses user messages and changed files without a choice.
2. Keep the last two summaries, as an unmerged upstream proposal does: the size stays without a limit when single summaries are large.
