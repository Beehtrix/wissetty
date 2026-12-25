//! GitHub Actions used by the workflows, pinned to full commit hashes.
//!
//! A tag can be moved to different code, a commit hash cannot. To update an
//! action, change its hash here and regenerate the workflows by running the
//! `forge_ci` tests.

use gh_workflow::{Step, Use};

/// `actions/checkout` v6
const CHECKOUT: &str = "d23441a48e516b6c34aea4fa41551a30e30af803";
/// `actions-rust-lang/setup-rust-toolchain` v1
const SETUP_RUST_TOOLCHAIN: &str = "166cdcfd11aee3cb47222f9ddb555ce30ddb9659";
/// `actions/stale` v10
const STALE: &str = "1e223db275d687790206a7acac4d1a11bd6fe629";
/// `autofix-ci/action`
const AUTOFIX: &str = "7a166d7532b277f34e16238930461bf77f9d7ed8";
/// `ClementTsang/cargo-action` v0.0.7
const CARGO: &str = "2438cc5f3ba4e971289fffca2a00dedea6911f14";
/// `release-drafter/release-drafter` v7
const RELEASE_DRAFTER: &str = "d1a19e60e81a7e650d00a7de9277f87e439117ea";
/// `taiki-e/setup-cross-toolchain-action` v1
const SETUP_CROSS_TOOLCHAIN: &str = "be8cad6b026df20e8391bf21ae06f34a569cf34a";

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
