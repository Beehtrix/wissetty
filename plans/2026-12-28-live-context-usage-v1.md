# Real context numbers and subagents in the status line

## Objective

Follow-up to issue #215. During a run with tools the status line shows an estimate that was seen at about a third to a half of the real size, and the automatic compaction uses the same estimate, so it starts far too late. While subagents work, the line does not change at all. Afterwards both use the count of the provider, and the line shows the subagents:

`ctx ~52.1k/262.1k · compact at 100.0k (52%) · 3 subagents · max ctx ~182.4k/262.1k`

## Out of Scope

- New settings, a list of all subagents, and updates while an answer is streamed.
- Several parallel tasks that continue the same subagent session count as one subagent.

## Status

- Done: tasks 1 to 6. The number is also sent when an answer reports its usage, and results of subagents count in the estimate; they counted as 0.
- Next: remove this plan, the decisions are in `docs/decisions/0014-2026-12-28-reported-context-size.md`
- Open questions: none

## Implementation Plan

- [x] 1. In `Context::token_count` (`crates/forge_domain/src/context.rs`) take the usage of the last answer that has one and add the estimate of the newer messages. Without such an answer, estimate everything as today. Tests in the same file.
- [x] 2. In `Compactor::compress_single_sequence` (`crates/forge_app/src/compact.rs`) move the usage of the kept messages to the summary. It describes the larger context from before and would trigger the next compaction at once. The totals stay the same. Tests in `compact.rs` and `hooks/compaction.rs`.
- [x] 3. Add events to `ChatResponse` for the context of a subagent and for its end, send them from `crates/forge_app/src/agent_executor.rs`, also for nested subagents and after an error. Depends on task 1.
- [x] 4. Show the number of working subagents and the largest context in `crates/forge_main/src/status_line.rs` and `ui.rs`. Tests in `status_line.rs`. Depends on task 3.
- [x] 5. Update `docs/usage.md`, `docs/configuration.md`, the release notes and the decision records.
- [x] 6. Run all checks and look at a run with parallel subagents in a real terminal.

## Verification Criteria

- After a tool result the count is the usage of the last answer plus the estimate of the result.
- Directly after a compaction the count is lower than before, and the accumulated usage is unchanged.
- In a terminal the line shows the subagents while they work, and no longer when they have finished.

## Potential Risks and Mitigations

1. **The compaction starts earlier than before**
   Mitigation: intended, `token_threshold` now means real tokens. The rule that a compaction must free a tenth of the limit still prevents repeated ones.
