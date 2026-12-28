//! Checks that code removed from this project does not come back, for example
//! through a merge of upstream changes.

use std::fs;
use std::path::{Path, PathBuf};

use pretty_assertions::assert_eq;

/// Packages that sent telemetry or provided the gRPC client
const REMOVED_PACKAGES: &[&str] = &["posthog-rs", "machineid-rs", "tonic", "prost"];

/// Services of the original authors that the application must not call
const REMOVED_HOSTS: &[&str] = &[
    "posthog.com",
    "api.forgecode.dev",
    "app.forgecode.dev",
    "antinomy.ai",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Reads every file with one of the extensions below the directory
fn read_files(dir: &Path, extensions: &[&str]) -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(read_files(&path, extensions));
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| extensions.contains(&ext))
        {
            let content = fs::read_to_string(&path).unwrap();
            files.push((path, content));
        }
    }
    files
}

fn workflows() -> Vec<(PathBuf, String)> {
    let files = read_files(&root().join(".github/workflows"), &["yml", "yaml"]);
    assert!(!files.is_empty());
    files
}

#[test]
fn test_removed_packages_stay_out_of_the_lockfile() {
    let fixture = fs::read_to_string(root().join("Cargo.lock")).unwrap();

    let actual: Vec<_> = REMOVED_PACKAGES
        .iter()
        .filter(|name| fixture.contains(&format!("name = \"{name}\"\n")))
        .collect();

    let expected: Vec<&&str> = Vec::new();
    assert_eq!(actual, expected);
}

#[test]
fn test_removed_hosts_stay_out_of_the_sources() {
    let mut fixture = read_files(&root().join("crates"), &["rs", "json", "toml"]);
    fixture.extend(read_files(
        &root().join("shell-plugin"),
        &["zsh", "bash", "ps1"],
    ));
    fixture.retain(|(path, _)| !path.ends_with("forge_ci/tests/guard.rs"));
    assert!(!fixture.is_empty());

    let actual: Vec<_> = fixture
        .iter()
        .filter(|(_, content)| REMOVED_HOSTS.iter().any(|host| content.contains(host)))
        .map(|(path, _)| path)
        .collect();

    let expected: Vec<&PathBuf> = Vec::new();
    assert_eq!(actual, expected);
}

#[test]
fn test_original_website_and_email_stay_out_of_the_code() {
    let mut fixture = read_files(&root().join("crates"), &["rs"]);
    fixture.retain(|(path, _)| !path.ends_with("forge_ci/tests/guard.rs"));
    assert!(!fixture.is_empty());

    let actual: Vec<_> = fixture
        .iter()
        .filter(|(_, content)| content.contains("forgecode.dev"))
        .map(|(path, _)| path)
        .collect();

    let expected: Vec<&PathBuf> = Vec::new();
    assert_eq!(actual, expected);
}

#[test]
fn test_workflows_do_not_use_upstream_repositories() {
    let fixture = workflows();

    let actual: Vec<_> = fixture
        .iter()
        .filter(|(_, content)| content.contains("antinomyhq/") || content.contains("tailcallhq/"))
        .map(|(path, _)| path)
        .collect();

    let expected: Vec<&PathBuf> = Vec::new();
    assert_eq!(actual, expected);
}

#[test]
fn test_workflow_actions_are_pinned_to_commits() {
    let fixture = workflows();

    let actual: Vec<_> = fixture
        .iter()
        .flat_map(|(_, content)| content.lines())
        .filter_map(|line| line.trim().trim_start_matches("- ").strip_prefix("uses: "))
        .filter(|action| {
            !action.rsplit_once('@').is_some_and(|(_, version)| {
                version.len() == 40 && version.chars().all(|c| c.is_ascii_hexdigit())
            })
        })
        .collect();

    let expected: Vec<&str> = Vec::new();
    assert_eq!(actual, expected);
}

/// GitHub does not start workflows with this trigger in public repositories by
/// default, and it gives code of a fork access to secrets
#[test]
fn test_workflows_do_not_use_pull_request_target() {
    let fixture = workflows();

    let actual: Vec<_> = fixture
        .iter()
        .filter(|(_, content)| content.contains("pull_request_target"))
        .map(|(path, _)| path)
        .collect();

    let expected: Vec<&PathBuf> = Vec::new();
    assert_eq!(actual, expected);
}
