# Try a development build by hand from any worktree

## Objective

A developer changes anything in Wissetty together with an agent. While the agent goes on with fixes in a worktree, the developer opens a second terminal and tries the current state by hand, interactively or in a shell, with one short command and without touching their real Wissetty data.

- `scripts/dev.sh`: interactive mode
- `scripts/dev.sh zsh` or `bash` or `pwsh`: a clean shell with the plugin of this build; `exit` ends the trial
- `--no-build`: use the last successful build, for example while the code of the agent does not compile
- `--data DIR`: another data directory, for an agent or to try a first start

The script builds the worktree that contains it and starts in the current directory.

## Out of Scope

- The startup files of the user: a clean shell cannot reach the real data or the installed version by accident. Conflicts with other shell plugins are not visible.
- Copying settings or keys, a stand-in model, ready scenarios, a new skill, Windows.
- Isolation of the system: tools and hooks of the tried build really run. `wissetty setup` and `config migrate` also write outside the data directory; try them with a temporary `HOME`.
- `--no-build` with `pwsh` after a build without the feature `powershell`: the plugin is missing, so the script stops with a message.

## Status

- Done: tasks 1 to 3. The verification criteria were tried on Linux in zsh, bash, pwsh 7.4 and the interactive mode. The missing plugin file was reproduced before the change of `build.rs`.
- Not tried: macOS, and the manual from a fresh clone with a real login
- Next: the developer tries the script, then remove this plan and open the pull request
- Open questions: none

## Implementation Plan

- [x] 1. Add `scripts/dev.sh` (Bash).
  - Run `cargo build`, for `pwsh` with the feature `powershell`; stop with the error of Cargo when it fails. Every worktree has its own `target`, as today, so `--no-build` finds the build of the same worktree. The script passes `--target-dir` with that directory, so that a `CARGO_TARGET_DIR` of the user does not change this.
  - Copy the program to a temporary directory for this start and remove it at the end. A build of the agent or a second trial then never changes a running trial, also not in a shell, where every `:` command starts the program again.
  - Remove all inherited `WISSETTY_*` and `FORGE_*` variables, because several of them name files of the real installation. Then set `WISSETTY_CONFIG` to `~/.wissetty-dev` or the absolute path of the directory of `--data`, `WISSETTY_BIN` to the copy, and put the directory of the copy first in `PATH`, so that a plain `wissetty` in the shell is the tried build too. All worktrees share this directory, so the developer logs in once.
  - Start zsh with a temporary `ZDOTDIR`, bash with `--rcfile` and pwsh with `-NoProfile`. The temporary startup file puts the copy first in `PATH`, keeps the shell history in the temporary directory, so that the real history files stay unchanged, and loads the plugin and theme from the copy by its absolute path.
  - Print the data directory before the start.
- [x] 2. In `crates/forge_main/build.rs`, watch `shell-plugin/`, so that a new plugin file is part of the next build.
- [x] 4. After the first trial of the developer: `--reset` empties `~/.wissetty-dev` except the login, never a directory of `--data`. The version of a development build names the branch and commit, only where it is shown locally. The number of a pull request is left out, because it needs a request to GitHub and does not exist yet during most trials.
- [x] 3. Write the manual for contributors, `docs/development.md`: first start and login, interactive mode and each shell, working next to an agent, `--no-build` and `--data`, a trial in another project, deleting the trial data, and the limits. Link it from `CONTRIBUTING.md` and `docs/README.md`. In `AGENTS.md`, add two lines: after a change that users can see, tell the developer the exact command and what to look at; for own trials use `--data` with a temporary directory, never the real data.

## Verification Criteria

- With a trial open in zsh and in bash, a new build and a second trial do not change what `:` commands run in the first one.
- With code that does not compile, `--no-build` starts the last build.
- With a temporary `HOME` that contains a made-up `.wissetty` and startup files that set `WISSETTY_CONFIG` and `WISSETTY_BIN`, a trial leaves the made-up directory and the shell history files unchanged, and `command -v wissetty` shows the copy.
- A file added to a plugin's `lib` after a build is in the output of `wissetty zsh plugin` after the next build.
- In pwsh, a command is saved in the temporary history and the plugin can use it as context.
- A contributor who only follows the manual gets from a fresh clone to a running trial in the interactive mode and in a shell.
- The quality check passes.

## Potential Risks and Mitigations

1. **Branches with different migrations share the trial data**
   Mitigation: the data is only for trials; delete the directory or use `--data`.
2. **Developer and agent edit the same files**
   Mitigation: start the script from another directory when the trial shall change files.

## Alternative Approaches

1. Only a skill: every trial by hand would need an agent.
2. Data per worktree: needs a login or a copy of keys for every worktree.
3. The user's startup files: they can point the trial to the real data and need code to prevent it.
