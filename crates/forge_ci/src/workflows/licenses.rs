use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::jobs::license_check_job;

/// Generate the workflow that checks the licenses of the dependencies.
///
/// It has no path filter, so it can be a required check: a required check that
/// is skipped by a path filter blocks the pull request.
pub fn generate_licenses_workflow() {
    let events = Event::default()
        .push(Push::default().add_branch("main"))
        .pull_request(PullRequest::default().add_branch("main"));

    let workflow = Workflow::default()
        .name("Licenses")
        .on(events)
        .permissions(Permissions::default().contents(Level::Read))
        .add_job("licenses", license_check_job());

    Generate::new(workflow)
        .name("licenses.yml")
        .generate()
        .unwrap();
}
