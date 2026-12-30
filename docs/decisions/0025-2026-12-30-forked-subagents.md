# 0025: Forked subagents are an experiment behind a setting

- **Date:** 2026-12-30
- **Status:** in force
- **Source:** [#293](https://github.com/aigentist/wissetty/issues/293)

## Decision

With `fork_subagent = true`, the main agent can start a fork with `task`: a subagent that gets the context of the last request unchanged and one more user message with the task. The setting is off by default. Without it the model does not see the parameter `context`, and a call that uses it is refused. A fork runs the agent and model of its parent, only the main conversation can start one, and a finished fork cannot be continued with `session_id`.

## Reasons

- The model does not choose reliably. With the description of the prototype, which differs from the final one only in a few words about resuming, it chose a fork where one was expected in 11 of 18 runs on a local Qwen model and in 6 of 8 on GLM-5.3, where the other 2 timed out. It chose a fork wrongly in 2 of 28 runs.
- The provider can use its prompt cache only if the beginning of the request is identical. On GLM-5.3 the first requests of four forks read 16,896 of about 17,000 prompt tokens from the cache. System prompt, tools, model and the conversation ID in the context therefore stay those of the parent, also `task` itself, which a fork may not use for another fork.
- Another agent can use another provider. Continuing a fork with it would send the copied conversation there. The stored context of a fork has a mark for this, because the IDs in it also differ in clones.

## Rejected

- **On by default:** the choice is not reliable enough, a fork carries the whole conversation in every request, and the models of Anthropic and OpenAI were not tried.
- **The history as text in the prompt of a fresh agent:** it allows another model, but cannot use the prompt cache.
- **A separate tool for forks:** it duplicates `task`.
- **A variable without a configuration key:** every key can already be set by a variable.

## Consequences

- Before the setting is turned on by default, forks must be tried with Anthropic, which can refuse changed content with thinking blocks, and with OpenAI.
- A compaction can run at the first request of a fork. The fork then works with the summary and loses the cache.
- Parallel forks can change the same files, like parallel agents.
