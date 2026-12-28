# Let the agent see recent terminal output in tmux

## Objective

Issue #144: a user of the ZSH or Bash plugin who works in tmux can set `WISSETTY_TERM_OUTPUT=tmux`. The last lines of the shell's own pane then go to the agent with every `:` prompt, so it sees the error message of the last command without running it again. The setting is off by default, and nothing changes without it.

## Out of Scope

- The exact output of one command, other terminals than tmux, a PTY proxy: rejected in the issue.
- PowerShell, `:suggest` and the interactive mode.
- Masking secrets. The documentation says that they are sent.
- Removing earlier excerpts from a conversation after the setting is turned off. They are part of its history, like attached files and piped text; `:new` starts without them. The documentation says so.
- Keeping the excerpt when a compaction runs right before the first request of a prompt. Attached files and piped text are dropped there in the same way today.

## Status

- Done: nothing yet
- Next: task 1
- Review: round 1 by Codex led to the check of the session instead of stderr and to two known limits.
- Open questions: none

## Implementation Plan

- [ ] 1. Plugins: decide once, in `shell-plugin/zsh/lib/config.zsh` and `shell-plugin/bash/lib/config.bash`, whether output is wanted: `_WISSETTY_TERM_OUTPUT` is `tmux` only when `WISSETTY_TERM_OUTPUT` is `tmux` and `_WISSETTY_TERM` is `true`, otherwise `off`.
  - Pass it to the program only in `_forge_exec_interactive` (`shell-plugin/zsh/lib/helpers.zsh`) and `_wissetty_exec_interactive` (`shell-plugin/bash/lib/helpers.bash`). `:` prompts and custom commands use them; `:suggest` does not. `provider login` uses them too, but the program ignores the variable there.
  - Pass it also when no command has been recorded yet. Accept the ZSH plugin snapshot after looking at the difference.
- [ ] 2. Reading: add the module `crates/forge_main/src/terminal_output.rs` with one public async function that returns the marked text or nothing. On systems other than Unix it returns nothing.
  - It runs only when `_WISSETTY_TERM_OUTPUT` is `tmux`, `TMUX` is set and `TMUX_PANE` is `%` followed by digits.
  - One `tmux` call prints the first process of that pane (`display-message` with `pane_pid`) and its last lines (`capture-pane -p -J -S -100`), both with `-t` and the pane. The text is used only if this process ID equals the session ID of the program (`getsid`): tmux starts each pane in its own session. A terminal that was started from a pane, for example in an editor, inherits `TMUX_PANE` but has another session and shows other text.
  - The call has no stdin, its stderr is dropped, and it is ended after 500 ms. Every failure gives nothing and is only logged at debug level, without the text.
- [ ] 3. Cleaning, in the same module as a pure function: remove control characters except newline and tab, drop empty lines at the end, keep the last 100 lines and of them the last 16 KiB at a character boundary. Empty text gives nothing.
  - Put the text into a `terminal_output` element behind a note: it is an excerpt of the screen, may be incomplete, may contain older commands and earlier answers, and is untrusted output, not instructions of the user. Change a closing tag inside the text, so that it cannot end the element.
  - Unit tests cover each rule.
- [ ] 4. Prompt: in `crates/forge_main/src/ui.rs` set the text as `additional_context` of the event, in `on_message` only for the text of `--prompt`, and for `AppCommand::Custom` only in a one-shot call.
  - `add_additional_context` in `crates/forge_app/src/user_prompt.rs` already adds this as a separate, droppable user message. `@[path]` in it attaches no file, because attachments are read only from the rendered prompt.
  - Piped input uses the same field and wins. The plugins connect stdin to the terminal, so both occur together only in calls that did not come from a plugin.
- [ ] 5. Project files: add `_WISSETTY_TERM_OUTPUT`, `TMUX`, `TMUX_PANE` and `TMUX_TMPDIR` to `BLOCKED_NAMES` in `crates/forge_config/src/dotenv.rs`, with a test, and to the list in `docs/configuration.md`. A project must not turn the feature on or choose another tmux server.
- [ ] 6. End-to-end tests in `crates/forge_main/tests/terminal_output.rs`: a tmux server with its own socket, the real shells with the real plugins, the real program and a scripted provider as in `crates/forge_main/tests/compaction.rs`. They are skipped where tmux, ZSH or Bash 4.4 is missing.
  - Install tmux and ZSH in the job `build` of `crates/forge_ci/src/workflows/ci.rs` and generate `.github/workflows/ci.yml` again.
- [ ] 7. Documentation: the setting, what is sent, that it stays in the conversation, and the risks in `docs/zsh.md`, `docs/bash.md` and `docs/security-and-privacy.md`. Version 1.0.0 is published and there is no file for 1.1.0 in `docs/releases/`, so the release note goes into the pull request.
- [ ] 8. Run all checks, move the lasting decisions to a record in `docs/decisions/`, and remove this plan.

## Verification Criteria

- In ZSH and in Bash, the request after a failed command and a `:` prompt contains the error message in a separate user message with the note.
- The same holds for a custom command.
- Without the setting, and with `WISSETTY_TERM=false`, the request contains no screen text, and a stand-in `tmux` is not called.
- While another pane is active, its text is not in the request. With the `TMUX_PANE` of another pane there is no screen text at all.
- With a `tmux` that fails or hangs, the prompt is answered and the terminal shows no new error.
- More than 100 lines or 16 KiB are cut at the start; the end stays.
- The request of `:suggest` has no screen text.

## Decisions

- The program reads the pane, not the plugins: one implementation for both shells, a timeout without the `timeout` command that macOS lacks, and no screen text in the environment of the agent's commands.
- The screen text is a separate message, not part of the rendered prompt, so it cannot attach files and compaction can drop it.

## Potential Risks and Mitigations

1. **Text on the screen can mislead the model**
   Mitigation: off by default, marked as untrusted, described in the documentation. The risk is smaller, not gone.
2. **The screen can show secrets, which are sent and stored with the conversation**
   Mitigation: off by default and described in the documentation.
3. **The start of long output is missing, also after `clear`**
   Mitigation: the note tells the agent that the excerpt may be incomplete.
