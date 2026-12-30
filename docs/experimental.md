# Experimental features

Features on this page are in Wissetty, but not finished. You can turn them on yourself, try them and tell us how they work for you.

- Every experiment is off by default. While it is off, it changes nothing for you.
- Settings, behaviour and stored data of an experiment can change in every release, and an experiment can be removed.
- Read the limits of an experiment before you use it on something important.

| Experiment | Setting | What it does |
| --- | --- | --- |
| [Forks](#forks) | `fork_subagent` | Subagents that know the conversation so far |

## Turn an experiment on or off

To try it for one start, set the variable of the experiment:

```bash
WISSETTY_FORK_SUBAGENT=true wissetty
```

In PowerShell:

```powershell
$env:WISSETTY_FORK_SUBAGENT = "true"; wissetty
```

There the variable stays set until you close the window or run `Remove-Item Env:WISSETTY_FORK_SUBAGENT`.

To keep it on, open the [configuration file](configuration.md#find-your-configuration) with `/config-edit` in the interactive mode or `:config-edit` at your shell prompt. Add the setting above the first line that starts with `[`:

```toml
fork_subagent = true
```

Restart Wissetty afterwards. `wissetty config list` shows the setting that is in effect. To turn the experiment off, remove the line or set it to `false`.

## Tell us what you think

Write on [Discord](https://discord.gg/2HmEMf9YKv) or open an [issue](https://github.com/aigentist/wissetty/issues). Name the experiment, the provider and the model. Remove private data from logs and conversations first.

## Forks

Setting: `fork_subagent`, variable: `WISSETTY_FORK_SUBAGENT`. Background: [#293](https://github.com/aigentist/wissetty/issues/293) and [decision record 0025](decisions/0025-2026-12-30-forked-subagents.md).

An agent started with [`task`](tools.md#task) normally knows only the text of its task. With forks turned on, `task` also takes the parameter `context`:

- `fresh`, the default: the agent starts without the conversation, as before.
- `fork`: the agent is a copy of the current one. It has the same model and tools, knows the whole conversation and the files that were read, and returns only its last message.

The model chooses the value, and it does not always choose well. To be sure, ask for a fork in your prompt.

### When a fork helps

A fork is useful when the conversation already contains decisions or files that the task needs, and the task can be done separately. Examples of prompts:

- **Parallel changes after a common analysis.** The agent has read the export module and you agreed on the CSV format: `Use two forks in parallel: one writes the tests, the other one the documentation.` Both know the files and your decisions.
- **Several possible causes.** The agent has named three reasons for a login error: `Check each cause in its own fork. Do not change anything, only report the evidence in the code.` Only the three results return to your conversation.
- **A side task with much output.** After a longer refactoring: `Let a fork run the tests and find out which failures come from our changes.` The fork knows what you changed, and the long logs stay with it.

A fresh agent is the better choice when:

- the task does not need the conversation, such as `Find all places that call unwrap()`
- you want an independent opinion, such as a review of a plan. A fork knows your arguments and may only repeat them
- the conversation has just started, so there is nothing to pass on

Give parallel forks different files to change.

### Limits

- Only the main conversation can start a fork, and only of its own agent. A finished fork cannot be continued with `session_id`.
- Every request of a fork contains the whole conversation. A prompt cache of the provider lowers the cost, but a fork of a long conversation still costs more than a fresh agent. If the conversation is near the limit for [compaction](configuration.md#compact-shorten-long-conversations), the fork may work with a summary.
- Forks that run in parallel use the same directory and can change the same files.
- Forks were tried with GLM and a local Qwen model, not yet with the models of Anthropic and OpenAI.
