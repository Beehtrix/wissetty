# 0008: An automatic compaction keeps the recent half and must be worth it

- **Date:** 2026-12-27
- **Status:** replaced by [0015](0015-2026-12-28-compaction-reaches-the-limit.md)
- **Source:** [#122](https://github.com/aigent-ist/wissetty/issues/122), [#123](https://github.com/aigent-ist/wissetty/issues/123)

## Decision

- An automatic compaction respects `retention_window` and `eviction_window`; the one that keeps more messages wins. `/compact` uses only `retention_window`.
- The default `eviction_window` is 0.5, so at most half of the conversation is summarised at once.
- The result is kept only if it lowers the value that reached its limit (tokens, messages or turns) by at least a tenth of that limit. Otherwise the conversation stays unchanged and grows until a compaction is worth it.
- The windows win over this rule. `on_turn_end` is not restricted, because it fires once per prompt.

[Configuration](../configuration.md#compact-shorten-long-conversations) describes the settings.

## Reasons

- An agent often works through hundreds of messages after one prompt. It needs the recent ones word for word.
- In simulated runs with 200 messages, a share of 0.5 left 47 to 49 responses until the next compaction, 0.2 only 17 to 19.
- Without the rule, a compaction that frees little is repeated after almost every response.
- The rule needs no stored state and works the same for all three limits.

## Rejected

- **Shrinking to a fixed share of the limit:** it would break the windows, or never run with a large system prompt.
- **Waiting a number of responses after a compaction:** needs new stored state.
- **Counting the share in the unit of the limit that was reached:** three ways to count, and the result still depends on the windows.

## Consequences

- With a very small `eviction_window`, a very large `retention_window` or one very large group of parallel tool results, the conversation can reach the limit of the model. `/compact` helps with the windows.
- With a very low limit, such as 20 messages, compactions can still follow each other closely.
- The gaps shrink while the summary grows, and stay even once it has reached its [size limit](0010-2026-12-27-one-compaction-summary.md).
