use gh_workflow::*;

use crate::actions;

/// Version of cargo-deny, pinned so a new release cannot fail the check
const CARGO_DENY_VERSION: &str = "0.22.3";

/// Create a job that checks the licenses and the sources of all dependencies
/// against `deny.toml`
pub fn license_check_job() -> Job {
    Job::new("Check Licenses")
        .permissions(Permissions::default().contents(Level::Read))
        .add_step(actions::checkout())
        .add_step(actions::stable_toolchain())
        .add_step(Step::new("Install cargo-deny").run(format!(
            "cargo install cargo-deny --locked --version {CARGO_DENY_VERSION}"
        )))
        .add_step(Step::new("Check Licenses").run("cargo deny --locked check licenses sources"))
}
