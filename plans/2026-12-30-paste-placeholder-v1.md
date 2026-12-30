# Show a Long Paste as a Placeholder

## Objective

In the interactive input, a long paste appears as `[Pasted text #1, 120 lines]`. The model, the history and `/edit` get the complete text. Issue [#390](https://github.com/aigentist/wissetty/issues/390).

## Out of Scope

- The shell plugins and pasted images (#386).
- The input for messages while the agent works: it is another widget (`crates/forge_main/src/live_input.rs`).
- Windows consoles: `rustyline` gets no bracketed paste there.

## Status

- Done: tasks 1 to 5, approved by the user without a GO of the plan
- Next: the user tries it, then the pull request

## Implementation Plan

- [x] 1. Collect a paste before it reaches the line (`LongPastes` in `crates/forge_main/src/editor.rs`)
  - Bind one conditional handler to `Event::Any` instead of the one for `BracketedPasteStart`. From the start to the end of a paste it collects the characters and returns `Cmd::Noop`; at the end it returns one `Cmd::Insert` with the text or its placeholder.
  - `rustyline` repeats an insertion after `ESC` with a digit (`keymap.rs:528`). If the repeat count is not 1, return `Cmd::Replace` with `Movement::ViFirstPrint`, which deletes nothing and inserts once.
  - An exact binding wins over `Event::Any`. Move Ctrl+K and Alt+Enter into the handler with their present actions, otherwise a paste could run them.
  - Normalise the line breaks as `rustyline` does. Remember the trimmed text of a visible long paste (`is_long_paste`) for the paths directly, and the exact text of a placeholder. This replaces `LongPastes::start` and `finish` and the call in `hint`.
  - Test: feed key events to the state and compare the returned commands, for a short paste, a long one, control characters and keys outside of a paste.
- [x] 2. Use a placeholder for more than 10 lines or more than 1000 characters (`crates/forge_main/src/shell/paste.rs`, `editor.rs`)
  - The limit is a function next to `is_long_paste`, whose 512 bytes for paths do not change.
  - Its blanks are no-break spaces (U+00A0). So the same characters typed by hand differ from it, and the splitting of a command at spaces keeps it as one word.
  - The numbers start at 1 for each prompt. The placeholders of the last prompt are forgotten when the next one starts, also after Ctrl+C. Their texts stay known like those of visible pastes, so that the paths of a prompt recalled in the same session are left alone as today.
  - Test: both limits at their border, and the numbers of two pastes.
- [x] 3. Replace the placeholders when the line is sent (`LongPastes::read` in `editor.rs`)
  - Extend `LongPastes::wrap`: long visible texts stay as they are, then placeholders become their text, and only the rest gets `@[...]` around paths. The inserted text is not searched again, so a placeholder inside a paste stays text.
  - The line is trimmed before the replacement, so the pasted text keeps its spaces and line breaks at the ends.
  - A line that starts with a placeholder is a message, never a command: a log that starts with `/`, `:` or `!` must not run anything. Remember the result of each line with a replaced placeholder, also the text for `/edit`. A later line that is equal to it, both trimmed, gives the same result: recalled or back from `/edit` without a change.
  - Tests: text around two pastes, a changed, a typed and an unknown placeholder, a placeholder inside a paste, paths inside and outside, a paste that starts with `!`, also when it comes back unchanged and changed.
- [x] 4. Read `/edit` and `: ` before the replacement (`parse_pasted` in `crates/forge_main/src/input.rs`)
  - `/edit` splits its text at spaces and joins it again (`ForgeCommandManager::parse`, `ui.rs:3036`), and `: ` trims its message, so a paste would lose line breaks or its blank ends. A placeholder survives both.
  - If the line has a live placeholder, parse the visible line for these two (`AppCommand::Edit`, `is_colon_message`), then apply task 3 to their text, with paths around the paste. All other commands get the complete line, as with a visible paste today. Lines without a placeholder work as today.
  - Test: both with a paste of several lines, with a leading hyphen and with blank ends, a path before it, a changed placeholder, and another command.
- [x] 5. Describe the placeholder, its limit and the known limits below that a user can notice in `docs/usage.md`, each checked against the code. Then run all checks (`quality_check.py`) and the trial below with `scripts/dev.sh --data` and a temporary directory

## Verification Criteria

In a terminal with real bracketed pastes and a local provider that records requests:

- The recorded prompt contains exactly the pasted text, with one paste, with several and with text around them
- A deleted placeholder, a changed one and one typed without such a paste send no pasted text
- A recalled prompt sends the complete text, also after a restart
- A new long paste that starts with `!` and shows as a placeholder runs nothing
- `/edit` with a placeholder opens the complete text with its line breaks
- Cursor keys, Tab, Ctrl+K and Alt+Enter work as before
- A paste of a few lines stays visible; a dropped file path becomes `@[...]`

## Decisions

- **By the user: `ESC` with a digit or `-` in a paste loses the digits after it** (`keymap.rs:481`). If they end the paste, the cursor can stay before the inserted text. No fork of `rustyline`.
- **By the user: after a restart or a change in `/edit`, a paste is like typed text**, also with `!`, `/` or `:` at its start. The documentation says that such a log can run as a shell command.
- **Collect the keys instead of changing `rustyline`:** its own handling of `BracketedPasteStart` reads and inserts the text in one step without a way to change it (`keymap.rs:1095`).
- **A visible paste works as today:** with `/review` or `!` at its start it is a command, with a path it is a message (test in `editor.rs`). So does a `/`, `:` or `!` typed before a placeholder.

## Potential Risks and Mitigations

1. **Known limits**
   - A copy of a placeholder from the screen, pasted into the same prompt, can become its text too.
   - The control characters of Ctrl+C, Ctrl+Z and Ctrl+\ in a paste act as signals, as today.
   - `@[path]` inside a paste is still attached, as today.
   - After a restart or a change in `/edit`, the paths of a paste can be attached, as today.
   - Spaces and empty lines at the very start and end are lost when a prompt is recalled after a restart or changed in `/edit`, as today.
   - `/edit` drops blank ends of a paste, and pastes that differ only there count as equal. A recalled `/edit` line loses its line breaks, as today.
   - Escape sequences inside a paste are not kept, as today. New: DEL is stored as backspace and the controls U+0080 to U+009F are dropped (`keys.rs:27`).

## Alternative Approaches

1. Insert the text and replace it at the next key: the long text would stay on the screen until then
2. Draw the placeholder with the `Highlighter`: the cursor position would be wrong
