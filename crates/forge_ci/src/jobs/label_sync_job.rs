use gh_workflow::*;

use crate::actions;

/// Create a job to sync GitHub labels
pub fn label_sync_job() -> Job {
    Job::new("label-sync")
        .permissions(
            Permissions::default().contents(Level::Read).issues(Level::Write)
        )
        .add_step(
            actions::checkout()
        )
        .add_step(
            Step::new("Sync Labels").run(
                "npx --yes github-label-sync@3.0.0 \\\n  --access-token ${{ secrets.GITHUB_TOKEN }} \\\n  --labels \".github/labels.json\" \\\n  ${{ github.repository }}"
            )
                .name("Sync labels")
        )
}
