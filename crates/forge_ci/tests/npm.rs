//! Creates the npm packages from replacements for the release files and starts
//! them with Node.js. Nothing is downloaded or published.
#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use tempfile::TempDir;

/// Prints its arguments and ends with a status that Node.js does not use
const BINARY: &str = "#!/bin/sh\necho \"started: $*\"\nexit 42\n";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Names of the binaries in the release workflow
fn release_files() -> Vec<String> {
    fs::read_to_string(root().join(".github/workflows/release.yml"))
        .unwrap()
        .lines()
        .filter_map(|line| {
            line.trim()
                .trim_start_matches("- ")
                .strip_prefix("binary_name: ")
        })
        .map(str::to_string)
        .collect()
}

/// A directory with the files of a release
struct Release(TempDir);

impl Release {
    fn new() -> Self {
        let release = Self(tempfile::tempdir().unwrap());
        fs::create_dir(release.path("files")).unwrap();
        for name in release_files() {
            fs::write(release.path("files").join(&name), BINARY).unwrap();
            let sum = Command::new("sh")
                .args([
                    "-c",
                    "(sha256sum \"$0\" || shasum -a 256 \"$0\") 2>/dev/null",
                    &name,
                ])
                .current_dir(release.path("files"))
                .output()
                .unwrap();
            fs::write(
                release.path("files").join(format!("{name}.sha256")),
                sum.stdout,
            )
            .unwrap();
        }
        release
    }

    fn path(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    /// Creates the packages where Node.js finds them
    fn build(&self, tag: &str) -> Output {
        Command::new("node")
            .arg(root().join("packaging/npm/build.mjs"))
            .args([tag, "files", "node_modules/@wissetty"])
            .current_dir(self.0.path())
            .output()
            .expect("Node.js is required for this test")
    }

    fn manifest(&self, package: &str) -> Value {
        let path = self.path("node_modules/@wissetty").join(package);
        serde_json::from_str(&fs::read_to_string(path.join("package.json")).unwrap()).unwrap()
    }

    /// Starts the installed command, with these options for Node.js
    fn start(&self, options: &[&str]) -> Output {
        Command::new("node")
            .args(options)
            .arg(self.path("node_modules/@wissetty/cli/bin/wissetty.js"))
            .args(["-p", "two words"])
            .output()
            .unwrap()
    }
}

#[test]
fn test_command_starts_the_binary_for_this_system() {
    let fixture = Release::new();
    let build = fixture.build("v1.2.3");
    assert!(build.status.success(), "{build:?}");
    let without_execve = fixture.path("old.js");
    fs::write(&without_execve, "process.execve = undefined").unwrap();

    for options in [vec![], vec!["--require", without_execve.to_str().unwrap()]] {
        let actual = fixture.start(&options);

        let actual = (
            actual.status.code(),
            String::from_utf8(actual.stdout).unwrap(),
        );
        let expected = (Some(42), "started: -p two words\n".to_string());
        assert_eq!(actual, expected);
    }
}

#[test]
fn test_command_explains_a_missing_binary() {
    let fixture = Release::new();
    fixture.build("v1.2.3");
    for entry in fs::read_dir(fixture.path("node_modules/@wissetty")).unwrap() {
        let path = entry.unwrap().path();
        if !path.ends_with("cli") {
            fs::remove_dir_all(path).unwrap();
        }
    }

    let actual = fixture.start(&[]);

    assert_eq!(actual.status.code(), Some(1));
    let actual = String::from_utf8(actual.stderr).unwrap();
    assert!(actual.contains("is not installed"), "{actual}");
}

#[test]
fn test_packages_select_the_system_and_the_same_version() {
    let fixture = Release::new();
    fixture.build("v1.2.3");

    let actual = fixture.manifest("cli")["optionalDependencies"].clone();

    let expected = json!({
        "@wissetty/cli-linux-x64": "1.2.3",
        "@wissetty/cli-linux-arm64": "1.2.3",
        "@wissetty/cli-darwin-x64": "1.2.3",
        "@wissetty/cli-darwin-arm64": "1.2.3",
        "@wissetty/cli-win32-x64": "1.2.3",
        "@wissetty/cli-win32-arm64": "1.2.3",
        "@wissetty/cli-android-arm64": "1.2.3",
    });
    assert_eq!(actual, expected);
    for name in expected.as_object().unwrap().keys() {
        let system = name.trim_start_matches("@wissetty/cli-");
        let actual = fixture.manifest(&format!("cli-{system}"));
        let actual = json!([
            actual["name"],
            actual["version"],
            actual["os"],
            actual["cpu"]
        ]);
        let (os, cpu) = system.split_once('-').unwrap();
        assert_eq!(actual, json!([name, "1.2.3", [os], [cpu]]));
    }
}

#[test]
fn test_nothing_is_created_from_unexpected_input() {
    let changed = Release::new();
    fs::write(
        changed.path("files/wissetty-aarch64-linux-android"),
        "changed",
    )
    .unwrap();
    let missing = Release::new();
    fs::remove_file(missing.path("files/wissetty-x86_64-apple-darwin")).unwrap();
    let fixtures = [
        (changed, "v1.2.3"),
        (missing, "v1.2.3"),
        (Release::new(), "1.2.3"),
    ];

    for (fixture, tag) in fixtures {
        let actual = fixture.build(tag);

        assert!(!actual.status.success(), "{actual:?}");
        assert!(!fixture.path("node_modules").exists());
    }
}
