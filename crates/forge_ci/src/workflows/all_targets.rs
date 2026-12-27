use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::jobs::{self, ReleaseBuilderJob};

/// Generate the workflow for the runners of other platforms, which a pull
/// request has to ask for with the label `ci: build all targets`
pub fn generate_all_targets_workflow() {
    let events = Event::default().pull_request(
        PullRequest::default()
            .add_type(PullRequestType::Opened)
            .add_type(PullRequestType::Synchronize)
            .add_type(PullRequestType::Reopened)
            .add_type(PullRequestType::Labeled)
            .add_branch("main"),
    );
    let build_release_pr_job =
        ReleaseBuilderJob::new("${{ needs.draft_release_pr.outputs.crate_release_name }}")
            .into_job()
            .add_needs("draft_release_pr")
            .cond(all_targets());
    let workflow = Workflow::default()
        .name("ci all targets")
        .add_env(RustFlags::deny("warnings"))
        .on(events)
        .permissions(Permissions::default().contents(Level::Read))
        // The label is part of the group, so that a run that skips all jobs
        // because of another label does not replace a waiting run.
        .concurrency(
            Concurrency::default()
                .group("${{ github.workflow }}-${{ github.ref }}-${{ github.event.label.name }}"),
        )
        .add_job(
            "draft_release_pr",
            jobs::create_draft_release_pr_job().cond(all_targets()),
        )
        .add_job("build_release_pr", build_release_pr_job)
        .add_job("skill_test", jobs::skill_test_job().cond(all_targets()))
        .add_job(
            "bash_test_macos",
            jobs::bash_test_macos_job().cond(all_targets()),
        );

    Generate::new(workflow)
        .name("ci-all-targets.yml")
        .generate()
        .unwrap();
}

/// Condition for a pull request with the label. Adding another label does not
/// run the jobs again.
fn all_targets() -> Expression {
    Expression::new(
        [
            "contains(github.event.pull_request.labels.*.name, 'ci: build all targets')",
            "(github.event.action != 'labeled' || github.event.label.name == 'ci: build all targets')",
        ]
        .join(" && "),
    )
}
