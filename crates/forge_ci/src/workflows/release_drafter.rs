use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::jobs::draft_release_update_job;

/// Generate the workflow that updates the draft of the next release after each
/// push to `main`.
pub fn generate_release_drafter_workflow() {
    let release_drafter = Workflow::default()
        .name("Release Drafter")
        .on(Event::default().push(Push::default().add_branch("main")))
        .permissions(
            Permissions::default()
                .contents(Level::Write)
                .pull_requests(Level::Read),
        )
        .add_job("update_release_draft", draft_release_update_job());

    Generate::new(release_drafter)
        .name("release-drafter.yml")
        .generate()
        .unwrap();
}
