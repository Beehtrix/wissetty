use gh_workflow::*;

use crate::actions;

/// Selects v3.0.0 until a release is published. The release drafter ignores
/// prereleases when it looks for the previous version, so they do not count.
const FIRST_VERSION_SCRIPT: &str = r#"set -euo pipefail
published=$(gh api "repos/$GH_REPO/releases?per_page=100" --jq 'map(select((.draft or .prerelease) | not)) | length')
if [ "$published" = 0 ]; then
  echo "version=3.0.0" >> "$GITHUB_OUTPUT"
fi"#;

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
            Step::new("Choose First Version")
                .run(FIRST_VERSION_SCRIPT)
                .id("first")
                .add_env(("GH_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_env(("GH_REPO", "${{ github.repository }}")),
        )
        .add_step(
            actions::release_drafter()
                .env(("GITHUB_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_with(("config-name", "release-drafter.yml"))
                // Empty after the first release, which leaves the version to the drafter
                .add_with(("version", "${{ steps.first.outputs.version }}")),
        )
}
