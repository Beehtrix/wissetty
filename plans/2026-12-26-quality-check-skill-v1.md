# A skill that runs the quality checks of this repository

## Objective

An agent or person working on this repository runs the same formatter, linter, test and licence checks as the CI with one command, and gets a short, complete list of failures instead of thousands of lines. The checks never change a file. This replaces the project command `check`, which runs `cargo insta test --accept --unreferenced=delete` and therefore accepts changed snapshots and deletes unused ones.

## Out of Scope

- The command `check` in `wissetty-extras`.
- The other CI jobs: coverage figures, the ZSH prompt benchmark, the separate Bash version matrix and macOS Bash job, the skill tests on macOS and Windows, `cargo audit`. The skill names them as not covered.
- Fixing what the checks report.
- User documentation and release notes: nothing changes for users of the application. `docs/customization.md:179` and `docs/zsh.md:45` use `check` only as an example of a user's own command.

## Status

- Done: nothing yet
- Next: task 1
- Open questions: none

## Implementation Plan

- [ ] 1. Add `.wissetty/skills/run-quality-check/scripts/quality_check.py`, Python standard library only, next to the skills that are already there.
  - Arguments: nothing for all checks, or one or more of `fmt`, `clippy`, `clippy-strings`, `test`, `licenses`. `-p <crate>` limits `test`.
  - The commands follow the CI, without the parts that change files: `cargo +nightly fmt --all --check`; the two clippy calls of `.github/workflows/autofix.yml` without `--fix --allow-dirty` and with `--locked`; `cargo test --locked --workspace --all-features --no-fail-fast`, the local equivalent of the coverage job in `.github/workflows/ci.yml`; `cargo deny --locked check licenses sources` from `.github/workflows/licenses.yml`.
  - Every command runs from the root of the repository, with an empty standard input, `CI=1`, `INSTA_UPDATE=no`, the `RUSTFLAGS=-Dwarnings` of both workflows, and `INSTA_PENDING_DIR` set to an empty directory below the temporary one. Without the last one, Insta deletes an existing `.snap.new` file when its snapshot matches. All other `INSTA_*` variables of the caller are removed, because some of them overrule `INSTA_UPDATE`. With `CI=1` the test in `crates/forge_config/tests/schema.rs:15` and the workflow tests compare the generated files instead of writing them.
  - The checks run one after another, because they share the build directory. A failed check does not stop the next one.
  - The complete output of each check goes to its own file in a new temporary directory outside the repository.
- [ ] 2. In the same script, print one JSON object to standard output, and nothing else there. Depends on task 1.
  - For all: `status`, `passed` with only the names of the checks that passed, and `failures`. For each failure: `name`, `status` (`failure`, or `error` when the tool is missing or cannot run), `exit_code`, `summary`, `issues`, `log`. The log starts with the command.
  - An issue has `file`, `line`, `code`, `message` and, for tests, `test`, as far as they are known. Clippy problems come from `--message-format=json`; a problem reported for several targets appears once. For tests: the names of failed tests with the place and text of the panic. For the formatter: the files.
  - Before a check, `--version` of its tool (`cargo +nightly fmt`, `cargo +nightly clippy`, `cargo deny`, `cargo`) shows whether it is there; if not, the status is `error`. After that the exit code of the check decides, never the parser. A failed check without a recognised issue says so.
  - Wissetty cuts the output of a command to 500 characters per line and to the first and last 100 lines (`docs/configuration.md:100`). The report stays below both, measured on the finished text: every value is shortened to fit, one line per issue, at most 20 issues per check, and the number of the rest. Every failed check and its full log path are always there.
  - The script ends with 0 when all checks passed, 1 when one failed and 2 when one could not run or the arguments are wrong.
- [ ] 3. Add tests for the script in `.wissetty/skills/run-quality-check/scripts/test_quality_check.py` with `unittest`. Fake `cargo` programs in a temporary directory print recorded output. Cases: all pass; formatter, clippy and test failures; compile error in the tests; failure without a recognised issue; `cargo` missing, and `cargo` present without `cargo deny`; several failures in one run, with the passed checks only by name in `passed`; many long issues in all checks within the output limits; the arguments and environment that `cargo` receives. Depends on tasks 1 and 2.
- [ ] 4. Add `.wissetty/skills/run-quality-check/SKILL.md`: when to use it, the call, how to read the result, and these rules: report failures as they are; do not edit files or accept snapshots to make a check pass; look into the log only when the issue is not enough; say which checks did not run. Name the CI jobs it does not cover, and how to run it within the limit of 300 seconds per tool call: single checks, a higher `tool_timeout_secs`, or a terminal.
- [ ] 5. Remove `.wissetty/commands/check.md` and the test `test_parse_builtin_commands` in `crates/forge_services/src/command.rs`, the only code that reads that file. The command is not built in; the real one is covered by `test_init_default_contains_builtin_commands` in the same file.
- [ ] 6. In `AGENTS.md`, section `Verification`, name the script as the way to check a change, and replace the unconditional `cargo insta test --accept`: look at a changed snapshot first and accept it only when the change is intended.
- [ ] 7. Run the new script on this repository, then with one deliberate formatting error, one lint error and one failing test in turn, and undo them. Pass a report with many long issues through the shell tool of Wissetty and parse what the model gets. Remove this plan in the last commit.

## Verification Criteria

- On a clean tree the script ends with 0, prints one valid JSON object with the status `success` and an empty list `failures`, and `git status` shows no change. Build output in `target/` is allowed.
- Each deliberate error is reported with its file or test name, the exit code is 1, and the other checks still run.
- A changed snapshot makes the check `test` fail; no `.snap` file changes. No `.snap.new` file appears, and one that was there before next to a matching snapshot keeps its content.
- `python3 -m unittest` passes for the new test file, and the tests of `forge_services` pass.
- The project command and the test that reads it are gone.

## Decisions

- A script, not only instructions: the result is the same every time and no failure is lost in a summary written by a model.
- Python, because it reads JSON without further tools.
- The skill replaces the command.

## Potential Risks and Mitigations

1. **The commands in the script and in the CI drift apart**
   Mitigation: known limit. The script has them in one table with the workflow file each comes from; the CI still decides.
2. **The text output of `cargo test` changes in a later Rust version**
   Mitigation: the exit code decides the status, and an unrecognised failure points to the log.
3. **A full run takes several minutes**
   Mitigation: the skill tells the agent to run a single check or crate while working and all checks at the end.
