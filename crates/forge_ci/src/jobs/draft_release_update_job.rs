use gh_workflow::*;

use crate::actions;

/// Selects v1.0.0 until a release is published. The release drafter ignores
/// prereleases when it looks for the previous version, so they do not count.
const FIRST_VERSION_SCRIPT: &str = r#"set -euo pipefail
published=$(gh api "repos/$GH_REPO/releases?per_page=100" --jq 'map(select((.draft or .prerelease) | not)) | length')
if [ "$published" = 0 ]; then
  echo "version=1.0.0" >> "$GITHUB_OUTPUT"
fi"#;

/// Replaces the generated text of the draft with the notes in
/// `docs/releases/<tag>.md` on `main`, if that file exists. Without it the
/// generated list of changes stays.
///
/// The tag is sent as well: a draft that is changed without it can lose its tag
/// and get an `untagged-` name, and then the release workflow does not find it.
const RELEASE_NOTES_SCRIPT: &str = r#"set -euo pipefail
if gh api -H "Accept: application/vnd.github.raw+json" "repos/$GH_REPO/contents/docs/releases/$TAG.md?ref=main" > notes.md 2> error.txt; then
  gh api -X PATCH "repos/$GH_REPO/releases/$RELEASE_ID" -f tag_name="$TAG" -F body=@notes.md --silent
elif grep -q "HTTP 404" error.txt; then
  echo "No notes for $TAG, keeping the generated text"
else
  cat error.txt >&2
  exit 1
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
                .id("drafter")
                .env(("GITHUB_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_with(("config-name", "release-drafter.yml"))
                // Empty after the first release, which leaves the version to the drafter
                .add_with(("version", "${{ steps.first.outputs.version }}")),
        )
        .add_step(
            Step::new("Apply Release Notes")
                .run(RELEASE_NOTES_SCRIPT)
                .if_condition(Expression::new("steps.drafter.outputs.id != ''"))
                .add_env(("GH_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_env(("GH_REPO", "${{ github.repository }}"))
                .add_env(("RELEASE_ID", "${{ steps.drafter.outputs.id }}"))
                .add_env(("TAG", "${{ steps.drafter.outputs.tag_name }}")),
        )
}
