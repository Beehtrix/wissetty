# Show command aliases in their own column in help

## Objective

Issue #129. `:help` in ZSH and Bash and `/help` in the interactive mode show the aliases of a command in their own highlighted column. Every listed command and alias works where it is shown.

Findings, the same for ZSH and Bash:

- Both dispatchers have the same branches. A test in `crates/forge_main/src/shell/mod.rs` already compares them.
- `:help` runs `wissetty list command`, which prints the list of the interactive mode. Tab (`select command`) and the check for unknown commands (`list commands --porcelain`) use the porcelain list. Both lists come from `AppCommand` in `crates/forge_main/src/model.rs`, so no script has to change.
- Aliases exist twice: in the clap attributes, which work, and as `[alias: …]` in ten descriptions, which are incomplete.
- `usage`, `exit`, `update` and `delete` have no branch in the dispatchers but are in both lists. Without text the plugins answer "not found". With text they make the name the active agent and send the text as a prompt.
- `rename` has a branch but is in neither list.
- The interactive mode has no `n`, `i`, `d` and `ask`. Clap skips `Delete`, so `/delete` is sent as an empty custom command.

## Out of Scope

- The keyboard shortcuts below the list, and the wording of the descriptions apart from the aliases.
- Making `/delete` work. It would delete the current conversation without a question.
- Searching for an alias with an argument, such as `:help cm`, and completing a typed alias such as `/cm` with Tab in the interactive mode. The open picker finds aliases.

## Status

- Done: issue, analysis, plan
- Next: task 1
- Open questions: none

## Implementation Plan

- [ ] 1. In `crates/forge_main/src/model.rs`, make clap the only source of the aliases. Mark the aliases to show as visible and leave `model-reset`, `mr`, `conversations`, `provider`, `provider-login`, `act` and `forge` hidden. Add the visible aliases `n`, `i`, `d` and `ask`. Give `act`, `plan` and `provider` the clap names that `name()` returns and keep the old names as aliases. Tests: every former name still parses to the same command; the four new aliases parse.
- [ ] 2. Add the field `aliases` to `ForgeCommand`, filled from the visible aliases of clap, and remove `[alias: …]` from the usage texts. One method returns the description with the aliases appended for the lists that are searched. Test: the aliases of `config` and the description of `config-model`.
- [ ] 3. Correct which commands are listed: `rename` in both places, `delete` in neither, and `usage`, `exit` and `update` only in the interactive mode. This concerns only the built-in commands: agents and custom commands stay in both lists as they are. Test: the built-in names listed for the plugins and for the interactive mode.
- [ ] 4. In `crates/forge_main/src/info.rs`, print the commands as three aligned columns with a header and the prefix `:` or `/`, the aliases in yellow. Other screens keep their output. Test: the full text for a few commands with none, one and two aliases, without colours.
- [ ] 5. In `crates/forge_main/src/ui.rs`, use the list for the plugins with `:` in `list command` and in the porcelain output, and the full list with `/` in the interactive mode. The porcelain rows of agents and custom commands do not change. Rows of built-in commands and the picker in `crates/forge_main/src/completer/command.rs` keep the alias in the description, so that a search finds it. Test: the picker row of a command with an alias.
- [ ] 6. In `crates/forge_main/src/shell/mod.rs`, compare the built-in commands listed for the plugins with the named branches of the dispatcher, without the `*` branch: each listed name and visible alias selects the same branch or agent, and each named branch has a listed command.
- [ ] 7. Update `docs/zsh.md`, `docs/bash.md`, `docs/usage.md` and `docs/releases/v1.0.0.md`.

## Verification Criteria

- `quality_check.py` passes for the workspace.
- With the built binary, `:help` in real ZSH and Bash sessions shows the new table, and `:usage now` answers "not found" without sending a prompt.
- `list commands --porcelain` keeps its columns `COMMAND`, `TYPE` and `DESCRIPTION`.

## Decisions

- Visible and hidden aliases of clap instead of a table of our own: the parser and the help cannot disagree.
- The rows `ask` and `plan` stay in the porcelain output, because Tab offers them as agents.
- `ask` is also added to the interactive mode: `:help` shows it as the alias of `sage`, and the same table must be true in both places.
- `/delete` is hidden instead of enabled, see Out of Scope.

## Potential Risks and Mitigations

1. **A custom command named `n`, `i`, `d` or `ask` no longer runs in the interactive mode**
   Mitigation: known limit, named in the release notes. The plugins already behave this way.
2. **`feat/powershell` and the work on #128 change some of the same files**
   Mitigation: separate branch and small changes; whoever merges second resolves the conflicts.

## Alternative Approaches

1. **Alias at the start of the description**: smaller, but the descriptions no longer line up.
2. **A fourth porcelain column**: the scripts read only the first two, but the picker would need its own layout.
