# 0019: The program reads the tmux pane, only on request

- **Date:** 2026-12-29
- **Status:** in force
- **Source:** [#144](https://github.com/aigentist/wissetty/issues/144), [#283](https://github.com/aigentist/wissetty/pull/283)

## Decision

- With `WISSETTY_TERM_OUTPUT=tmux`, `:` prompts and custom commands of the ZSH and Bash plugins send the last lines of the user's tmux pane. The default is `off`.
- The plugins only pass on the setting. The program reads the pane, and uses the text only if the first process of the pane is the leader of the program's own session.
- The text is a separate, droppable user message that is marked as untrusted. A new prompt without such text removes the earlier messages of this kind.
- A `.env` file cannot turn this on or choose another tmux server.

## Reasons

- The agent sees an error message without running a command again that may change something.
- One implementation serves both shells, has a timeout without the `timeout` command, which macOS lacks, and keeps the text out of the environment of the agent's commands.
- tmux starts each pane in its own session. A terminal that was started from a pane, for example in an editor, inherits `TMUX_PANE` but shows other text.
- As a separate message the text cannot attach files with `@[…]`, and after the setting is turned off nothing from the screen is sent again.

## Rejected

- **Recording the exact output of each command through a PTY proxy:** too much machinery between the user and the shell.
- **Comparing the terminal of stderr with the pane:** stderr can be redirected.
- **Recognising earlier excerpts by their text:** piped text can look the same, so the message has its own field.
- **Masking secrets:** it cannot be complete and would suggest a safety that does not exist. The documentation says that they are sent.

## Consequences

- The excerpt can miss the start of a long output and can contain older commands and answers.
- A compaction right before the first request of a prompt can drop the excerpt, as it does with piped text and attached files.
- A shell inside another session, for example after `su -` or in a container, sends no terminal text.
