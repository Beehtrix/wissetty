use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::jobs::sign_off_job;

/// Generate the workflow that checks the sign-off of outside contributions
pub fn generate_sign_off_workflow() {
    let workflow = Workflow::default()
        .name("Sign-off")
        .on(Event::default().pull_request(PullRequest::default().add_branch("main")))
        .permissions(Permissions::default().contents(Level::Read))
        .add_job("sign_off", sign_off_job());

    Generate::new(workflow)
        .name("sign-off.yml")
        .generate()
        .unwrap();
}
