# 0034: ZSH and Bash show a long paste as a placeholder

- **Date:** 2026-12-31
- **Status:** in force
- **Source:** [#400](https://github.com/aigentist/wissetty/issues/400)

## Decision

On a line that starts with `:`, the ZSH and Bash plugins show a long paste as the placeholder of [0033](0033-2026-12-30-paste-placeholder.md). This replaces its sentence that the shell plugins show every text. The program decides with `format --placeholder <number>` whether a text gets one and prints it; the shell keeps the text and puts it back when the line is sent, saved in the history or opened in the editor.

The numbers count up and the texts stay in memory until the shell ends. The command is read from the visible line, before the texts are put back.

Plain Bash saves a prompt of several lines as one line, with `␤` and a no-break space for each line break.

## Reasons

- The limits and the form of the placeholder exist only once, in the program.
- A line can come back after another prompt. A number that is used again could then stand for another text.
- A pasted text must never choose the command.
- Bash loads an entry of several lines as separate entries in a new shell.

## Rejected

- **Numbers that start at 1 for every prompt:** they need more hooks in both shells and in ble.sh and can send the wrong text.
- **A default for `HISTTIMEFORMAT`:** with Bash 4.4 and 5.2 it kept entries of several lines together only if the history file already started with a timestamp.

## Consequences

- An open shell keeps every long paste in memory.
- Everything that uses the text of a `:` line must put the texts back first.
