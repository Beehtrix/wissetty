# 0014: The status line and the compaction use the reported context size

- **Date:** 2026-12-28
- **Status:** in force
- **Source:** [#215](https://github.com/aigent-ist/wissetty/issues/215)

## Decision

- The size of the context is the usage that the provider reported for the last answer, plus an estimate of the newer messages. The status line and the automatic compaction use the same number.
- A compaction moves the usage of the kept messages to the summary. Until the next answer the size is an estimate.
- While subagents work, the line shows their number and the largest of their contexts.
- As in [0013](0013-2026-12-28-status-line.md), the line shows the share of the compaction limit, not of the window, and gets its numbers as events, not while an answer is streamed.

## Reasons

- During a run with tools the last message is a tool result, so nearly every number was an estimate. In real runs it was about 15,000 instead of 50,000 tokens and 104,000 instead of 182,000, so the compaction started far too late.
- The usage of a kept message describes the larger context before the compaction. It would start the next one at once.
- Subagents can work for minutes. Without them the line looks frozen.

## Rejected

- **A better estimate, with the tool definitions:** it still depends on the tokenizer of the model.
- **A row for each subagent:** too much space for many parallel tasks.

## Consequences

- With the same `token_threshold` a compaction starts earlier than before.
- After `/compact`, the token counts of the last request are not available until the next answer. The totals and the cost stay the same.
- Parallel tasks that continue the same subagent session count as one subagent.
