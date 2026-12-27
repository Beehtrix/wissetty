# Name the delete and dump commands after the conversation

## Objective

Issue #130. In ZSH and Bash, `:conversation-delete` (alias `:delete`) and `:conversation-dump` (aliases `:dump`, `:d`) work, and Tab offers `:forge`. The interactive mode knows the same new names, because all lists come from `AppCommand` in `crates/forge_main/src/model.rs`.

Findings: `:delete` is listed but has no branch in either dispatcher, so it must be written, not only renamed. `:forge` already works in both dispatchers; only its row in `list commands --porcelain`, which Tab uses, is missing. `conversation delete` reports success for a conversation of another directory, although it removes nothing.

## Out of Scope

- The alias column of `:help` (#129), and PowerShell, whose plugin is not on `main`.
- Renaming `:rename`, `:clone` or `:copy`, and the CLI commands `wissetty conversation delete` and `dump`.

## Status

- Done: issue, plan, tasks 1 to 8, review by Codex (GO in round 3), all quality checks, real ZSH, Bash and interactive sessions
- Next: pull request; before the merge remove this plan
- Open questions: none

## Implementation Plan

- [x] 1. Create the branch `feat/conversation-command-names` from `main` in its own worktree, so that the uncommitted work on #128 stays untouched. Commit this plan to `plans/` first.
- [x] 2. In `crates/forge_main/src/model.rs`, name the commands `conversation-delete` and `conversation-dump` in clap and in `name()`, with the aliases `delete` and `dump`. `d` stays a plugin alias; #129 adds it here. Remove the clap `skip` of `Delete` and give it an optional ID. Name the aliases in the usage texts. Tests: old and new names parse to the same command, with and without `--html` or an ID.
- [x] 3. In `delete_conversation` of `crates/forge_repo/src/conversation/conversation_repo.rs`, return an error when no row was removed, and keep the workspace filter. Make the existing cross-workspace test use two repositories with different workspace IDs and one pool: the foreign delete fails and the owner still reads the row.
- [x] 4. In `crates/forge_main/src/ui.rs`, let the interactive command take the ID or open the picker, check that the conversation exists, and ask with `ForgeWidget::confirm`, default no. After the active conversation is deleted, start a new one with `on_new`.
- [x] 5. In `commands_porcelain` in the same file, add the row `forge` of type agent beside `ask` and `plan`. Check with the built binary.
- [x] 6. In both `shell-plugin/lib/dispatcher.zsh` and `shell-plugin/bash/lib/dispatcher.bash`, use the branches `conversation-dump|dump|d` and `conversation-delete|delete`. The existing test in `crates/forge_main/src/shell/mod.rs` compares both files.
- [x] 7. Add the delete action to `conversation.zsh` and `conversation.bash`: ID or picker, question on `/dev/tty` with default no, then `conversation delete <id>`. Only on success, clear the current or previous conversation variable that holds this ID. Tests in `crates/forge_main/tests/bash/plugin.rs`: confirmed, declined, failed, and `:dump` and `:conversation-dump` make the same call. Check ZSH by hand and update its snapshot.
- [x] 8. Update `docs/zsh.md`, `docs/usage.md`, `docs/security-and-privacy.md`, `docs/releases/v1.0.0.md` and the entry in `docs/troubleshooting.md` about deleting from the wrong directory.

## Verification Criteria

- `quality_check.py` passes for the workspace.
- In real ZSH and Bash sessions, a declined `:delete` keeps the conversation, and a confirmed one removes it. After the active conversation is deleted, the next prompt starts a new one.
- Deleting a conversation of another directory fails and keeps the active conversation.
- `:dump`, `:d` and `:conversation-dump` write the same kind of file.

## Decisions

- `:delete` without an ID opens the picker, like `:clone` and `:conversation-rename`.
- Deleting always asks, because it cannot be undone.
- Extra arguments, as in `/conversation-delete a b`, start a request like with every other built-in command. The parser did this before; it is not changed here.

## Potential Risks and Mitigations

1. **#129 plans to hide `delete` and `forge`**
   Mitigation: merge this first, then correct tasks 1 and 3 of that plan.
2. **#128 changes the same conversation files**
   Mitigation: whoever merges second resolves the small conflicts.
