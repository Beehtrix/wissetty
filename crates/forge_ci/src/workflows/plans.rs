use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::jobs::plan_check_job;

/// Generate the workflow that keeps working plans out of `main`.
///
/// It has no path filter, so it can be a required check: a required check that
/// is skipped by a path filter blocks the pull request.
pub fn generate_plans_workflow() {
    let events = Event::default()
        .push(Push::default().add_branch("main"))
        .pull_request(
            PullRequest::default()
                .add_type(PullRequestType::Opened)
                .add_type(PullRequestType::Synchronize)
                .add_type(PullRequestType::Reopened)
                .add_type(PullRequestType::ReadyForReview)
                .add_branch("main"),
        );

    let workflow = Workflow::default()
        .name("Plans")
        .on(events)
        .permissions(Permissions::default().contents(Level::Read))
        .add_job("plans", plan_check_job());

    Generate::new(workflow)
        .name("plans.yml")
        .generate()
        .unwrap();
}
