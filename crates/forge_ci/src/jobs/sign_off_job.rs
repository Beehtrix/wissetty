use gh_workflow::*;

/// Lists the commits whose author did not sign them off. Merge commits are
/// left out, because they add nothing of their own.
const SIGN_OFF_SCRIPT: &str = r#"set -euo pipefail
missing=$(gh api --paginate "repos/$GH_REPO/pulls/$PR_NUMBER/commits" --jq '
  .[] | select((.parents | length) < 2) | .commit as $c
  | select($c.message | ascii_downcase | split("\n") | map(sub("\\s+$"; ""))
    | index("signed-off-by: \($c.author.name) <\($c.author.email)>" | ascii_downcase) | not)
  | "\(.sha[0:9]) \($c.message | split("\n")[0])"')
if [ -n "$missing" ]; then
  echo "$missing"
  echo "::error::these commits are not signed off by their author, see CONTRIBUTING.md"
  exit 1
fi"#;

/// Create a job that checks the Developer Certificate of Origin sign-off on
/// pull requests from forks
///
/// It reads the commits through the API and never runs code from the fork.
pub fn sign_off_job() -> Job {
    Job::new("Check Sign-off")
        .cond(Expression::new(
            "github.event.pull_request.head.repo.full_name != github.repository",
        ))
        .permissions(Permissions::default().pull_requests(Level::Read))
        .add_step(
            Step::new("Check Sign-off")
                .run(SIGN_OFF_SCRIPT)
                .add_env(("GH_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_env(("GH_REPO", "${{ github.repository }}"))
                .add_env(("PR_NUMBER", "${{ github.event.pull_request.number }}")),
        )
}
