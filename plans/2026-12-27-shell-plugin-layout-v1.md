# One directory for each shell in shell-plugin

## Objective

Issue #131: every shell has its own directory in `shell-plugin/` with the same layout and the same file names, so that contributors see from the path which shell a file belongs to. What the program generates and installs does not change.

## Out of Scope

- `shell-plugin/powershell/`, which comes with #87 and already has this layout.
- Renaming the `_forge_*` functions of the ZSH plugin and sharing code between the shells.
- `crates/forge_app/src/fixtures/git_ls_files_many_extensions.txt`: a recorded list of files, not a reference.
- Known limit: a shell that loads `shell-plugin/forge.plugin.zsh` directly from a checkout must switch to `wissetty zsh setup`.

## Status

- Done: tasks 1 to 4
- Next: task 5
- Open questions: none

## Implementation Plan

- [x] 1. Move the ZSH files with `git mv` to `shell-plugin/zsh/`: `lib/`, `doctor.zsh`, `keyboard.zsh`, and `forge.setup.zsh` and `forge.theme.zsh` as `setup.zsh` and `theme.zsh`. Rename `forge.setup.bash` and `forge.theme.bash` in `shell-plugin/bash/` to `setup.bash` and `theme.bash`. Change the paths in `crates/forge_main/src/shell/spec.rs:6-83` in the same commit, including the one of `ZSH_PLUGIN_LIB`. The content of the scripts stays the same, except for the comment in `shell-plugin/bash/lib/dispatcher.bash:98`, which names the old path of the ZSH dispatcher; the generator leaves comments out. Proof: the snapshots do not change, and the comparison in the verification criteria.
- [x] 2. Delete `shell-plugin/forge.plugin.zsh`. The program does not embed it, and it is a second, incomplete list of the modules. Change the module comment in `crates/forge_main/src/cli.rs:6`, to name `shell-plugin/zsh/`.
- [x] 3. Add `ps1` to the file types that `test_removed_hosts_stay_out_of_the_sources` in `crates/forge_ci/tests/guard.rs:65` reads, so that the PowerShell scripts are checked once #87 is merged.
- [x] 4. Update `shell-plugin/README.md` to describe the layout. Add decision record 0009 (the PowerShell branch uses this number too; the branch that is merged second takes the next one) with its row in `docs/decisions/README.md`: the ZSH scripts move to `shell-plugin/zsh/`, against one rejected item of 0006. Note this at that item of 0006, which stays in force: a test allows no other status.
- [ ] 5. Run all checks of `run-quality-check`, then remove this plan.

## Verification Criteria

- `wissetty zsh plugin`, `wissetty zsh theme`, `wissetty bash plugin` and `wissetty bash theme`, built before and after the change, print the same bytes. The setup blocks, the doctor and the keyboard scripts are pure renames in git.
- No snapshot changes.
- `shell-plugin/` contains only `README.md` and one directory for each shell.
- Outside the recorded fixture, the decision records and this plan, nothing refers to the old paths.

## Decisions

- The file names of the PowerShell branch, without the prefix `forge.`, apply to all shells.
- The branch starts from `main`, not from the PowerShell branch, so that neither waits for the other.

## Potential Risks and Mitigations

1. **Open branches change the moved files**
   Mitigation: git follows renames of unchanged files, so edits in `lib/` merge. The branch that is merged second has to adjust the paths in `spec.rs`, the README and the number of its decision record by hand.
