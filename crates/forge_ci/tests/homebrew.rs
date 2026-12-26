//! Creates the Homebrew formula from replacements for the checksum files of a
//! release. Homebrew itself is not needed.
#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use pretty_assertions::assert_eq;
use tempfile::TempDir;

/// Release files that the formula uses, in its order
const FILES: [&str; 4] = [
    "wissetty-aarch64-apple-darwin",
    "wissetty-x86_64-apple-darwin",
    "wissetty-aarch64-unknown-linux-musl",
    "wissetty-x86_64-unknown-linux-musl",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A sum that is different for every file
fn sum(index: usize) -> String {
    index.to_string().repeat(64)
}

/// A directory with the checksum files of a release
fn release() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (index, name) in FILES.iter().enumerate() {
        let content = format!("{}  {name}\n", sum(index));
        fs::write(dir.path().join(format!("{name}.sha256")), content).unwrap();
    }
    dir
}

fn formula(tag: &str, release: &TempDir) -> Output {
    Command::new("sh")
        .arg(root().join("packaging/homebrew/formula.sh"))
        .arg(tag)
        .arg(release.path())
        .output()
        .unwrap()
}

#[test]
fn test_formula_has_the_address_and_sum_of_every_system() {
    let fixture = release();

    let actual = formula("v1.2.3", &fixture);

    assert!(actual.status.success(), "{actual:?}");
    let actual: Vec<String> = String::from_utf8(actual.stdout)
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("url ") || line.starts_with("sha256 "))
        .map(str::to_string)
        .collect();
    let expected: Vec<String> = FILES
        .iter()
        .enumerate()
        .flat_map(|(index, name)| {
            [
                format!(
                    "url \"https://github.com/aigent-ist/wissetty/releases/download/v1.2.3/{name}\""
                ),
                format!("sha256 \"{}\"", sum(index)),
            ]
        })
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn test_formula_uses_only_files_that_a_release_contains() {
    let fixture = fs::read_to_string(root().join(".github/workflows/release.yml")).unwrap();

    let actual: Vec<&str> = FILES
        .into_iter()
        .filter(|name| {
            !fixture
                .lines()
                .any(|line| line.trim_end().ends_with(&format!("binary_name: {name}")))
        })
        .collect();

    let expected: Vec<&str> = vec![];
    assert_eq!(actual, expected);
}

#[test]
fn test_nothing_is_printed_for_unexpected_input() {
    let invalid = release();
    fs::write(
        invalid.path().join(format!("{}.sha256", FILES[3])),
        "Not Found",
    )
    .unwrap();
    let missing = release();
    fs::remove_file(missing.path().join(format!("{}.sha256", FILES[0]))).unwrap();
    let fixtures = [
        (invalid, "v1.2.3"),
        (missing, "v1.2.3"),
        (release(), "1.2.3"),
    ];

    for (fixture, tag) in fixtures {
        let actual = formula(tag, &fixture);

        assert!(!actual.status.success(), "{actual:?}");
        assert_eq!(String::from_utf8(actual.stdout).unwrap(), "");
    }
}
