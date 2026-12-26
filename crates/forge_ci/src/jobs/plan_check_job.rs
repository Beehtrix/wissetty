use gh_workflow::*;

/// Lists the files in `plans/` of the checked commit
const PLAN_CHECK_SCRIPT: &str = r#"set -euo pipefail
plans=$(gh api "repos/$GH_REPO/git/trees/$COMMIT_SHA?recursive=1" --jq '
  .tree[] | select(.type == "blob") | .path | select(startswith("plans/"))')
if [ -n "$plans" ]; then
  echo "$plans"
  echo "::error::close these plans before the merge, see 'Plans' in CONTRIBUTING.md"
  exit 1
fi"#;

/// Create a job that fails while the commit contains a working plan
///
/// Plans belong to branches. A draft pull request is still in progress, so it
/// is not checked until it is ready for review. The job reads the file list
/// through the API and never runs code from a fork.
pub fn plan_check_job() -> Job {
    Job::new("Check Plans")
        .cond(Expression::new("github.event.pull_request.draft != true"))
        .add_step(
            Step::new("Check Plans")
                .run(PLAN_CHECK_SCRIPT)
                .add_env(("GH_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_env(("GH_REPO", "${{ github.repository }}"))
                .add_env(("COMMIT_SHA", "${{ github.sha }}")),
        )
}
