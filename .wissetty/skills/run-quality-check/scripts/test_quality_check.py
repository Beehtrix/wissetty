#!/usr/bin/env python3
"""Tests for quality_check.py with a fake `cargo` that prints recorded output."""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("quality_check.py")
ROOT = Path(__file__).resolve().parents[4]
ALL = ["fmt", "clippy", "clippy-strings", "test", "licenses"]

FAKE_CARGO = """#!{python}
import json, os, sys
from pathlib import Path
here = Path(__file__).parent
arguments = sys.argv[1:]
insta = {{key: value for key, value in os.environ.items() if key.startswith("INSTA_")}}
call = {{
    "arguments": arguments, "directory": os.getcwd(), "input": sys.stdin.read(), "insta": insta,
    "ci": os.environ.get("CI"), "rustflags": os.environ.get("RUSTFLAGS"),
    "encoded": os.environ.get("CARGO_ENCODED_RUSTFLAGS"),
}}
if "--version" not in arguments:
    with open(here / "calls", "a") as file:
        file.write(json.dumps(call) + "\\n")
tool = next(tool for tool in ("fmt", "clippy", "test", "deny", "--version") if tool in arguments)
if "clippy::string_slice" in arguments:
    tool = "clippy-strings"
answers = json.loads((here / "answers.json").read_text())
if tool in answers.get("missing", []):
    print(f"error: no such command: `{{tool}}`")
    sys.exit(101)
if "--version" in arguments:
    sys.exit(0)
code, output = answers.get(tool, [0, ""])
sys.stdout.write(output)
sys.exit(code)
"""

FMT = f"""\x1b[1mDiff in {ROOT}/crates/a/src/lib.rs:3:\x1b[0m
-fn  a() {{}}
+fn a() {{}}
Diff in {ROOT}/crates/a/src/lib.rs:90:
-x
"""

TESTS = """   Compiling demo v0.1.0 (/demo)
     Running unittests src/lib.rs (/target/debug/deps/demo-0704f28181530861)

running 6 tests
test tests::test_ok ... ok
test tests::test_should - should panic ... FAILED
test tests::test_err ... FAILED
test tests::test_sum ... FAILED
test tests::test_thread ... FAILED
test tests::test_snap ... FAILED

failures:

---- tests::test_should stdout ----
note: test did not panic as expected at src/lib.rs:27:8
---- tests::test_err stdout ----
Error: "no file"

---- tests::test_sum stdout ----
error: printed by the test

thread 'tests::test_sum' (2259529) panicked at src/lib.rs:15:9:
assertion failed: `(left == right)`

\x1b[1mDiff\x1b[0m \x1b[31m< left\x1b[0m / \x1b[32mright >\x1b[0m :
\x1b[31m<\x1b[0m\x1b[1;48;5;52;31m2\x1b[0m
\x1b[32m>\x1b[0m\x1b[1;48;5;22;32m3\x1b[0m


note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- tests::test_thread stdout ----

thread '<unnamed>' (2259531) panicked at src/lib.rs:30:31:
inner

thread 'tests::test_thread' (2259530) panicked at src/lib.rs:30:55:
called `Result::unwrap()` on an `Err` value: Any { .. }

---- tests::test_snap stdout ----
Snapshot: snap
Source: src/lib.rs:19
-old text
+new text

thread 'tests::test_snap' (2259528) panicked at /home/me/.cargo/registry/src/insta-1.49.0/src/runtime.rs:734:13:
snapshot assertion for 'snap' failed in line 19


failures:
    tests::test_err
    tests::test_should

test result: FAILED. 1 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s

error: test failed, to rerun pass `--lib`
error: 1 target failed:
    `--lib`
"""

COMPILE_ERROR = """error[E0308]: mismatched types
 --> src/lib.rs:4:27
  |
4 |     fn t() { let x: i32 = "a"; }
  |                     ---   ^^^ expected `i32`, found `&str`

For more information about this error, try `rustc --explain E0308`.
error: could not compile `demo` (lib test) due to 1 previous error
"""

CRASH = """running 1 test
error: test failed, to rerun pass `--lib`

Caused by:
  process didn't exit successfully: `/deps/demo-07` (signal: 6, SIGABRT: process abort signal)
"""


def clippy_message(text, line=3, level="error", file="src/lib.rs"):
    """Return one message line of `cargo clippy --message-format=json`."""
    return json.dumps({
        "reason": "compiler-message",
        "message": {
            "rendered": f"{level}: {text}\n", "level": level, "message": text,
            "code": {"code": "clippy::needless_return", "explanation": None},
            "spans": [{"file_name": file, "line_start": line, "is_primary": True}],
        },
    }) + "\n"


class QualityCheckTest(unittest.TestCase):
    maxDiff = None

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.bin = Path(directory.name) / "bin"
        self.temp = Path(directory.name) / "temp"
        self.bin.mkdir()
        self.temp.mkdir()

    def run_script(self, *arguments, cargo=True, env=None, **answers):
        """Run the script with a fake cargo; returns exit code, report and text."""
        if cargo:
            fake = self.bin / "cargo"
            fake.write_text(FAKE_CARGO.format(python=sys.executable))
            fake.chmod(0o755)
        answers = {key.replace("_", "-"): value for key, value in answers.items()}
        (self.bin / "answers.json").write_text(json.dumps(answers))
        result = subprocess.run(
            [sys.executable, str(SCRIPT), *arguments],
            env={"PATH": str(self.bin), "TMPDIR": str(self.temp), **(env or {})},
            cwd=self.temp, input="not for cargo", capture_output=True, encoding="utf-8",
        )
        report = json.loads(result.stdout) if result.stdout else None
        return result.returncode, report, result.stdout or result.stderr

    def calls(self):
        return [json.loads(line) for line in (self.bin / "calls").read_text().splitlines()]

    def issues(self, report):
        self.assertEqual(len(report["failures"]), 1)
        return report["failures"][0]["issues"]

    def test_all_pass(self):
        code, actual, _ = self.run_script()
        self.assertEqual((code, actual), (0, {"status": "success", "passed": ALL, "failures": []}))

    def test_formatter_failure(self):
        code, actual, _ = self.run_script("fmt", fmt=[1, FMT])
        log = actual["failures"][0].pop("log")
        expected = {
            "status": "failure", "passed": [],
            "failures": [{
                "name": "fmt", "status": "failure", "exit_code": 1, "summary": "1 issue(s)",
                "issues_not_shown": 0,
                "issues": [{"file": "crates/a/src/lib.rs", "line": 3, "message": "not formatted"}],
            }],
        }
        self.assertEqual((code, actual), (1, expected))
        self.assertTrue(Path(log).read_text().startswith("$ cargo +nightly fmt --all --check\n"))

    def test_clippy_failure_is_reported_once_without_warnings(self):
        output = (
            clippy_message("unneeded `return` statement") * 2
            + clippy_message("only a warning", level="warning")
            + clippy_message("aborting due to 1 previous error")
            + "error: could not compile `demo` (lib) due to 1 previous error\n"
        )
        code, actual, _ = self.run_script("clippy", clippy=[101, output])
        expected = [{
            "file": "src/lib.rs", "line": 3, "code": "clippy::needless_return",
            "message": "unneeded `return` statement",
        }]
        self.assertEqual((code, self.issues(actual)), (1, expected))
        log = Path(actual["failures"][0]["log"]).read_text()
        self.assertIn("error: unneeded `return` statement\n", log)
        self.assertNotIn('"reason"', log)

    def test_clippy_failure_of_cargo_itself(self):
        output = "error: cannot update the lock file because --locked was passed\n"
        code, actual, _ = self.run_script("clippy", clippy=[101, output])
        expected = [{"message": "cannot update the lock file because --locked was passed"}]
        self.assertEqual((code, self.issues(actual)), (1, expected))

    def test_test_failures(self):
        code, actual, _ = self.run_script("test", test=[101, TESTS])
        expected = [
            {"file": "src/lib.rs", "line": 27, "test": "tests::test_should",
             "message": "note: test did not panic as expected at src/lib.rs:27:8"},
            {"test": "tests::test_err", "message": 'Error: "no file"'},
            {"file": "src/lib.rs", "line": 15, "test": "tests::test_sum",
             "message": "assertion failed: `(left == right)` Diff < left / right > : <2 >3"},
            {"file": "src/lib.rs", "line": 30, "test": "tests::test_thread",
             "message": "called `Result::unwrap()` on an `Err` value: Any { .. }"},
            {"file": "src/lib.rs", "line": 19, "test": "tests::test_snap",
             "message": "snapshot assertion for 'snap' failed in line 19"},
        ]
        self.assertEqual((code, self.issues(actual)), (1, expected))

    def test_compile_error_in_tests(self):
        code, actual, _ = self.run_script("test", test=[101, COMPILE_ERROR])
        expected = [{"file": "src/lib.rs", "line": 4, "code": "E0308", "message": "mismatched types"}]
        self.assertEqual((code, self.issues(actual)), (1, expected))

    def test_crashed_test_program(self):
        code, actual, _ = self.run_script("test", test=[101, CRASH])
        expected = [{"message": "test program stopped with signal: 6, SIGABRT: process abort signal: /deps/demo-07"}]
        self.assertEqual((code, self.issues(actual)), (1, expected))

    def test_failure_without_recognised_issue(self):
        code, actual, _ = self.run_script("licenses", deny=[3, "something new\n"])
        failure = actual["failures"][0]
        self.assertEqual((code, failure["exit_code"], failure["issues"]), (1, 3, []))
        self.assertEqual(failure["summary"], "failed without a recognised issue, read the log")
        self.assertIn("something new", Path(failure["log"]).read_text())

    def test_cargo_missing(self):
        code, actual, _ = self.run_script(cargo=False)
        self.assertEqual((code, actual["status"], actual["passed"]), (2, "error", []))
        self.assertEqual([entry["name"] for entry in actual["failures"]], ALL)
        self.assertEqual({entry["status"] for entry in actual["failures"]}, {"error"})

    def test_cargo_deny_missing(self):
        code, actual, _ = self.run_script(missing=["deny"])
        failure = actual["failures"][0]
        self.assertEqual((code, actual["status"], actual["passed"]), (2, "error", ALL[:-1]))
        self.assertEqual((failure["name"], failure["status"]), ("licenses", "error"))
        self.assertEqual(
            failure["summary"], "`cargo deny --version` failed: error: no such command: `deny`"
        )

    def test_failures_do_not_stop_the_next_check(self):
        code, actual, _ = self.run_script(fmt=[1, FMT], test=[101, TESTS])
        self.assertEqual((code, actual["status"]), (1, "failure"))
        self.assertEqual(actual["passed"], ["clippy", "clippy-strings", "licenses"])
        self.assertEqual([entry["name"] for entry in actual["failures"]], ["fmt", "test"])

    def test_report_stays_within_the_output_limits(self):
        long = 'ż"\\\t' * 900
        clippy = "".join(clippy_message(f"{n} {long}", n, file=f"src/{'d/' * 400}{n}.rs") for n in range(50))
        fmt = "".join(f"Diff in {ROOT}/{'d/' * 400}{n}.rs:{n}:\n" for n in range(50))
        names = [f"tests::{'n' * 700}_{n}" for n in range(50)]
        tests = "running 50 tests\n" + "".join(
            f"---- {name} stdout ----\n\nthread '{name}' (1) panicked at src/lib.rs:1:1:\n{long}\n\n" for name in names
        )
        deny = "".join(f"error[rejected]: {n} {long}\n" for n in range(50))
        code, actual, text = self.run_script(
            fmt=[1, fmt], clippy=[101, clippy], clippy_strings=[101, clippy], test=[101, tests], deny=[1, deny]
        )
        lines = text.splitlines()
        self.assertEqual(code, 1)
        self.assertLess(len(lines), 200)
        self.assertLess(max(len(line) for line in lines), 500)
        self.assertEqual([entry["name"] for entry in actual["failures"]], ALL)
        for entry in actual["failures"]:
            self.assertEqual((len(entry["issues"]), entry["issues_not_shown"]), (20, 30))
            self.assertTrue(Path(entry["log"]).is_file())
        self.assertTrue(actual["failures"][0]["issues"][7]["file"].endswith("/7.rs"))
        self.assertTrue(actual["failures"][3]["issues"][7]["test"].endswith("_7"))

    def test_arguments_and_environment_of_cargo(self):
        inherited = {
            "INSTA_UPDATE": "always", "INSTA_FORCE_UPDATE": "1", "RUSTFLAGS": "-Awarnings",
            "CARGO_ENCODED_RUSTFLAGS": "-Awarnings",
        }
        self.run_script(env=inherited)
        calls = self.calls()
        expected = [
            "+nightly fmt --all --check",
            "+nightly clippy --locked --all-features --workspace --all-targets --message-format=json -- -D warnings",
            "+nightly clippy --locked --all-features --workspace --message-format=json -- -D clippy::string_slice"
            " -D clippy::indexing_slicing -D clippy::disallowed_methods",
            "test --locked --workspace --all-features --no-fail-fast",
            "deny --locked check licenses sources",
        ]
        self.assertEqual([" ".join(call["arguments"]) for call in calls], expected)
        for call in calls:
            pending = Path(call["insta"].pop("INSTA_PENDING_DIR"))
            self.assertEqual(list(pending.iterdir()), [])
            self.assertIn(self.temp.resolve(), pending.parents)
            self.assertEqual(call["insta"], {"INSTA_UPDATE": "no"})
            self.assertEqual(
                (call["directory"], call["input"], call["ci"], call["rustflags"], call["encoded"]),
                (str(ROOT), "", "1", "-Dwarnings", None),
            )

    def test_package_limits_the_tests(self):
        self.run_script("test", "-p", "forge_fs", "-p", "forge_app")
        actual = [" ".join(call["arguments"]) for call in self.calls()]
        self.assertEqual(actual, ["test --locked -p forge_fs -p forge_app --all-features --no-fail-fast"])

    def test_wrong_arguments(self):
        for arguments in (["unknown"], ["fmt", "-p", "forge_fs"]):
            code, report, _ = self.run_script(*arguments)
            self.assertEqual((code, report), (2, None))


if __name__ == "__main__":
    unittest.main()
