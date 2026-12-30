# 0028: Messages while the agent works open an input on a key

- **Date:** 2026-12-30
- **Status:** in force
- **Source:** [#299](https://github.com/aigentist/wissetty/issues/299)

## Decision

With `message_while_working = true`, the user can write to the agent during a turn. `:` opens an input in a `:` prompt, any printable character in the interactive mode. The model gets the message with its next request, after all tool results. While the input is open, no further tool call starts and the turn does not end. The setting is an experiment and off by default.

## Reasons

- Providers expect a result for each tool call, so a message can only follow all of them.
- The agent waits for the open input, because the message may be a correction of what it would do next. Waiting also keeps the end of the turn from handing the rest of the line to the shell.
- In a `:` prompt only `:` opens the input. If the turn has just ended, the same keys are a normal prompt of the shell plugin and never a shell command.
- The colon only opens the input and is not shown in it. The row with the animation names the key in bold, because otherwise nobody learns that a message is possible.
- The program reads keys only while no command or question uses the terminal, and signals stay on. So [0018](0018-2026-12-28-commands-keep-the-terminal.md) still holds.
- A message leaves the queue only after the conversation is saved. Before that, an error shows it again; afterwards, showing it would invite a duplicate.

## Rejected

- **`Ctrl+\` as the key:** the terminal sends it as `SIGQUIT`, also to running commands.
- **Any key in a `:` prompt:** text typed just after the end of the turn would become a shell command.
- **An input that is always visible:** the output is plain scrolling text with a spinner, so this needs a large change.
- **Raw mode for the whole turn:** it takes the input from commands and `Ctrl+C` is no longer a signal.
- **A key binding in the shell plugins:** ZSH does not process keys while `wissetty` runs in the foreground.
- **A command in a second terminal:** the conversation is saved as a whole, so a message of another process can be overwritten.

## Consequences

- In a `:` prompt, `:model` typed during the work is the message `model`. Only a second colon leads to the hint that commands do not run.
- Code that starts a command or a prompt must register as a user of the terminal in `forge_select`, otherwise it competes with the listener.
- Before the setting is turned on by default, it must be tried with real models and on macOS.
