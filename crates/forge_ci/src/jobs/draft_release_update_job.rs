use gh_workflow::*;

use crate::actions;

/// Create a job to update the release draft
pub fn draft_release_update_job() -> Job {
    Job::new("update_release_draft")
        .add_step(
            actions::autolabeler()
                .if_condition(Expression::new(
                    "github.event_name == 'pull_request_target'",
                ))
                .env(("GITHUB_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_with(("config-name", "release-drafter.yml")),
        )
        .add_step(
            actions::release_drafter()
                .env(("GITHUB_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_with(("config-name", "release-drafter.yml")),
        )
}
