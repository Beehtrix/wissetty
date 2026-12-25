//! Runs `scripts/install.sh` with replacements for `curl` and `uname`, so
//! nothing is downloaded.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use pretty_assertions::assert_eq;
use tempfile::TempDir;

const RELEASES: &str = "https://github.com/aigent-ist/wissetty/releases";
const LINUX_BINARY: &str = "wissetty-x86_64-unknown-linux-musl";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A machine with a fake network and an older binary already installed
struct Machine(TempDir);

impl Machine {
    fn new(os: &str, arch: &str) -> Self {
        let machine = Self(tempfile::tempdir().unwrap());
        fs::create_dir_all(machine.path("bin")).unwrap();
        fs::create_dir_all(machine.path("home/.local/bin")).unwrap();
        fs::write(machine.binary(), "old binary").unwrap();
        machine.command(
            "uname",
            &format!(
                "case \"$1\" in\n-s) echo {} ;;\n-m) echo {arch} ;;\n-o) echo {os} ;;\nesac",
                if os == "Android" { "Linux" } else { os }
            ),
        );
        machine.command("sysctl", "exit 1");
        machine.network("printf 'new binary'", "sha256sum \"$file\"")
    }

    /// Sets the commands that print a binary and its checksum file
    fn network(self, binary: &str, checksum: &str) -> Self {
        let log = self.path("urls");
        let served = self.path("served");
        self.command(
            "curl",
            &format!(
                r#"while [ $# -gt 1 ]; do
    [ "$1" = -o ] && out=$2
    shift
done
echo "$1" >> '{}'
file='{}'
case "$1" in
    *.sha256) {checksum} > "$out" ;;
    *) {binary} > "$out" && cp "$out" "$file" ;;
esac"#,
                log.display(),
                served.display()
            ),
        );
        self
    }

    fn command(&self, name: &str, body: &str) {
        let path = self.path("bin").join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn path(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn binary(&self) -> PathBuf {
        self.path("home/.local/bin/wissetty")
    }

    fn install(&self, args: &[&str]) -> Output {
        let path = format!(
            "{}:{}",
            self.path("bin").display(),
            std::env::var("PATH").unwrap()
        );
        Command::new("sh")
            .arg(root().join("scripts/install.sh"))
            .args(args)
            .env("PATH", path)
            .env("HOME", self.path("home"))
            .output()
            .unwrap()
    }

    fn urls(&self) -> Vec<String> {
        fs::read_to_string(self.path("urls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Names of the files in the installation directory
    fn installed(&self) -> Vec<String> {
        fs::read_dir(self.path("home/.local/bin"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    }
}

#[test]
fn test_installs_latest_release() {
    let fixture = Machine::new("Linux", "x86_64");

    let actual = fixture.install(&[]);

    assert!(actual.status.success(), "{actual:?}");
    assert_eq!(fs::read_to_string(fixture.binary()).unwrap(), "new binary");
    assert_eq!(fixture.installed(), vec!["wissetty"]);
    let mode = fs::metadata(fixture.binary()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
    let expected = vec![
        format!("{RELEASES}/latest/download/{LINUX_BINARY}"),
        format!("{RELEASES}/latest/download/{LINUX_BINARY}.sha256"),
    ];
    assert_eq!(fixture.urls(), expected);
}

#[test]
fn test_installs_given_version_to_given_directory() {
    let fixture = Machine::new("Linux", "x86_64");
    let dir = fixture.path("other dir");

    let actual = fixture.install(&["--version", "3.0.0", "--dir", dir.to_str().unwrap()]);

    assert!(actual.status.success(), "{actual:?}");
    let expected = "new binary";
    assert_eq!(fs::read_to_string(dir.join("wissetty")).unwrap(), expected);
    assert_eq!(
        fixture.urls()[0],
        format!("{RELEASES}/download/v3.0.0/{LINUX_BINARY}")
    );
}

#[test]
fn test_keeps_installed_binary_when_download_is_not_valid() {
    let fixtures = [
        ("printf 'new binary'", "echo \"0000  file\""),
        ("printf 'new binary'", "printf ''"),
        ("printf 'new binary'", "exit 22"),
        ("exit 22", "exit 22"),
    ];

    for (binary, checksum) in fixtures {
        let fixture = Machine::new("Linux", "x86_64").network(binary, checksum);

        let actual = fixture.install(&[]);

        assert!(!actual.status.success(), "{binary}, {checksum}");
        assert_eq!(fs::read_to_string(fixture.binary()).unwrap(), "old binary");
        assert_eq!(fixture.installed(), vec!["wissetty"]);
    }
}

#[test]
fn test_downloads_only_files_that_a_release_contains() {
    let workflow = fs::read_to_string(root().join(".github/workflows/release.yml")).unwrap();
    let fixtures = [
        ("Linux", "x86_64", LINUX_BINARY),
        ("Linux", "aarch64", "wissetty-aarch64-unknown-linux-musl"),
        ("Android", "aarch64", "wissetty-aarch64-linux-android"),
        ("Darwin", "x86_64", "wissetty-x86_64-apple-darwin"),
        ("Darwin", "arm64", "wissetty-aarch64-apple-darwin"),
    ];

    for (os, arch, expected) in fixtures {
        let fixture = Machine::new(os, arch);

        let actual = fixture.install(&[]);

        assert!(actual.status.success(), "{actual:?}");
        assert_eq!(
            fixture.urls()[0],
            format!("{RELEASES}/latest/download/{expected}")
        );
        assert!(workflow.contains(&format!("binary_name: {expected}\n")));
    }
}

#[test]
fn test_uses_native_binary_under_rosetta() {
    let fixture = Machine::new("Darwin", "x86_64");
    fixture.command("sysctl", "echo 1");

    let actual = fixture.install(&[]);

    assert!(actual.status.success(), "{actual:?}");
    let expected = format!("{RELEASES}/latest/download/wissetty-aarch64-apple-darwin");
    assert_eq!(fixture.urls()[0], expected);
}

#[test]
fn test_rejects_unknown_machines_and_options() {
    let fixtures = [
        (Machine::new("Linux", "riscv64"), vec![]),
        (Machine::new("FreeBSD", "x86_64"), vec![]),
        (Machine::new("Linux", "x86_64"), vec!["--version"]),
        (Machine::new("Linux", "x86_64"), vec!["--unknown"]),
    ];

    for (fixture, args) in fixtures {
        let actual = fixture.install(&args);

        assert!(!actual.status.success(), "{args:?}");
        assert_eq!(fixture.urls(), Vec::<String>::new());
    }
}
