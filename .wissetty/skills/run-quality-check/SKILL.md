---
name: run-quality-check
description: Run the formatter, linter, test and licence checks of this repository like the CI and get one short JSON report with the failures only. Use when asked to run the tests, to lint or check the code, and before committing or opening a pull request.
---

# Run the quality checks

The script runs the checks of the CI without the parts that change files. It never formats, fixes or accepts anything.

```bash
python3 .wissetty/skills/run-quality-check/scripts/quality_check.py [check ...] [-p crate]
```

| Check | What it runs |
| --- | --- |
| `fmt` | the formatter, without writing |
| `clippy` | all lints for all targets, warnings are errors |
| `clippy-strings` | the lints for string slices, indexing and disallowed methods |
| `test` | all tests of the workspace; `-p crate` limits them to a crate and can be repeated |
| `licenses` | licences and sources of the dependencies |

Without a name it runs all of them, one after another. A failed check does not stop the next one.

## Time limit

Wissetty stops a command after `tool_timeout_secs`, 300 seconds by default. The first run compiles everything and can take longer.

- While working, run only what the change needs, for example `fmt` or `test -p forge_app`.
- At the end, run all checks. Call the script once for each check, so that each has its own time limit.
- If one check alone takes too long, ask the user to run it in a terminal or to set a higher `tool_timeout_secs`. A stopped check has no result: do not count it as passed.

## Reading the result

Standard output is one JSON object. Progress goes to standard error.

- `status`: `success`, `failure`, or `error` when a check could not run. The exit codes are 0, 1 and 2.
- `passed`: the names of the checks that passed.
- `failures`: one entry for each other check, with `exit_code`, `summary`, `issues` and `log`.
- `issues`: the place, code, test name and message, as far as they are known. There are at most 20; `issues_not_shown` counts the rest. Long texts are cut and marked with `...`.
- `log`: the file with the command and its complete output. The logs live in a temporary directory that stays for reading after a failure and is removed when all checks pass.

## Rules

- Report failures as they are. Do not edit files, change a test or accept a snapshot only to make a check pass.
- Correct a failure only when that is part of the task. The task to run the checks is not a task to change code.
- Look into the log only when the issue is not enough or no issue was recognised. Search in it instead of reading all of it.
- For a changed snapshot, look at the difference in the log first. Accept it with `cargo insta` only when the change is intended.
- With the status `error`, say which tool is missing. Do not install it without asking.
- Say which checks did not run.

## Not covered

These run only in the CI: coverage figures, the ZSH prompt benchmark, the Bash version matrix and the macOS Bash job, the skill tests on macOS and Windows, and `cargo audit`. Mention them when the change touches these areas.
