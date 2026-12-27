# Make the compaction windows work as documented

## Objective

Fix #122 and #123 together. In long runs an agent keeps the recent part of its conversation verbatim after a compaction: the configured windows are used, `eviction_window` limits what is summarised, and a compaction does not follow after every response.

## Out of Scope

- The usage count of the summary message (#124), `DedupeRole` (#125), the summary template (#126), `compact.model` and `compact.max_tokens` (#127).
- Removing attachments during a compaction. They are still dropped everywhere, also inside the retention window.

## Status

- Done: all tasks
- Next: the user confirms or drops the last commit; before the merge, move the decisions and remove this plan
- Measured in simulated runs (one prompt, one tool call of 500 tokens per response, `message_threshold` 200, retention 6): of 200 messages 160 stay with eviction 0.2, 100 with 0.5 and 6 with 1.0. The next compaction follows after 17 to 19, 47 to 49 and 95 to 96 responses.
- Open questions: the user has not confirmed the new default `eviction_window = 0.5`. Task 6 is a commit of its own, so it can be dropped.

## Implementation Plan

- [x] 1. Make `retention_window` and `eviction_window` optional in the domain type `Compact` (`crates/forge_domain/src/compact/compact_config.rs`), merge them like the other optional fields and apply the built-in defaults in `Compactor::compact`. Adapt `apply_config` in `crates/forge_app/src/agent.rs` and replace its two `CURRENT BEHAVIOR` tests. Tests: no own values, one own value, own value 0.
- [x] 2. Correct `CompactionStrategy::Evict` in `crates/forge_domain/src/compact/strategy.rs`: count the budget from the first assistant message and return the number of messages to keep. Use the larger number of kept messages in `crates/forge_app/src/compact.rs`. Tests: 200 messages with several windows, a large system prompt, earlier summaries.
- [x] 3. Simplify the end of the range in `strategy.rs`, so that it moves back until no tool call is separated from its results. Test: every retention value for a context with parallel calls.
- [x] 4. Keep the result of an automatic compaction only when it is clearly smaller, as described in the decisions: a check in `compact_config.rs`, used by `crates/forge_app/src/hooks/compaction.rs`. Tests: simulated runs that count the responses between compactions for each trigger.
- [x] 5. Update `docs/configuration.md`, the field descriptions, `wissetty.schema.json` and `docs/releases/v1.0.0.md`.
- [x] 6. Separate last code commit: change the default `eviction_window` from 0.2 to 0.5 in the bundled configuration, both types, the documentation and the tests of the default.

## Verification Criteria

- With 200 equal messages, retention 6 and eviction 0.2 about 160 messages stay, with 0.5 about 100, and with 1.0 exactly 6.
- An agent without own windows gets the configured ones; an own 0 wins over the configuration.
- In a run with one prompt no compaction directly follows another one after the next response.
- All checks of the quality script pass.

## Decisions

- **Rule against repeated compaction:** an automatic compaction is kept only if it reduces the value whose limit was reached (tokens, messages or turns) by at least 10% of that limit, and by at least 1. Otherwise the context stays unchanged and grows until the reduction is large enough. The summary counts, because the size after the compaction is measured.
- **The windows win over this rule.** It never summarises more than they allow; it only waits.
- `on_turn_end` has no limit to get below and fires once per prompt, so it is not restricted.
- The eviction share is counted in tokens for every trigger, as before.
- A manual compaction uses only `retention_window` and is not subject to the rule.
- The built-in retention default stays 0. It applies only without the bundled configuration, which sets 6.

## Potential Risks and Mitigations

1. **The context stays above a limit when the windows allow too little**
   Known limit: this happens with a very small `eviction_window`, a very large `retention_window`, or one group of parallel results that is larger than the eviction share. The context can then reach the limit of the model. `/compact` helps, and the documentation names the case.
2. **Very low limits**
   Known limit: with a `message_threshold` of about 20 or less, 10% is less than one agent step, so compactions can follow each other closely.
3. **System prompt and summaries alone reach a limit**
   Known limit: they are never summarised again. The rule still spaces the compactions.

## Alternative Approaches

1. Shrink to a fixed share of the limit: it would have to break the windows or never run when the system prompt is large.
2. Remember the last compaction and wait a number of responses: this needs new stored state.
3. Count the eviction share in the unit of the trigger: three ways to count, and the result still depends on the windows.
