use std::path::Path;
use std::process::Command;

fn clean_version(version: &str) -> String {
    // Remove 'v' prefix if present using strip_prefix
    version.strip_prefix('v').unwrap_or(version).to_string()
}

fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (output.status.success() && !text.is_empty()).then_some(text)
}

/// Names the branch and commit of a development build. Only the version that is
/// shown on this machine contains them. The version in the requests to model
/// providers and MCP servers must not, because branch names can be private.
fn dev_version() -> String {
    // The log changes with every commit, HEAD when another branch is checked
    // out
    for name in ["HEAD", "logs/HEAD"] {
        if let Some(path) = git(&["rev-parse", "--git-path", name])
            && Path::new(&path).exists()
        {
            println!("cargo:rerun-if-changed={path}");
        }
    }

    // Without spaces, because the doctor scripts read the version as one word
    let source: Vec<String> = [
        git(&["branch", "--show-current"]),
        git(&["rev-parse", "--short=8", "HEAD"]),
    ]
    .into_iter()
    .flatten()
    .collect();
    if source.is_empty() {
        "0.1.0-dev".to_string()
    } else {
        format!("0.1.0-dev+{}", source.join("."))
    }
}

fn main() {
    // Priority order:
    // 1. APP_VERSION environment variable (for CI/CD builds)
    // 2. Fallback to dev version with the branch and commit

    let version = std::env::var("APP_VERSION")
        .map(|v| clean_version(&v))
        .unwrap_or_else(|_| dev_version());

    // Make version available to the application
    println!("cargo:rustc-env=CARGO_PKG_VERSION={version}");

    // Make version available to the application
    println!("cargo:rustc-env=CARGO_PKG_NAME=wissetty");

    // Ensure rebuild when environment changes
    println!("cargo:rerun-if-env-changed=APP_VERSION");

    // The plugins are embedded, but the compiler does not notice a new file
    println!("cargo:rerun-if-changed=../../shell-plugin");
}
