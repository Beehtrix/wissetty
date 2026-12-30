# Show a Long Paste as a Placeholder

## Objective

In the interactive input, a long paste appears as `[Pasted text #1, 120 lines]`, so that the question around it stays easy to read and edit. The model, the history and `/edit` get the complete text. Issue [#390](https://github.com/aigentist/wissetty/issues/390).

## Out of Scope

- The shell plugins and pasted images (#386), as in the issue.
- The input for messages while the agent works: it is another widget (`crates/forge_main/src/live_input.rs`).
- Windows consoles: `rustyline` gets no bracketed paste there (`src/tty/windows.rs`).

## Status

- Done: analysis and a throwaway experiment with `rustyline` 19.0.0
- Stopped before task 1: three reviews by Codex ended without GO; the user decides
- Open questions:
  - Is it acceptable that `ESC` with a digit or `-` in a paste drops the digits after it (`keymap.rs:481`)? Confirmed in the experiment; colour codes such as `ESC [31m` are not affected. The alternative is a fork of `rustyline`.
  - Is a recalled or edited paste treated like typed text after a restart, as today, or must the history store that it is a message? The line break of task 3 misses a paste with a tab or space before `!`, and changes Alt+Enter before a command.

## Implementation Plan

- [ ] 1. Collect a paste before it reaches the line (`crates/forge_main/src/editor.rs:36-95`)
  - Bind one conditional handler to `Event::Any` instead of the one for `BracketedPasteStart`. From the start to the end of a paste it collects the characters and returns `Cmd::Noop`; at the end it returns one `Cmd::Insert` with the text or its placeholder. Outside of a paste it returns nothing, so that all keys work as today.
  - An exact binding wins over `Event::Any`. Move Ctrl+K and Alt+Enter into the handler, otherwise the same characters in a paste would run them.
  - Normalise the line breaks as `rustyline` does. Remember the text of a long paste (`is_long_paste`) for the paths directly, which replaces the comparison of the line before and after in `LongPastes::start` and `finish` and the call in `hint`.
  - Test: feed key events to the state and compare the returned commands, for a short paste, a long one, control characters and keys outside of a paste.
- [ ] 2. Use a placeholder for more than 10 lines or more than 1000 characters (`crates/forge_main/src/shell/paste.rs`, `editor.rs`)
  - The limit is a function next to `is_long_paste`. The limit of 512 bytes for paths does not change, because it answers another question.
  - The numbers start at 1 for each prompt. The placeholders of the last prompt are forgotten when the next one starts, also after Ctrl+C.
  - Test: both limits at their border, and the numbers of two pastes.
- [ ] 3. Replace the placeholders when the line is sent (`normalize_result_text`, `editor.rs:191`)
  - Extend `LongPastes::wrap`: long visible texts stay as they are, then placeholders become their text, and only the rest gets `@[...]` around paths. The inserted text is not searched again, so a placeholder inside a paste stays text.
  - The line is trimmed before the replacement, so the pasted text keeps its spaces and line breaks at the ends.
  - A line that starts with a placeholder is a message, never a command: a log that starts with `/`, `:` or `!` must not run anything. The same holds for a line that starts with the complete text of such a paste, as after `/edit`.
  - The history already stores this result, so it holds the complete text. If a message starts with one of these signs, store it with a line break before it, and read a line that starts with a line break as a message. So it stays a message after a restart.
  - Tests: text around two pastes, a changed and an unknown placeholder, a placeholder inside a paste, paths inside and outside, a paste that starts with `!`, sent and recalled.
- [ ] 4. Keep the line breaks of `/edit <text>` (`crates/forge_main/src/model.rs:415`, `:655`)
  - `parse` splits the text at whitespace and `ui.rs:2940` joins it with spaces, so a paste would lose its lines. Take the text after the command instead, and accept a text that starts with a hyphen, such as a diff.
  - Test: `/edit` with several lines and with a leading hyphen.
- [ ] 5. Describe the placeholder and its limit in `docs/usage.md`, then run all checks (`quality_check.py`) and the trial below with `scripts/dev.sh --data` and a temporary directory

## Verification Criteria

In a terminal with real bracketed pastes and a local provider that records requests:

- The recorded prompt contains exactly the pasted text, with one paste, with several and with text around them
- A deleted, a changed and a typed placeholder send no pasted text
- A recalled prompt sends the complete text, also after a restart, and one that starts with `!` runs nothing
- `/edit` with a placeholder opens the complete text with its line breaks
- A paste of a few lines stays visible, and a dropped file path becomes `@[...]`

## Decisions

- **Collect the keys instead of changing `rustyline`:** its own handling of `BracketedPasteStart` reads and inserts the text in one step without a way to change it. The experiment confirmed the handler for `Event::Any`: 50 lines with tabs, control characters and emoji arrived unchanged, and cursor keys, undo, Ctrl+W, Ctrl+Y and Ctrl+R still worked.
- **A placeholder is plain text:** undo and moving it need no extra code.
- **Commands are read from what the user sees**, except for a visible paste, which works as today. A `/`, `:` or `!` that the user types before a placeholder makes a command, as it does before a visible paste today.

## Potential Risks and Mitigations

1. **The handler sees every key and could break one**
   Mitigation: it returns nothing outside of a paste; the trial covers cursor keys, Tab, Ctrl+K and Alt+Enter
2. **Ctrl+C or a lost end marker leaves a paste open**
   Mitigation: each prompt starts without an open paste
3. **Known limits**
   - Someone who types a placeholder exactly like one that is pasted in the same prompt gets its text; without such a paste it stays text.
   - `@[path]` inside a paste is still attached, as today.
   - After a restart, the paths of a recalled paste are attached, as today.
   - Spaces and empty lines at the very start and end of a prompt are lost on recall and in `/edit`, as today.
   - Escape sequences inside a paste are dropped, as today. DEL arrives as backspace and the controls U+0080 to U+009F are dropped, because `rustyline` does not tell them apart as keys.

## Alternative Approaches

1. Change the pasted text between reading and inserting: `rustyline` has no such hook (`read_pasted_text` is called inside `keymap.rs:1095`), so this needs a fork
2. Insert the text and replace it at the next key: the long text would stay on the screen until then
3. Draw the placeholder with the `Highlighter`: `rustyline` calculates the cursor from the real line, so it would be wrong
4. Mark placeholders with an invisible character to tell them from typed text: some terminals show such characters, and the case is rare
