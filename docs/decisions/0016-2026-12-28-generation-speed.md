# 0016: The status line shows the speed while an answer is streamed

- **Date:** 2026-12-28
- **Status:** replaced by [0017](0017-2026-12-28-last-known-speed.md)
- **Source:** [#241](https://github.com/aigent-ist/wissetty/issues/241)

## Decision

- The speed is the only number of the status line that changes while an answer is streamed. The context numbers still change only before and after a request, as in [0014](0014-2026-12-28-reported-context-size.md).
- The speed is measured where the stream is read and sent as an event, at most once per second for each agent and once at the end of the answer. An event during the answer is dropped when the receiver is busy.
- While subagents generate, the line shows the sum and the average of exactly these agents. An agent leaves the sum when its answer ends, fails or stalls.
- When no agent generates, the exact speed of the last answer stays, also when a subagent gave it.

## Reasons

- Only the reader of the stream sees every chunk, also the arguments of tool calls.
- An event for each chunk of many parallel subagents would slow them down.
- An agent that waits for a tool or its subagents says nothing about the server, so it must not lower the average.
- Without the speed of the last answer the part would blink at every tool call.

## Rejected

- **The sum and the speed of the main agent:** the main agent waits while its subagents work.
- **Only the exact speed after an answer:** a long answer would show nothing.
- **Correcting the estimate with the reported tokens of the previous answer:** it needs a state across answers for a number that is marked as an estimate.
