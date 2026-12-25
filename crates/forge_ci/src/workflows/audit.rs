use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::actions;

/// Generate the workflow that checks the dependencies for known
/// vulnerabilities.
///
/// It runs every week and when the lockfile changes, apart from the main CI, so
/// a newly published advisory does not block unrelated pull requests.
pub fn generate_audit_workflow() {
    let audit_job = Job::new("Audit Dependencies")
        .permissions(Permissions::default().contents(Level::Read))
        .add_step(actions::checkout())
        .add_step(actions::stable_toolchain())
        .add_step(Step::new("Install cargo-audit").run("cargo install cargo-audit --locked"))
        .add_step(Step::new("Audit").run("cargo audit"));

    let events = Event::default()
        .push(Push::default().add_branch("main").add_path("**/Cargo.lock"))
        .pull_request(
            PullRequest::default()
                .add_branch("main")
                .add_path("**/Cargo.lock"),
        )
        .add_schedule(Schedule::new("0 5 * * 1"));

    let workflow = Workflow::default()
        .name("Audit")
        .on(events)
        .permissions(Permissions::default().contents(Level::Read))
        .add_job("audit", audit_job);

    Generate::new(workflow)
        .name("audit.yml")
        .generate()
        .unwrap();
}
