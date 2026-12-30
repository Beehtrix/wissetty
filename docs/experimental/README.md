# Experimental features

The features listed here are in Wissetty, but not finished. You can turn them on yourself, try them and tell us how they work for you.

- Every experiment is off by default. While it is off, it changes nothing for you.
- Settings, behaviour and stored data of an experiment can change in every release, and an experiment can be removed.
- Read the limits of an experiment before you use it on something important.

## List of experiments

Each experiment has its own page with its setting, examples and limits.

| Experiment | What it does | Setting |
| --- | --- | --- |
| [Forks](forks.md) | Subagents that know the conversation so far | `fork_subagent` |
| [Questions during the work](questions.md) | The agent asks you a question and continues with your answer | `ask_user` |
| [Messages while the agent works](messages.md) | You write to the agent without stopping it | `message_while_working` |

## Turn an experiment on or off

The page of the experiment names its setting and its variable. Replace the names in these examples with them.

To try it for one start, set the variable to `true`:

```bash
WISSETTY_<SETTING>=true wissetty
```

In PowerShell the variable stays set until you close the window or run `Remove-Item Env:WISSETTY_<SETTING>`:

```powershell
$env:WISSETTY_<SETTING> = "true"; wissetty
```

To keep it on, open the [configuration file](../configuration.md#find-your-configuration) with `/config-edit` in the interactive mode or `:config-edit` at your shell prompt. Add the setting above the first line that starts with `[`:

```toml
<setting> = true
```

Restart Wissetty afterwards. `wissetty config list` shows the setting that is in effect. To turn the experiment off, remove the line or set it to `false`.

## Tell us what you think

Write on [Discord](https://discord.gg/2HmEMf9YKv) or open an [issue](https://github.com/aigentist/wissetty/issues). Name the experiment, the provider and the model. Remove private data from logs and conversations first.
