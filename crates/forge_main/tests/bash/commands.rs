//! Tests of `wissetty bash setup` and `wissetty bash doctor` with the real
//! binary and the user's own startup files.

use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

use bstr::ByteSlice;
use nix::libc;
use nix::pty::openpty;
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

/// Creates a command that runs the binary in a home directory.
fn command(home: &TempDir, args: &[&str]) -> Command {
    let path = home.path();
    let mut command = Command::new(path.join("bin/wissetty"));
    command
        .args(args)
        .env_clear()
        .env("HOME", path)
        .env("PATH", format!("{}/bin:/usr/bin:/bin", path.display()))
        .env("TERM", "xterm")
        .env("SHELL", path.join("bin/bash"))
        .current_dir(path)
        .stdin(Stdio::null());
    command
}

/// Runs the binary and returns its output without colors. The exit code depends
/// on the other tools of the machine, so it is not checked.
fn run(home: &TempDir, args: &[&str]) -> String {
    let output = command(home, args).output().unwrap();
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
fn test_doctor_accepts_a_prompt_of_the_user() {
    if !is_supported() {
        return;
    }
    let bashrc = format!("WISSETTY_PROMPT_LAYOUT=off\n{LOAD}");
    let fixture = home(&[(".bashrc", &bashrc)]);
    let output = run(&fixture, &["bash", "doctor"]);
    let actual = output.contains("[OK] Your own prompt is used");
    let expected = true;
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
fn test_doctor_does_not_use_the_terminal() {
    let fixture = home(&[(
        ".bashrc",
        "if { : </dev/tty; } 2>/dev/null; then echo yes; else echo no; fi >~/terminal\n",
    )]);
    let pty = openpty(None, None).unwrap();
    let mut doctor = command(&fixture, &["bash", "doctor"]);
    doctor.stdin(pty.slave);
    // SAFETY: These functions may be called between fork and exec
    unsafe {
        doctor.pre_exec(|| {
            nix::unistd::setsid()?;
            if libc::ioctl(0, libc::TIOCSCTTY as _, 0) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    doctor.output().unwrap();
    let actual = std::fs::read_to_string(fixture.path().join("terminal")).unwrap();
    let expected = "no\n";
    assert_eq!(actual, expected);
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
