# 0027: Experiments are switched in a list and end without their setting

- **Date:** 2026-12-30
- **Status:** in force
- **Source:** [#355](https://github.com/aigentist/wissetty/issues/355)

## Decision

All experiments are entries of the enum `Experiment` in `crates/forge_domain/src/experiment.rs`. `/experiments`, `:experiments` and `wissetty experiments` show them, and `Enter` switches one entry and saves it at once.

The release that ends an experiment removes its entry and its field in the configuration. Its code then always runs, or is removed too. `ENDED_EXPERIMENTS` names it with the version and what happened, and so do the release notes. This entry is deleted by hand after the next minor release. The name of an ended setting is never used again. If a permanent feature can still be turned off, that is a new setting with a new name.

## Reasons

- Every command that saves a setting writes all of them, so most files contain `false` for experiments that nobody turned off. A new default would not reach these users, and the file does not tell whether the user chose the value.
- Unknown settings and variables are ignored, so an old one causes no error.
- An old `false` under a name that is used again would silently turn off something else.
- A variable wins over the file. The list names it and does not switch such an experiment, because the change would have no effect.

## Rejected

- **A list with checkboxes that is confirmed once:** the multi-select cannot start with selected entries or confirm an empty selection.
- **Changing only the default to `true`:** see the first reason.
- **A version check that hides ended experiments:** more code than deleting a line.
- **Reloading the agents only for experiments that change their tools:** a rule for each experiment is easy to forget, and a reload is cheap.
