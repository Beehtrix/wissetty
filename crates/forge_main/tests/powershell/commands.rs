//! Tests of the subcommands of `wissetty powershell` with the real binary.
//!
//! They change the home directory, which does not move the profile on Windows.
#![cfg(unix)]

use std::path::Path;
use std::process::Command;

use bstr::ByteSlice;
use pretty_assertions::assert_eq;
use tempfile::TempDir;

use crate::terminal::{BINARY, pwsh};

const PROFILE: &str = ".config/powershell/Microsoft.PowerShell_profile.ps1";

/// Creates a home directory whose `bin` contains PowerShell.
fn home() -> Option<TempDir> {
    let pwsh = pwsh()?;
    let home = tempfile::tempdir().unwrap();
    let bin = home.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    std::os::unix::fs::symlink(BINARY, bin.join("wissetty")).unwrap();
    let script = format!("#!/bin/sh\nexec '{}' \"$@\"\n", pwsh.display());
    let path = bin.join("pwsh");
    std::fs::write(&path, script).unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(&path, mode).unwrap();
    Some(home)
}

/// Creates a command that runs a subcommand. Only `path` is searched for
/// programs, because the system can have a PowerShell.
fn command(home: &TempDir, path: &Path, subcommand: &str) -> Command {
    let mut command = Command::new(BINARY);
    command
        .args(["powershell", subcommand])
        .env("HOME", home.path())
        .env_remove("XDG_CONFIG_HOME")
        .env("POWERSHELL_TELEMETRY_OPTOUT", "1")
        .env("PATH", path)
        .env_remove("WISSETTY_PROMPT_LAYOUT");
    command
}

/// Runs a command and returns whether it succeeded, and its output.
fn output(command: &mut Command) -> (bool, String) {
    let output = command.output().unwrap();
    let text = [output.stdout, output.stderr].concat();
    (
        output.status.success(),
        strip_ansi_escapes::strip_str(text.to_str_lossy()),
    )
}

fn run(home: &TempDir, path: &Path, subcommand: &str) -> (bool, String) {
    output(&mut command(home, path, subcommand))
}

#[test]
fn test_setup_changes_the_profile_once() {
    let Some(fixture) = home() else {
        return;
    };
    let bin = fixture.path().join("bin");
    let profile = fixture.path().join(PROFILE);
    let (succeeded, output) = run(&fixture, &bin, "setup");
    assert!(succeeded, "{output}");
    let first = std::fs::read_to_string(&profile).unwrap();
    std::fs::write(&profile, format!("$mine = 1\n{first}")).unwrap();

    run(&fixture, &bin, "setup");
    let actual = std::fs::read_to_string(&profile).unwrap();
    assert_eq!(actual.matches("wissetty powershell plugin").count(), 1);
    assert!(actual.starts_with("$mine = 1\n"));

    let (succeeded, output) = run(&fixture, &bin, "doctor");
    assert!(succeeded, "{output}");
    assert!(
        output.contains("Wissetty plugin is in your profile"),
        "{output}"
    );
}

#[test]
fn test_doctor_finds_a_missing_plugin() {
    let Some(fixture) = home() else {
        return;
    };
    let (succeeded, output) = run(&fixture, &fixture.path().join("bin"), "doctor");
    assert!(!succeeded);
    assert!(
        output.contains("Run: wissetty powershell setup"),
        "{output}"
    );
}

#[test]
fn test_doctor_accepts_a_prompt_of_the_user() {
    let Some(fixture) = home() else {
        return;
    };
    let bin = fixture.path().join("bin");
    run(&fixture, &bin, "setup");
    let (_, actual) =
        output(command(&fixture, &bin, "doctor").env("WISSETTY_PROMPT_LAYOUT", "off"));
    assert!(actual.contains("[OK] Your own prompt is used"), "{actual}");
}

#[test]
fn test_keyboard() {
    let Some(fixture) = home() else {
        return;
    };
    let (succeeded, output) = run(&fixture, &fixture.path().join("bin"), "keyboard");
    assert!(succeeded);
    assert!(
        output.contains("Run a line that starts with : in Wissetty"),
        "{output}"
    );
}

#[test]
fn test_setup_without_powershell_names_the_version() {
    let fixture = tempfile::tempdir().unwrap();
    let (succeeded, output) = run(&fixture, fixture.path(), "setup");
    assert!(!succeeded);
    assert!(
        output.contains("PowerShell 7.4 or later is required"),
        "{output}"
    );
}
