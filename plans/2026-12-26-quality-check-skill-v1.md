# A skill that runs the quality checks of this repository

## Objective

An agent (or a person) that works on this repository runs the same formatter, linter, test and licence checks as the CI with one command, and gets a short, complete list of failures instead of thousands of lines. The checks never change a file. This replaces the project command `check`, which runs `cargo insta test --accept --unreferenced=delete` and therefore accepts changed snapshots and deletes unused ones, so a regression can pass.

## Out of Scope

- The command `check` in `wissetty-extras`.
- The other CI jobs: coverage figures, the ZSH prompt benchmark, the separate Bash version matrix and macOS Bash job, the skill tests on macOS and Windows, `cargo audit`. The skill names them as not covered.
- Fixing what the checks report. The skill only reports; fixing is a separate request.
- User documentation and release notes: nothing changes for users of the application. `docs/customization.md:179` and `docs/zsh.md:45` use `check` only as an example of a user's own command.

## Status

- Done: nothing yet
- Next: task 1
- Open questions: none

## Implementation Plan

- [ ] 1. Add `.wissetty/skills/run-quality-check/scripts/quality_check.py`, Python standard library only, next to the skills that are already there.
  - Arguments: nothing for all checks, or one or more of `fmt`, `clippy`, `clippy-strings`, `test`, `licenses`. With `test`, `-p <crate>` limits the tests to a crate.
  - The commands follow the CI, without the parts that change files: `cargo +nightly fmt --all --check`; the two clippy calls of `.github/workflows/autofix.yml` without `--fix --allow-dirty` and with `--locked`; `cargo test --locked --workspace --all-features --no-fail-fast`, the local equivalent of the coverage job in `.github/workflows/ci.yml`; `cargo deny --locked check licenses sources` from `.github/workflows/licenses.yml`.
  - Every command runs from the root of the repository, with an empty standard input, `CI=1`, `INSTA_UPDATE=no`, the `RUSTFLAGS=-Dwarnings` of both workflows, and `INSTA_PENDING_DIR` set to an empty directory below the temporary one. Without the last one, Insta deletes an existing `.snap.new` file when its snapshot matches. With `CI=1` the test in `crates/forge_config/tests/schema.rs:15` and the workflow tests compare the generated files instead of writing them.
  - The checks run one after another, because they share the build directory. A failed check does not stop the next one.
  - The complete output of each check goes to its own file in a new temporary directory outside the repository.
- [ ] 2. In the same script, print one JSON object to standard output, and nothing else there. Depends on task 1.
  - For all: `status`, `passed` with only the names of the checks that passed, and `failures`. For each failure: `name`, `status` (`failure`, or `error` when the tool is missing or cannot run), `exit_code`, `summary`, `issues`, `log`. The log starts with the command.
  - An issue has `file`, `line`, `code`, `message` and, for tests, `test`, as far as they are known. Clippy problems come from `--message-format=json`; a problem reported for several targets appears once. For tests: the names of failed tests with the place and text of the panic. For the formatter: the files.
  - The exit code of the tool decides the status, never the parser. A check that failed without a recognised issue says so in its summary and gives the last lines of its log, so that nothing is lost.
  - The script ends with 0 when all checks passed, 1 when one failed and 2 when one could not run or the arguments are wrong.
- [ ] 3. Add tests for the script in `.wissetty/skills/run-quality-check/scripts/test_quality_check.py` with `unittest`. Fake `cargo` programs in a temporary directory print recorded output. Cases: all pass; formatter, clippy and test failures; compile error in the tests; failure without a recognised issue; a missing tool; several failures in one run; the arguments and environment that `cargo` receives. Depends on tasks 1 and 2.
- [ ] 4. Add `.wissetty/skills/run-quality-check/SKILL.md`: when to use it, the call, how to read the result, and these rules: report failures as they are; do not edit files or accept snapshots to make a check pass; look into the log only when the issue is not enough; say which checks did not run. Name the CI jobs it does not cover.
- [ ] 5. Remove `.wissetty/commands/check.md` and the test `test_parse_builtin_commands` in `crates/forge_services/src/command.rs`, the only code that reads that file. The command is not built in, although the test says so; the real built-in command is covered by `test_init_default_contains_builtin_commands` in the same file.
- [ ] 6. In `AGENTS.md`, section `Verification`, name the script as the way to check a change, and replace the unconditional `cargo insta test --accept`: look at a changed snapshot first and accept it only when the change is intended. Keep the rules about release builds.
- [ ] 7. Run the new script on this repository, then with one deliberate formatting error, one lint error and one failing test in turn, and undo them. Remove this plan in the last commit.

## Verification Criteria

- On a clean tree the script ends with 0, prints one valid JSON object with an empty list `failures`, and `git status` shows no change. Build output in `target/` is allowed.
- Each deliberate error is reported with its file or test name, the exit code is 1, and the other checks still run.
- A changed snapshot makes the check `test` fail; no `.snap` file changes. No `.snap.new` file appears, and one that was there before keeps its content.
- `python3 -m unittest` passes for the new test file, and the tests of `forge_services` pass.
- The project command and the test that reads it are gone.

## Decisions

- A script, not only instructions: the result is the same every time and no failure is lost in a summary written by a model.
- Python, because it reads JSON without further tools. It is needed only by people who work on this repository.
- The skill replaces the command, instead of standing next to it, so that there is one way to run the checks.

## Potential Risks and Mitigations

1. **The commands in the script and in the CI drift apart**
   Mitigation: known limit. The script has them in one table with the workflow file each comes from; the CI still decides.
2. **The text output of `cargo test` changes in a later Rust version**
   Mitigation: the exit code decides the status, and an unrecognised failure shows the end of the log.
3. **A full run takes several minutes**
   Mitigation: the skill tells the agent to run a single check or crate while working and all checks at the end.
