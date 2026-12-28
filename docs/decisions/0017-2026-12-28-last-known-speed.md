# 0017: The status line keeps the last known speed

- **Date:** 2026-12-28
- **Status:** in force
- **Source:** [#246](https://github.com/aigent-ist/wissetty/issues/246)

## Decision

- An unknown speed never replaces a known one. The last known speed stays until there is a new one, also when it is only an estimate. A speed that rounds to 0 counts as unknown.
- An agent still leaves the sum and the average when its answer ends, fails or stalls. When the last one leaves without an exact speed, the last sum stays as an estimate, without the average.
- In a narrow terminal the average is left out before the sum.
- The rest of [0016](0016-2026-12-28-generation-speed.md) stays: how the speed is measured and sent, and the sum and average of the agents that generate.

## Reasons

- Short answers, for example small tool calls, have no measurable speed. With each of them the speed disappeared and came back with the next longer answer.
- The average made the text longer only while several subagents generated, so in a narrow terminal the whole speed came and went.

## Rejected

- **A longer time window for the estimate:** it would react more slowly and not help with short answers or a narrow terminal.
- **A setting or a time limit for the last known speed:** more to explain, and with a limit the speed would disappear again.

## Consequences

- While all agents wait, the line shows the last known speed, not the current one. After a stalled stream this can be a low estimate.
