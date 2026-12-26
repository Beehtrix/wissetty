//! Tests of `wissetty bash setup` and `wissetty bash doctor` with the real
//! binary and the user's own startup files.

use std::os::unix::fs::symlink;
use std::process::{Command, Stdio};

use bstr::ByteSlice;
use pretty_assertions::assert_eq;
use tempfile::TempDir;

use crate::terminal::{bash, is_supported};

const BINARY: &str = env!("CARGO_BIN_EXE_wissetty");
const LOAD: &str = "eval \"$(wissetty bash plugin)\"\neval \"$(wissetty bash theme)\"\n";

/// Creates a home directory in which `bash` is the Bash under test.
fn home(files: &[(&str, &str)]) -> TempDir {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir(home.path().join("bin")).unwrap();
    symlink(BINARY, home.path().join("bin/wissetty")).unwrap();
    symlink(&bash().0, home.path().join("bin/bash")).unwrap();
    for (name, content) in files {
        std::fs::write(home.path().join(name), content).unwrap();
    }
    home
}

/// Runs the binary and returns its output without colors. The exit code depends
/// on the other tools of the machine, so it is not checked.
fn run(home: &TempDir, args: &[&str]) -> String {
    let path = home.path();
    let output = Command::new(path.join("bin/wissetty"))
        .args(args)
        .env_clear()
        .env("HOME", path)
        .env("PATH", format!("{}/bin:/usr/bin:/bin", path.display()))
        .env("TERM", "xterm")
        .env("SHELL", path.join("bin/bash"))
        .current_dir(path)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let output = [output.stdout, output.stderr].concat();
    console::strip_ansi_codes(&output.to_str_lossy()).into_owned()
}

#[test]
fn test_doctor_finds_a_loaded_plugin() {
    if !is_supported() {
        return;
    }
    let fixture = home(&[(".bashrc", LOAD), (".bash_profile", ". ~/.bashrc\n")]);
    let output = run(&fixture, &["bash", "doctor"]);
    let actual = (
        output.contains("Wissetty plugin loaded"),
        output.contains("not loaded in login shells"),
    );
    let expected = (true, false);
    assert_eq!(actual, expected, "{output}");
}

#[test]
fn test_doctor_finds_a_missing_plugin() {
    let fixture = home(&[(".bashrc", "export A=1\n")]);
    let output = run(&fixture, &["bash", "doctor"]);
    let actual = output.contains("Wissetty plugin loaded");
    let expected = false;
    assert_eq!(actual, expected, "{output}");
}

#[test]
fn test_setup_changes_the_file_once() {
    let fixture = home(&[(".bashrc", "export A=1\n")]);
    let bashrc = || std::fs::read_to_string(fixture.path().join(".bashrc")).unwrap();
    // Other programs of the machine may write to the home directory as well
    let files = || {
        let mut names: Vec<String> = std::fs::read_dir(fixture.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(".bashrc"))
            .collect();
        names.sort();
        names
    };
    run(&fixture, &["bash", "setup"]);
    let first = (bashrc(), files());
    assert_eq!(first.1.len(), 2, "the file and one backup");
    run(&fixture, &["bash", "setup"]);
    let actual = (
        first.0.matches("# >>> wissetty initialize >>>").count(),
        first.0.starts_with("export A=1\n"),
        (bashrc(), files()),
    );
    let expected = (1, true, first);
    assert_eq!(actual, expected);
}
