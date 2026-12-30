# 0033: A long paste is collected and shown as a placeholder

- **Date:** 2026-12-30
- **Status:** in force
- **Source:** [#390](https://github.com/aigentist/wissetty/issues/390)

## Decision

In the interactive input, a paste of more than 10 lines or 1000 characters appears as `[Pasted text #1, 120 lines]`. One handler for all keys collects the paste and inserts it, or its placeholder, at once. The placeholder becomes the text when the line is sent. The model, the history and `/edit` get the complete text.

The blanks of a placeholder are no-break spaces (U+00A0). A line that starts with a placeholder is always a message, never a command.

After a restart or a change, a recalled paste is like typed text, also with `!`, `/` or `:` at its start. The documentation warns that it can then run as a shell command.

## Reasons

- `rustyline` reads and inserts a paste in one step, without a way to change the text.
- With no-break spaces the same characters typed by hand stay normal text, and the splitting of a command at spaces keeps the placeholder whole.
- A pasted log that starts with `!`, `/` or `:` must not run anything.
- The history keeps only text, so after a restart nothing tells a paste from typed text.

## Rejected

- **A fork of `rustyline`:** too much for its known limit that an escape character in a paste can lose the digits after it.
- **Inserting the text and replacing it at the next key:** the long text would stay on the screen until then.
- **Drawing the placeholder with the `Highlighter`:** the cursor position would be wrong.

## Consequences

- An exact key binding wins over the handler for all keys, so a paste could run it. Ctrl+K and Alt+Enter are therefore part of the handler, and new bindings must be added there too.
- The shell plugins, Windows consoles and the input while the agent works show every text as it is.
