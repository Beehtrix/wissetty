use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::{actions, jobs};

/// Generate the autofix workflow
pub fn generate_autofix_workflow() {
    let lint_fix_job = Job::new("Lint Fix")
        .permissions(Permissions::default().contents(Level::Read))
        .add_step(actions::checkout())
        .add_step(Step::new("Install SQLite").run("sudo apt-get install -y libsqlite3-dev"))
        .add_step(actions::nightly_lint_toolchain())
        .add_step(Step::new("Cargo Fmt").run(jobs::fmt_cmd(true)))
        .add_step(Step::new("Cargo Clippy").run(jobs::clippy_cmd(true)))
        .add_step(
            Step::new("Cargo Clippy String Safety").run(jobs::clippy_string_safety_cmd(false)),
        )
        .add_step(actions::autofix());

    let events = Event::default()
        .push(Push::default().add_branch("main"))
        .pull_request(
            PullRequest::default()
                .add_type(PullRequestType::Opened)
                .add_type(PullRequestType::Synchronize)
                .add_type(PullRequestType::Reopened)
                .add_branch("main"),
        );

    let workflow = Workflow::default()
        .name("autofix.ci")
        .add_env(RustFlags::deny("warnings"))
        .on(events)
        .permissions(Permissions::default().contents(Level::Read))
        .concurrency(
            Concurrency::default()
                .group("autofix-${{github.ref}}")
                .cancel_in_progress(false),
        )
        .add_job("lint", lint_fix_job);

    Generate::new(workflow)
        .name("autofix.yml")
        .generate()
        .unwrap();
}
