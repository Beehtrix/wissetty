# Name the right skill in the built-in command `github-pr-description`

## Objective

The built-in command `github-pr-description` tells the agent to use the skill `pull-request`. Wissetty has no such skill; the built-in one is called `github-pr-description`. The command must name that skill.

## Status

- Done: plan written, first review answered.
- Next: second review, then Task 1.

## Implementation Plan

- [ ] Task 1. In `crates/forge_services/src/commands/github-pr-description.md`, replace "using the pull-request skill" with "using the `github-pr-description` skill". Proof: extend `test_init_default_contains_builtin_commands` in `crates/forge_services/src/command.rs` with a new assertion that the prompt contains "`github-pr-description` skill". The test does not check the text today. Run it before the text is changed to see it fail.
- [ ] Task 2. Say in the row `github-pr-description` of the table "Built-in skills" in `docs/customization.md` that the built-in command of the same name uses this skill, and add one line to `docs/releases/v1.0.0.md` under "Editing and terminal". Proof: the `forge_ci` documentation tests pass for `docs/customization.md`; the line in the release notes is checked by reading, no test covers that file.
- [ ] Task 3. Remove this plan in the last commit before the merge. Proof: the workflow "Check Plans" passes.

## Verification Criteria

- The tests of `forge_services` and `forge_ci`, Clippy and the format check pass.
- The new assertion fails with the old prompt and passes with the new one.

## Potential Risks and Mitigations

1. **A user has their own skill `pull-request`, which the command used until now.**
   Mitigation: none in code. A user can replace the built-in command with a file of the same name; `docs/customization.md` describes this.

## Alternative Approaches

1. Rename the skill to `pull-request`: it would break the documented name and every place that uses it.
2. A test that compares all commands with all skills: there is one built-in command, and commands and skills live in different crates.

## Out of Scope

- The text of the skill `github-pr-description`.
- `{{parameters}}` and the way text after a command is passed on.
