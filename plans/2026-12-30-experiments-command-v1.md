# Manage experimental features with `:experiments`

## Objective

Issue #355. Users see every experimental feature with its description and state, and turn it on or off without editing the configuration file. `:experiments` in ZSH, Bash and PowerShell, `/experiments` in the interactive mode and `wissetty experiments` open the same list. An experiment that a release made permanent or removed stays visible for a while with a note.

## Out of Scope

- Settings that are not experiments, and settings per project or session.
- Other Wissetty sessions that are already running.
- Keeping comments in the configuration file: every command that saves a setting already rewrites the file.
- A message at the start about ended experiments.
- Ending one of the two current experiments. Both stay as they are.

## Status

- Done: tasks 1 to 8, with the checks and the trials by hand in the interactive mode, ZSH and Bash. PowerShell is not installed here, so only its snapshot was checked.
- Next: the pull request. Before the merge, remove this plan.
- Open questions: none

## Implementation Plan

- [x] 1. Add `crates/forge_domain/src/experiment.rs` with the enum `Experiment` (`ForkSubagent`, `AskUser`), which can be iterated and returns the name, the description and the setting of each entry. The same file has the struct `EndedExperiment` (name, built in or removed, version, note) and the constant list of ended experiments, which is empty for now. The texts are those of the table in `docs/experimental/README.md`.
- [x] 2. In `crates/forge_config/src/config.rs`, add methods that read and set the field of an `Experiment`, each with a match over all entries, so that the compiler reports a missing one. Add a method in `reader.rs` that returns the name of the environment variable that sets an experiment, found without regard to upper and lower case and with `WISSETTY_` before `FORGE_`, as `read_env` does.
- [x] 3. Add `ConfigOperation::SetExperiment` with the experiment and the new state. Handle it in `apply_config_op` in `crates/forge_infra/src/env.rs` and in the test double in `crates/forge_services/src/app_config.rs`. In `update_config` in `crates/forge_api/src/forge_api.rs`, reload the agents for it too, because `crates/forge_repo/src/agent.rs` adds the tool `ask_user` when agents are loaded. Let `cached_config` in `crates/forge_infra/src/env.rs` use `ForgeConfig::read()`: today the first save in a session drops the values from the old `.config.json`, for example the model.
- [x] 4. Add `crates/forge_main/src/experiments.rs`, which turns the configuration, the variables and the ended experiments into the rows of the list: state, name and description, then `(set by <variable>)` where it applies. Ended entries come last as `[built in]` or `[removed]` with version and note.
- [x] 5. In `crates/forge_main/src/ui.rs`, add `on_experiments`: read the configuration again, show the rows with a picker that uses `preview_if_cut`, so that a narrow terminal shows the full text of the selected row, and on Enter save the opposite state and show the list again with the same row selected. Enter on an ended entry or one set by a variable changes nothing; its row says why. Esc ends. Update the configuration that the UI holds, so that `/config` shows the new state. If stdin or stderr is not a terminal, print the rows and end.
- [x] 6. Add `TopLevelCommand::Experiments` in `cli.rs` and `AppCommand::Experiments` in `model.rs`, with the reserved name, and connect both to `on_experiments`.
- [x] 7. Add `experiments` to the dispatchers and `lib/actions/config.*` of the ZSH, Bash and PowerShell plugins, in the way of `hooks-edit`, and accept the changed plugin snapshots after a look at the difference.
- [x] 8. Update `docs/cli.md`, `docs/usage.md`, `docs/zsh.md`, `docs/bash.md`, `docs/powershell.md`, `docs/configuration.md` and `docs/experimental/` (how to switch, and the two ways an experiment ends). Add the rules for ending an experiment as `docs/decisions/0027`. No file for the next release notes exists on `main`; if one exists before the merge, add the command there.

## Verification Criteria

- Unit tests cover: the setting names of all experiments match fields of the configuration; reading and setting each experiment; the variable that sets an experiment, for both prefixes; the operation; the rows for on, off, set by a variable, built in and removed.
- A configuration with a setting that no longer exists still loads (existing test `test_removed_options_in_existing_config_are_ignored`).
- Commands `/experiments` and `wissetty experiments` are parsed, and all three shell plugins start the command.
- By hand in tmux with a temporary data directory: switch both experiments on and off, close with Esc, and start again; the state stays. In one session, turn on `ask_user` and see the tool in the next request without a restart.
- With `WISSETTY_ASK_USER=true`, the row names the variable and Enter leaves the file unchanged. With stdin from `/dev/null`, the command prints the list, ends and leaves the file unchanged.
- The full script of `run-quality-check` passes.

## Decisions

- Enter switches one entry and saves it at once. The multi-select cannot start with selected entries or confirm an empty selection.
- To make an experiment permanent, its field and its entry in `Experiment` are removed and the code always runs. Changing only the default would not reach users whose file has `false`, and every save writes all settings. Unknown settings are ignored, so old files and variables cause no error. The release notes name every experiment that ended.
- If a permanent feature can still be turned off, that needs a setting with a new name. Names of ended settings are not used again.
- An entry in the list of ended experiments is removed by hand after the next minor release. No version check in the code.

## Potential Risks and Mitigations

1. **Another branch adds a third experiment at the same time**
   Mitigation: whoever merges second adds one enum entry; the matches do not compile without it after that.
2. **A variable in a project `.env` file sets an experiment**
   Mitigation: these files are loaded into the environment before the list is made, so the row names the variable too.

## Review

- Rejected: reload the agents only for `AskUser`. A rule per experiment is more code and easy to forget for the next one; a reload is cheap.

## Alternative Approaches

1. Only `:experiments on <name>` without a list: less code, but users would still need to know the names.
