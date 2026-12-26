//! GitHub Actions used by the workflows, pinned to full commit hashes.
//!
//! A tag can be moved to different code, a commit hash cannot. To update an
//! action, change its hash here and regenerate the workflows by running the
//! `forge_ci` tests.

use gh_workflow::{Step, Use};

/// `actions/checkout` v7
const CHECKOUT: &str = "3d3c42e5aac5ba805825da76410c181273ba90b1";
/// `actions-rust-lang/setup-rust-toolchain` v2
const SETUP_RUST_TOOLCHAIN: &str = "3f76200202540b8520e0c156f4476e06c333d410";
/// `actions/stale` v11
const STALE: &str = "4391f3da665fdf50b6810c1a66712fb9ba21aa93";
/// `autofix-ci/action` v1.3.4
const AUTOFIX: &str = "c5b2d67aa2274e7b5a18224e8171550871fc7e4a";
/// `ClementTsang/cargo-action` v0.0.7
const CARGO: &str = "2438cc5f3ba4e971289fffca2a00dedea6911f14";
/// `release-drafter/release-drafter` v8
const RELEASE_DRAFTER: &str = "219950ee989b0cc9e6515de35a006bb6686309b7";
/// `actions/setup-node` v7
const SETUP_NODE: &str = "8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce";
/// `taiki-e/setup-cross-toolchain-action` v1
const SETUP_CROSS_TOOLCHAIN: &str = "be8cad6b026df20e8391bf21ae06f34a569cf34a";

/// Keeps cargo's own warnings, such as unused manifest entries, from failing
/// the build. Warnings in the code are still denied through `RUSTFLAGS`.
const BUILD_WARNINGS: (&str, &str) = ("build-warnings", "warn");

/// Checks out the repository without leaving the token in the git config.
pub fn checkout() -> Step<Use> {
    Step::new("Checkout Code")
        .uses("actions", "checkout", CHECKOUT)
        .add_with(("persist-credentials", false))
}

/// Installs the stable Rust toolchain.
pub fn stable_toolchain() -> Step<Use> {
    Step::new("Setup Rust Toolchain")
        .uses(
            "actions-rust-lang",
            "setup-rust-toolchain",
            SETUP_RUST_TOOLCHAIN,
        )
        .add_with(("toolchain", "stable"))
        .add_with(BUILD_WARNINGS)
}

/// Installs the nightly Rust toolchain with clippy and rustfmt.
pub fn nightly_lint_toolchain() -> Step<Use> {
    Step::new("Setup Rust Toolchain")
        .uses(
            "actions-rust-lang",
            "setup-rust-toolchain",
            SETUP_RUST_TOOLCHAIN,
        )
        .add_with(("toolchain", "nightly"))
        .add_with(("components", "clippy, rustfmt"))
        .add_with(BUILD_WARNINGS)
}

/// Marks and closes inactive issues and pull requests.
pub fn stale() -> Step<Use> {
    Step::new("Mark Stale Issues").uses("actions", "stale", STALE)
}

/// Commits formatting and lint fixes back to the pull request.
pub fn autofix() -> Step<Use> {
    Step::new("Autofix").uses("autofix-ci", "action", AUTOFIX)
}

/// Runs cargo, optionally through cross.
///
/// # Arguments
///
/// * `name` - Step name shown in the workflow run
pub fn cargo(name: &str) -> Step<Use> {
    Step::new(name).uses("ClementTsang", "cargo-action", CARGO)
}

/// Updates the draft of the next release.
pub fn release_drafter() -> Step<Use> {
    Step::new("Release Drafter").uses("release-drafter", "release-drafter", RELEASE_DRAFTER)
}

/// Labels pull requests with the rules of the release drafter.
pub fn autolabeler() -> Step<Use> {
    Step::new("Auto Labeler").uses(
        "release-drafter",
        "release-drafter/autolabeler",
        RELEASE_DRAFTER,
    )
}

/// Installs a toolchain for the target of the build matrix.
pub fn cross_toolchain() -> Step<Use> {
    Step::new("Setup Cross Toolchain").uses(
        "taiki-e",
        "setup-cross-toolchain-action",
        SETUP_CROSS_TOOLCHAIN,
    )
}

/// Installs Node.js with an npm version that supports trusted publishing.
pub fn setup_node() -> Step<Use> {
    Step::new("Setup Node.js")
        .uses("actions", "setup-node", SETUP_NODE)
        .add_with(("node-version", "24"))
        .add_with(("registry-url", "https://registry.npmjs.org"))
}
