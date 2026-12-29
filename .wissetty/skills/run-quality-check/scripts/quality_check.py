#!/usr/bin/env python3
"""Run the quality checks of this repository and print one short JSON report.

The checks follow the CI, without the parts that change files. The report has
the failures only; the complete output of each check is in a log file.
Exit code: 0 all checks passed, 1 a check failed, 2 a check could not run or
the arguments are wrong.
"""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]

# Wissetty cuts command output to 500 characters per line and to the first and
# last 100 lines, see docs/configuration.md. The report stays below both.
MAX_LINE = 480
MAX_ISSUES = 20

# Keep these commands in line with the workflow named next to them.
CHECKS = {
    "fmt": {  # .github/workflows/autofix.yml
        "probe": ["cargo", "+nightly", "fmt", "--version"],
        "command": ["cargo", "+nightly", "fmt", "--all", "--check"],
    },
    "clippy": {  # .github/workflows/autofix.yml
        "probe": ["cargo", "+nightly", "clippy", "--version"],
        "command": [
            "cargo", "+nightly", "clippy", "--locked", "--all-features", "--workspace",
            "--all-targets", "--message-format=json", "--", "-D", "warnings",
        ],
    },
    "clippy-strings": {  # .github/workflows/autofix.yml
        "probe": ["cargo", "+nightly", "clippy", "--version"],
        "command": [
            "cargo", "+nightly", "clippy", "--locked", "--all-features", "--workspace",
            "--message-format=json", "--", "-D", "clippy::string_slice",
            "-D", "clippy::indexing_slicing", "-D", "clippy::disallowed_methods",
        ],
    },
    "test": {  # .github/workflows/ci.yml, there with cargo llvm-cov
        "probe": ["cargo", "--version"],
        "command": ["cargo", "test", "--locked", "--workspace", "--all-features", "--no-fail-fast"],
    },
    "licenses": {  # .github/workflows/licenses.yml
        "probe": ["cargo", "deny", "--version"],
        "command": ["cargo", "deny", "--locked", "check", "licenses", "sources"],
    },
}

ANSI = re.compile(r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\([0-9A-B])")
COMPILER_ERROR = re.compile(r"^error(?:\[(?P<code>[^\]]+)\])?: (?P<message>.+)$")
# Errors that only repeat that something above went wrong.
FOLLOW_UP = re.compile(
    r"^(aborting due to|could not compile|test failed, to rerun|doctest failed, to rerun|\d+ targets? failed)"
)
TEST_SECTION = re.compile(r"^---- (?P<test>.+) stdout ----$")
TEST_FAILED = re.compile(r"^test (?P<test>.+?)(?: - should panic)? \.\.\. FAILED$")
PANIC = re.compile(
    r"^thread '(?P<thread>.*)' (?:\(\d+\) )?panicked at (?P<file>.+?):(?P<line>\d+):\d+:$"
)
NO_PANIC = re.compile(r"test did not panic as expected at (?P<file>.+?):(?P<line>\d+):\d+$")
SNAPSHOT_SOURCE = re.compile(r"^Source: (?P<file>.+):(?P<line>\d+)$")
CRASH = re.compile(r"process didn't exit successfully: `(?P<command>[^`]+)`.*\((?P<reason>signal: .+)\)")


def issue(message, file=None, line=None, code=None, test=None):
    """Return an issue with the parts that are known."""
    parts = {"file": relative(file), "line": line, "code": code, "test": test, "message": message}
    return {key: value for key, value in parts.items() if value not in (None, "")}


def relative(file):
    """Return a path relative to the repository, or as it is when outside."""
    if file and os.path.isabs(file):
        try:
            return Path(file).relative_to(ROOT).as_posix()
        except ValueError:
            pass
    return file


def parse_fmt(output):
    """Find the files that the formatter would change."""
    files = re.findall(r"^Diff in (.+?):(\d+):?$", output, re.MULTILINE)
    first = {}
    for file, line in files:
        first.setdefault(file, int(line))
    found = [issue("not formatted", file, line) for file, line in first.items()]
    return found + parse_compiler(output)


def parse_compiler(output):
    """Find errors in the text output of cargo, rustc, rustfmt and cargo-deny."""
    found = []
    lines = output.splitlines()
    for number, text in enumerate(lines):
        match = COMPILER_ERROR.match(text)
        if not match or FOLLOW_UP.match(match["message"]):
            continue
        file = line = None
        for following in lines[number + 1 : number + 8]:
            if COMPILER_ERROR.match(following):
                break
            place = re.match(r"^\s*(?:-->|┌─) (.+?):(\d+):\d+$", following)
            if place:
                file, line = place[1], int(place[2])
                break
        found.append(issue(match["message"], file, line, match["code"]))
    return found


def split_clippy(output):
    """Separate the JSON messages of cargo from its text output.

    Returns the issues and the output as a person would have seen it.
    """
    found, readable = [], []
    for text in output.splitlines():
        try:
            data = json.loads(text) if text.startswith("{") else None
        except ValueError:
            data = None
        if not isinstance(data, dict) or "reason" not in data:
            readable.append(text)
            continue
        if data["reason"] != "compiler-message":
            continue
        message = data["message"]
        readable.append(message.get("rendered") or message["message"])
        if not message["level"].startswith("error") or FOLLOW_UP.match(message["message"]):
            continue
        spans = message.get("spans") or []
        span = next((span for span in spans if span.get("is_primary")), None) or {}
        code = (message.get("code") or {}).get("code")
        found.append(issue(message["message"], span.get("file_name"), span.get("line_start"), code))
    text = "\n".join(readable) + "\n"
    # Problems of cargo itself, such as an outdated lock file, are never JSON.
    return found or parse_compiler(text), text


def parse_test(output):
    """Find failed and crashed tests, and errors from compiling them."""
    found, reported = [], set()
    lines = output.splitlines()
    starts = [number for number, text in enumerate(lines) if TEST_SECTION.match(text)]
    for start in starts:
        test = TEST_SECTION.match(lines[start])["test"]
        section = []
        for text in lines[start + 1 :]:
            if TEST_SECTION.match(text) or text == "failures:":
                break
            section.append(text)
        reported.add(test)
        found.append(failed_test(test, section))
    for text in lines:
        match = TEST_FAILED.match(text)
        if match and match["test"] not in reported:
            reported.add(match["test"])
            found.append(issue("failed without a message", test=match["test"]))
        crash = CRASH.search(text)
        if crash:
            found.append(issue(f"test program stopped with {crash['reason']}: {crash['command']}"))
    # Text printed by a test can look like a compiler error.
    before_tests = re.split(r"^running \d+ tests?$", output, maxsplit=1, flags=re.MULTILINE)[0]
    return parse_compiler(before_tests) + found


def failed_test(test, section):
    """Describe one failed test from the output it printed."""
    panics = [(number, PANIC.match(text)) for number, text in enumerate(section)]
    panics = [(number, match) for number, match in panics if match]
    own = [(number, match) for number, match in panics if match["thread"] == test]
    if not panics:
        message = " ".join(text.strip() for text in section if text.strip())
        place = NO_PANIC.search(message)
        file, line = (place["file"], int(place["line"])) if place else (None, None)
        return issue(message or "failed without a message", file, line, test=test)
    number, match = (own or panics)[0]
    message = []
    for text in section[number + 1 :]:
        if text.startswith(("note: run with `RUST_BACKTRACE", "stack backtrace:")):
            break
        if text.strip():
            message.append(text.strip())
    file, line = match["file"], int(match["line"])
    if relative(file).startswith(("/", "\\")) or Path(file).is_absolute():
        # Insta panics in its own code and prints the place of the assertion.
        for text in section:
            source = SNAPSHOT_SOURCE.match(text)
            if source:
                file, line = source["file"], int(source["line"])
    return issue(" ".join(message), file, line, test=test)


def environment(pending):
    """Return the environment of the CI, with snapshots protected.

    `pending` is an empty directory for new snapshots. Without it, Insta
    deletes pending snapshots in the repository when a test passes.
    """
    env = {key: value for key, value in os.environ.items() if not key.startswith("INSTA_")}
    env.pop("CARGO_ENCODED_RUSTFLAGS", None)  # would replace RUSTFLAGS
    env.update(
        CI="1",
        RUSTFLAGS="-Dwarnings",
        CARGO_TERM_COLOR="never",
        INSTA_UPDATE="no",
        INSTA_PENDING_DIR=str(pending),
    )
    return env


def missing(probe, env):
    """Return why a tool cannot run, or None when it is there."""
    try:
        result = subprocess.run(
            probe, cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        )
    except OSError as error:
        return f"{probe[0]} cannot run: {error.strerror}"
    if result.returncode == 0:
        return None
    text = ANSI.sub("", result.stdout.decode("utf-8", "replace"))
    reason = next((line for line in text.splitlines() if line.strip()), f"exit code {result.returncode}")
    return f"`{' '.join(probe)}` failed: {reason.strip()}"


def run_check(name, packages, env, log):
    """Run one check. Returns None when it passed, otherwise the failure."""
    command = list(CHECKS[name]["command"])
    if name == "test" and packages:
        position = command.index("--workspace")
        command[position : position + 1] = [part for package in packages for part in ("-p", package)]
    header = f"$ {' '.join(command)}\n\n"
    reason = missing(CHECKS[name]["probe"], env)
    if reason:
        log.write_text(header + reason + "\n", encoding="utf-8")
        return failure(name, "error", None, reason, [], log)
    with log.open("wb") as file:
        file.write(header.encode())
        file.flush()
        code = subprocess.run(
            command, cwd=ROOT, env=env, stdin=subprocess.DEVNULL, stdout=file, stderr=subprocess.STDOUT
        ).returncode
    output = ANSI.sub("", log.read_text(encoding="utf-8", errors="replace"))
    output = output[len(header) :]
    issues = []
    if name.startswith("clippy"):
        issues, output = split_clippy(output)
        log.write_text(header + output, encoding="utf-8")
    if code == 0:
        return None
    if name == "fmt":
        issues = parse_fmt(output)
    elif name == "test":
        issues = parse_test(output)
    elif name == "licenses":
        issues = parse_compiler(output)
    unique = []
    for entry in issues:
        if entry not in unique:
            unique.append(entry)
    summary = f"{len(unique)} issue(s)" if unique else "failed without a recognised issue, read the log"
    return failure(name, "failure", code, summary, unique, log)


def failure(name, status, code, summary, issues, log):
    """Return the entry of a check that did not pass."""
    return {
        "name": name, "status": status, "exit_code": code, "summary": summary,
        "log": str(log), "issues": issues,
    }


def fit(entry):
    """Return an object as one line of JSON that is short enough.

    The longest text is cut until the line fits. Paths and test names keep
    their end, which identifies them, and messages keep their start.
    """
    entry = {key: " ".join(value.split()) if isinstance(value, str) else value for key, value in entry.items()}
    line = json.dumps(entry, ensure_ascii=False)
    while len(line) > MAX_LINE:
        key = max((key for key in entry if isinstance(entry[key], str)), key=lambda key: len(entry[key]))
        value = entry[key]
        keep = max(len(value) - max(len(line) - MAX_LINE, 4) - 3, len(value) // 2)
        entry[key] = "..." + value[-keep:] if key in ("file", "test") else value[:keep] + "..."
        line = json.dumps(entry, ensure_ascii=False)
    return line


def render(passed, failures):
    """Return the report as JSON with one line for each issue."""
    statuses = [entry["status"] for entry in failures]
    status = "error" if "error" in statuses else "failure" if statuses else "success"
    lines = ["{", f' "status": "{status}",', f' "passed": {json.dumps(passed)},']
    if not failures:
        return "\n".join(lines + [' "failures": []', "}"])
    lines.append(' "failures": [')
    for position, entry in enumerate(failures):
        shown = [fit(found) for found in entry["issues"][:MAX_ISSUES]]
        lines.append("  {")
        for key in ("name", "status", "exit_code", "summary", "log"):
            value = json.dumps(entry[key], ensure_ascii=False)
            if key == "summary" and len(value) > MAX_LINE - 20:
                value = json.dumps(entry[key][: MAX_LINE // 2] + "...", ensure_ascii=False)
            lines.append(f'   "{key}": {value},')
        lines.append(f'   "issues_not_shown": {len(entry["issues"]) - len(shown)},')
        if shown:
            lines.append('   "issues": [')
            lines.extend(f"    {text}," for text in shown[:-1])
            lines.extend([f"    {shown[-1]}", "   ]"])
        else:
            lines.append('   "issues": []')
        lines.append("  }" + ("," if position < len(failures) - 1 else ""))
    return "\n".join(lines + [" ]", "}"])


def main(arguments=None):
    """Run the requested checks one after another and print the report."""
    parser = argparse.ArgumentParser(description="Run the quality checks of this repository.")
    parser.add_argument("checks", nargs="*", metavar="check", help=f"{', '.join(CHECKS)}; default: all")
    parser.add_argument("-p", "--package", action="append", default=[], help="limit `test` to this crate")
    options = parser.parse_args(arguments)
    unknown = [name for name in options.checks if name not in CHECKS]
    if unknown:
        parser.error(f"unknown check: {', '.join(unknown)}; there are {', '.join(CHECKS)}")
    names = [name for name in CHECKS if name in options.checks or not options.checks]
    if options.package and "test" not in names:
        parser.error("-p works only with the check `test`")

    directory = Path(tempfile.mkdtemp(prefix="quality-check-")).resolve()
    pending = directory / "pending-snapshots"
    pending.mkdir()
    env = environment(pending)
    passed, failures = [], []
    for name in names:
        print(f"{name}: running, log in {directory / (name + '.log')}", file=sys.stderr, flush=True)
        result = run_check(name, options.package, env, directory / f"{name}.log")
        if result:
            failures.append(result)
        else:
            passed.append(name)
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    print(render(passed, failures))
    if not failures:
        # The report names a log only for a failure, so a passing run leaves
        # nothing behind.
        shutil.rmtree(directory, ignore_errors=True)
    if any(entry["status"] == "error" for entry in failures):
        return 2
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
