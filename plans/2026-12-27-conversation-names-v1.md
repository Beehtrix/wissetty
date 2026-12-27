# Same names for conversation commands in every mode

## Objective

Issue #142: all commands for a whole conversation start with `conversation-`, one command renames any conversation, and ZSH, Bash and the interactive mode know the same names. Every name that works today keeps working.

## Out of Scope

- `:commit preview` commits (issue #143, own pull request).
- `:model`, `:reasoning-effort` and their `:config-` variants stay separate: in the shells the first applies to the session, the second is saved.
- Other built-in commands of the interactive mode still send unexpected text after their name to the agent.

## Status

- Done: all tasks
- Next: review, then remove this plan
- Open questions: none

## Implementation Plan

- [x] 1. In `crates/forge_main/src/model.rs`, name `New`, `Clone` and `Compact` `conversation-new`, `conversation-clone` and `conversation-compact`, with the old names as visible aliases. Give `Sage` the alias `ask`, and make `act` and the aliases of `Login` and `ConfigReload` visible. Remove the special case for `ask` in `for_shell`. Proof: the parser and alias tests in the same file.
- [x] 2. In the same file, let `find` accept an alias when no command has that name, so that `/new <text>` does the same as before. Proof: a test that compares the old and the new name with text.
- [x] 3. Merge `Rename` into `ConversationRename` with the aliases `rename` and `rn`. A small type next to the enum decides from the words between the picker, the current conversation and a given one. `crates/forge_main/src/ui.rs` uses it in one handler. Proof: a test for all four forms.
- [x] 4. Let `Dump` accept `html` besides `--html`. Proof: parser test.
- [x] 5. In both `shell-plugin/*/lib/dispatcher.*`, add the names, merge the rename branches and add `act`. In both `actions/conversation.*`, merge the rename actions; in both `actions/core.*`, accept `--html`. Add `act` to the agent rows in `crates/forge_main/src/ui.rs`. Depends on 1 and 3. Proof: the dispatcher tests in `crates/forge_main/src/shell/mod.rs` and terminal tests in `crates/forge_main/tests/bash/plugin.rs`.
- [x] 6. Update `docs/zsh.md`, `docs/usage.md` and `docs/releases/v1.0.0.md`.

## Verification Criteria

- `quality_check.py` passes.
- In real ZSH, Bash and interactive sessions, the old and the new names do the same, and all four forms of rename act on the right conversation.
- `:help` shows every alias.

## Decisions

- The first word of a rename is an ID only in the UUID form with hyphens. Everything else is a name, so a mistyped ID becomes the name of the current conversation. The result is printed and can be corrected with another rename.
- An ID without a name is an error, because a conversation named after an ID is hardly ever wanted.
- Without an active conversation, a name alone is an error in the shells and starts a conversation in the interactive mode, as `rename` does today.

## Potential Risks and Mitigations

1. **A custom command or agent named `ask`, `act` or like a new name is hidden**
   Mitigation: the release notes say so, as for earlier aliases.
2. **Scripts read `list commands --porcelain` and expect the old names**
   Mitigation: the aliases are in the description, and the release notes name the change.
