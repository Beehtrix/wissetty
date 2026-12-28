use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::jobs::title_check_job;

/// Generate the workflow that checks the titles and descriptions of pull
/// requests.
///
/// It has no path filter, so it can be a required check.
pub fn generate_title_workflow() {
    let workflow = Workflow::default()
        .name("Title")
        .on(Event::default().pull_request(
            PullRequest::default()
                .add_type(PullRequestType::Opened)
                .add_type(PullRequestType::Edited)
                .add_type(PullRequestType::Synchronize)
                .add_type(PullRequestType::Reopened)
                .add_branch("main"),
        ))
        .permissions(Permissions::default().contents(Level::None))
        .add_job("title", title_check_job());

    Generate::new(workflow)
        .name("title.yml")
        .generate()
        .unwrap();
}
