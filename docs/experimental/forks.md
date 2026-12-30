# Forks

A fork is a subagent that knows the conversation so far. This is an [experimental feature](README.md): it is off by default and can change or be removed.

## Turn forks on or off

For one start:

```bash
WISSETTY_FORK_SUBAGENT=true wissetty
```

Permanently, choose **Forks** in the list of [`/experiments` or `:experiments`](README.md#turn-an-experiment-on-or-off), or set it in the configuration file:

```toml
fork_subagent = true
```

## How it works

An agent started with [`task`](../tools.md#task) normally knows only the text of its task. With forks turned on, `task` also takes the parameter `context`:

- `fresh`, the default: the agent starts without the conversation, as before.
- `fork`: the agent is a copy of the current one. It has the same model and tools, knows the whole conversation and the files that were read, and returns only its last message.

The model chooses the value, and it does not always choose well. To be sure, ask for a fork in your prompt.

## When a fork helps

A fork is useful when the conversation already contains decisions or files that the task needs, and the task can be done separately. Examples of prompts:

- **Parallel changes after a common analysis.** The agent has read the export module and you agreed on the CSV format: `Use two forks in parallel: one writes the tests, the other one the documentation.` Both know the files and your decisions.
- **Several possible causes.** The agent has named three reasons for a login error: `Check each cause in its own fork. Do not change anything, only report the evidence in the code.` Only the three results return to your conversation.
- **A side task with much output.** After a longer refactoring: `Let a fork run the tests and find out which failures come from our changes.` The fork knows what you changed, and the long logs stay with it.

A fresh agent is the better choice when:

- the task does not need the conversation, such as `Find all places that call unwrap()`
- you want an independent opinion, such as a review of a plan. A fork knows your arguments and may only repeat them
- the conversation has just started, so there is nothing to pass on

Give parallel forks different files to change.

## Limits

- Only the main conversation can start a fork, and only of its own agent. A finished fork cannot be continued with `session_id`.
- Every request of a fork contains the whole conversation. A prompt cache of the provider lowers the cost, but a fork of a long conversation still costs more than a fresh agent. If the conversation is near the limit for [compaction](../configuration.md#compact-shorten-long-conversations), the fork may work with a summary.
- Forks that run in parallel use the same directory and can change the same files.
- Forks were tried with GLM and a local Qwen model, not yet with the models of Anthropic and OpenAI.

## Background

[Issue #293](https://github.com/aigentist/wissetty/issues/293) and [decision record 0025](../decisions/0025-2026-12-30-forked-subagents.md).
