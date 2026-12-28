use gh_workflow::*;

/// Checks the title in `PR_TITLE`. The types are those of the categories in
/// `.github/release-drafter.yml`, and only dependency updates have a scope.
const TITLE_CHECK_SCRIPT: &str = r#"set -euo pipefail
pattern='^(build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test)(\(deps(-dev)?\))?!?: [^ ]'
if ! [[ "$PR_TITLE" =~ $pattern ]]; then
  echo "::error::write the title as 'type: description' without a scope, see 'Pull requests' in CONTRIBUTING.md"
  exit 1
fi"#;

/// Create a job that fails when the title of a pull request does not have the
/// form that the draft of the next release needs
///
/// The title is passed as a variable, because text from a pull request must not
/// become part of the script. The job needs no token and no code from a fork.
pub fn title_check_job() -> Job {
    Job::new("Check Title").add_step(
        Step::new("Check Title")
            .run(TITLE_CHECK_SCRIPT)
            .add_env(("PR_TITLE", "${{ github.event.pull_request.title }}")),
    )
}

#[cfg(all(test, unix))]
mod tests {
    use std::process::Command;

    use pretty_assertions::assert_eq;

    use super::*;

    /// Returns the titles that the script accepts
    fn accepted<'a>(titles: &[&'a str]) -> Vec<&'a str> {
        titles
            .iter()
            .copied()
            .filter(|title| {
                Command::new("bash")
                    .args(["-c", TITLE_CHECK_SCRIPT])
                    .env("PR_TITLE", title)
                    .output()
                    .unwrap()
                    .status
                    .success()
            })
            .collect()
    }

    #[test]
    fn test_title_check_accepts_types_without_a_scope() {
        let fixture = [
            "feat: add Kimi K3 to Fireworks AI",
            "fix!: remove the old `config` key",
            "chore(deps): Bump the patch group with 3 updates",
            "chore(deps-dev): Bump vite",
        ];

        let actual = accepted(&fixture);

        let expected = fixture.to_vec();
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_title_check_rejects_other_titles() {
        let fixture = [
            "fix(zsh): fix four problems",
            "Fix: use a capital letter",
            "feature: use an unknown type",
            "fix:no space",
            "fix: ",
            "Update the README",
            "Revert \"fix: something\"",
            "$(true) fix: something",
        ];

        let actual = accepted(&fixture);

        let expected: Vec<&str> = Vec::new();
        assert_eq!(actual, expected);
    }
}
