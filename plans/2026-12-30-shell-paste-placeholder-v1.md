# Long pastes as a placeholder in ZSH and Bash

## Objective

A long paste on a line that starts with `:` appears in ZSH and Bash as `[Pasted text #1, 120 lines]`, as in the interactive mode, and the agent gets the complete text at its place. Source: [#400](https://github.com/aigentist/wissetty/issues/400).

## Out of Scope

- PowerShell, pasted images and the input while the agent works, as the issue says.
- Prompts longer than one argument of a process may be (128 KiB on Linux). They cannot be sent today either; such a paste stays visible.
- A line whose `:` the user removes: the shell gets the placeholder as it is.
- A prompt that itself contains the sign `␤` directly followed by a no-break space gets a line break there in plain Bash.
- Editing the number of one placeholder into that of another with the same number of lines gives the other text, as in the interactive mode. This can also be a text of an earlier prompt in the same shell.

## Status

- Done: tasks 1 to 6 and the documentation of task 7
- Next: trial by the user, then remove this plan and open the pull request
- Open questions: none

## Implementation Plan

- [x] 1. Add the optional option `--placeholder <number>` to `format` in `crates/forge_main/src/cli.rs:506` and its handler in `crates/forge_main/src/ui.rs:2521`. With it, a text for which `needs_placeholder` is true prints `placeholder(number, text)`; everything else prints as now. The function goes to `crates/forge_main/src/shell/paste.rs` with a unit test. An open shell with the old plugin still works, because the option is optional.
- [x] 2. ZSH, paste: `forge-bracketed-paste` in `shell-plugin/zsh/lib/bindings.zsh:25` passes the next number and, if the answer is a placeholder of that number, stores the placeholder and the complete text in two arrays and shows the placeholder.
  - It also does so directly after a word, where paths stay unwrapped as today.
  - Directly after `:` or `:command` it puts a space before the placeholder, because otherwise the line is no longer for Wissetty.
  - Line breaks at the end are part of the stored text and are not added to the line again.
- [x] 3. ZSH, use: one function replaces the placeholders of a text from left to right and never looks inside an inserted text. `forge-accept-line` in `shell-plugin/zsh/lib/dispatcher.zsh:86` reads the command from the visible line, then replaces them in the text of the action and in the history entry. `forge-edit-line` replaces them in the text for the editor. The screen keeps the placeholder.
- [x] 4. Bash, paste: the same in `_wissetty_format_paste` in `shell-plugin/bash/lib/bindings.bash:154`, which sets a variable instead of printing, because a subshell cannot store the text. Readline and `ble.sh` (`shell-plugin/bash/lib/blesh.bash:212`) both use it.
- [x] 5. Bash, use: the same function for `_wissetty_take_line`, `_wissetty_blesh_submit` (history), `_wissetty_dispatch` (text of the action) and `_wissetty_action_editor` (line of an editor key).
  - Plain Bash loads a history entry of several lines as separate entries in a new shell. `_wissetty_take_line` therefore saves a prompt as one line with `␤` and a no-break space for each line break. It and `_wissetty_on_edit` turn this pair back into line breaks, only on lines for Wissetty. A `␤` alone stays as it is. `ble.sh` and ZSH have their own format for this.
- [x] 6. Tests in a pseudo-terminal: Bash in `crates/forge_main/tests/bash/plugin.rs` and `blesh.rs`, ZSH in a new `crates/forge_main/tests/zsh_paste.rs`. Review the difference of the ZSH snapshot, then accept it. The CI covers Bash 4.4 and `ble.sh`. Try ZSH with zsh-autosuggestions and zsh-syntax-highlighting by hand.
- [ ] 7. Documentation: a short section in `docs/zsh.md` and `docs/bash.md` with the limits, corrected sentences in `docs/usage.md`, and a new record in `docs/decisions/`. Then remove this plan.

## Verification Criteria

- 11 pasted lines on a `:` line show a placeholder in both shells; 10 lines, a dropped file and a paste into `echo` look as today.
- Two pastes with text between them arrive complete and in order, with different numbers, also when a paste ends with a line break or follows `:sage` directly.
- A placeholder with a changed letter, a deleted one and one typed with normal spaces send no pasted text.
- A pasted text that contains a copy of a placeholder arrives unchanged.
- The history has the complete text and no placeholder. After a restart of the shell with an existing history file, the prompt is one entry and sends the same text, in ZSH, Bash and `ble.sh`. In Bash this also holds for a text with a `␤` and a line break, with Enter and with Alt+E.
- `:edit` and Alt+E open the complete text; if the editor fails after Alt+E, the line still works.
- `python3 .wissetty/skills/run-quality-check/scripts/quality_check.py` passes.

## Decisions

- The numbers count up in the whole shell session and the texts stay in memory until it ends. A line can come back after another prompt (`push-line`, undo, the history of a line that was not sent), and a number that is used again could then stand for another text. No hook at the start of a prompt is needed.
- The Rust code alone knows the limits and the form of the placeholder, so all inputs stay the same.
- Rejected for the history of Bash: a default for `HISTTIMEFORMAT`. In tests with Bash 4.4 and 5.2 it helped only if the history file already started with a timestamp.
- ZSH saves the history with `print -rs`. Without `-r` it changes backslashes, so pasted code came back damaged.
- Found in the trial, older than this change: in ZSH the up arrow skipped the prompt that was just sent, because `print -s` does not move the editor to the new end of the history. `forge-accept-line` now sets `HISTNO`.
- The command is read from the visible line, so a pasted text never chooses the action.

## Potential Risks and Mitigations

1. **`ble.sh`, old Bash or ZSH plugins handle the no-break spaces of the placeholder differently**
   Mitigation: the tests of task 6 run with each of them in the CI, the ZSH plugins are tried by hand.

## Alternative Approaches

1. Counting lines and characters in the shell scripts: the limits would exist three times.
2. Starting at #1 for every prompt: needs hooks in both shells and in `ble.sh`, and can send the wrong text.
