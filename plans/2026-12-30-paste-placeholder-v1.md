# Show a Long Paste as a Placeholder

## Objective

In the interactive input, a long paste appears as `[Pasted text #1, 120 lines]`, so that the question around it stays easy to read and edit. The model, the history and `/edit` get the complete text. Issue [#390](https://github.com/aigentist/wissetty/issues/390).

## Out of Scope

- The shell plugins and pasted images (#386), as in the issue.
- The input for messages while the agent works: it is another widget (`crates/forge_main/src/live_input.rs`).
- Windows consoles: `rustyline` gets no bracketed paste there (`src/tty/windows.rs`).

## Status

- Done: analysis and a throwaway experiment with `rustyline` 19.0.0
- Next: review of the plan, then task 1
- Open questions: none

## Implementation Plan

- [ ] 1. Collect a paste before it reaches the line (`crates/forge_main/src/editor.rs:36-95`)
  - Bind one conditional handler to `Event::Any` instead of the one for `BracketedPasteStart`. From the start to the end of a paste it collects the characters and returns `Cmd::Noop`; at the end it returns one `Cmd::Insert` with the text or its placeholder. Outside of a paste it returns nothing, so that all keys work as today.
  - `rustyline` repeats an insertion after `ESC` with a digit (`keymap.rs:528`). If the repeat count is not 1, return `Cmd::Replace` with `Movement::ViFirstPrint`, which deletes nothing and inserts once. The experiment confirmed it, also on a second line and with undo.
  - An exact binding wins over `Event::Any`. Move Ctrl+K and Alt+Enter into the handler, otherwise the same characters in a paste would run them.
  - Normalise the line breaks as `rustyline` does. Remember the trimmed text of a visible long paste (`is_long_paste`) for the paths directly, and the exact text of a placeholder. This replaces the comparison of the line before and after in `LongPastes::start` and `finish` and the call in `hint`.
  - Test: feed key events to the state and compare the returned commands, for a short paste, a long one, control characters and keys outside of a paste.
- [ ] 2. Use a placeholder for more than 10 lines or more than 1000 characters (`crates/forge_main/src/shell/paste.rs`, `editor.rs`)
  - The limit is a function next to `is_long_paste`. The limit of 512 bytes for paths does not change, because it answers another question.
  - The numbers start at 1 for each prompt. The placeholders of the last prompt are forgotten when the next one starts, also after Ctrl+C. Their texts stay known like those of visible pastes, so that the paths of a prompt recalled in the same session are left alone as today.
  - Test: both limits at their border, and the numbers of two pastes.
- [ ] 3. Replace the placeholders when the line is sent (`normalize_result_text`, `editor.rs:191`)
  - Extend `LongPastes::wrap`: long visible texts stay as they are, then placeholders become their text, and only the rest gets `@[...]` around paths. The inserted text is not searched again, so a placeholder inside a paste stays text.
  - The line is trimmed before the replacement, so the pasted text keeps its spaces and line breaks at the ends.
  - A line that starts with a placeholder is a message, never a command: a log that starts with `/`, `:` or `!` must not run anything. A recalled prompt and one from `/edit` start a command as typed text does.
  - The history already stores this result, so it holds the complete text.
  - Tests: text around two pastes, a changed and an unknown placeholder, a placeholder inside a paste, paths inside and outside, a paste that starts with `!`.
- [ ] 4. Keep the line breaks of `/edit <text>` (`crates/forge_main/src/model.rs:415`, `:655`)
  - `parse` splits the text at whitespace and `ui.rs:2940` joins it with spaces, so a paste would lose its lines. If the text after `/edit` or `/ed` is long (`is_long_paste`), take it as it is, without Clap. Shorter text, `--help` and `--` work as today.
  - Test: several lines, a long text that starts with a hyphen, and a short text.
- [ ] 5. Describe the placeholder, its limit and the known limits below that a user can notice in `docs/usage.md`, each checked against the code. Then run all checks (`quality_check.py`) and the trial below with `scripts/dev.sh --data` and a temporary directory

## Verification Criteria

In a terminal with real bracketed pastes and a local provider that records requests:

- The recorded prompt contains exactly the pasted text, with one paste, with several and with text around them
- A deleted placeholder, a changed one and one typed without such a paste send no pasted text
- A recalled prompt sends the complete text, also after a restart
- A new long paste that starts with `!` and shows as a placeholder runs nothing
- `/edit` with a placeholder opens the complete text with its line breaks
- Cursor keys, Tab, Ctrl+K and Alt+Enter work as before
- A paste of a few lines stays visible, and a dropped file path becomes `@[...]`

## Decisions

- **By the user: `ESC` with a digit or `-` in a paste loses the digits after it** (`keymap.rs:481`). If they end the paste, the cursor stays before the inserted text. No fork of `rustyline`.
- **By the user: after a restart or a change in `/edit`, a paste is like typed text**, also with `!`, `/` or `:` at its start. The history gets no marker, so every recalled paste can start a command. The documentation says that such a log can run as a shell command.
- **Collect the keys instead of changing `rustyline`:** its own handling of `BracketedPasteStart` reads and inserts the text in one step without a way to change it (`keymap.rs:1095`). The experiment confirmed the handler for `Event::Any`, also with emoji, undo and Ctrl+R.
- **A placeholder is plain text:** undo and moving it need no extra code.
- **Commands are read from what the user sees.** A visible paste works as today: with `/review` or `!` at its start it is a command, with a path it is a message (test at `editor.rs:393`). A `/`, `:` or `!` typed before a placeholder works as before a visible paste today.

## Potential Risks and Mitigations

1. **Ctrl+C or a lost end marker leaves a paste open**
   Mitigation: each prompt starts without an open paste
2. **Known limits**
   - Someone who types a placeholder exactly like one that is pasted in the same prompt gets its text; without such a paste it stays text.
   - `@[path]` inside a paste is still attached, as today.
   - After a restart or a change in `/edit`, the paths of a paste are attached, as today.
   - Spaces and empty lines at the very start and end of a prompt are lost on recall and in `/edit`, as today, and in a message after `: ` with the experiment for messages while working (`live_input.rs:32`).
   - Escape sequences inside a paste are not kept, as today. DEL arrives as backspace and the controls U+0080 to U+009F are dropped, because of the key decoding (`keys.rs:27`).

## Alternative Approaches

1. Insert the text and replace it at the next key: the long text would stay on the screen until then
2. Draw the placeholder with the `Highlighter`: the cursor position would be wrong
3. Mark placeholders with an invisible character to tell them from typed text: some terminals show such characters, and the case is rare
