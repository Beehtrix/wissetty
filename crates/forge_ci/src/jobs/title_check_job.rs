use gh_workflow::*;

/// Checks the title in `PR_TITLE` and the description in `PR_BODY`. The skill
/// `create-pull-request` runs the same file before a pull request is opened.
const PULL_REQUEST_CHECK_SCRIPT: &str =
    include_str!("../../../../.wissetty/skills/create-pull-request/scripts/check-pull-request.sh");

/// Create a job that fails when the title of a pull request does not have the
/// form that the draft of the next release needs, or when its description does
/// not have the sections of the template
///
/// The texts are passed as variables, because text from a pull request must not
/// become part of the script. The job needs no token and no code from a fork.
/// The ruleset of `main` requires the job by its name, so keep the name.
pub fn title_check_job() -> Job {
    Job::new("Check Title").add_step(
        Step::new("Check Title")
            .run(PULL_REQUEST_CHECK_SCRIPT)
            .add_env(("PR_TITLE", "${{ github.event.pull_request.title }}"))
            .add_env(("PR_BODY", "${{ github.event.pull_request.body }}"))
            .add_env(("PR_AUTHOR", "${{ github.event.pull_request.user.login }}")),
    )
}

#[cfg(all(test, unix))]
mod tests {
    use std::process::Command;

    use pretty_assertions::assert_eq;

    use super::*;

    const BODY: &str = "## Problem\n\nA.\n\n## Change\n\nB.\n\n## Verification\n\nC.\n";

    /// Returns the output of the script, which is empty when it accepts the
    /// pull request
    fn check(title: &str, body: &str, author: &str) -> String {
        let output = Command::new("bash")
            .args(["-c", PULL_REQUEST_CHECK_SCRIPT])
            .env("PR_TITLE", title)
            .env("PR_BODY", body)
            .env("PR_AUTHOR", author)
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(output.status.success(), stdout.is_empty());
        stdout
    }

    /// Returns the problems that the script reports for a description
    fn problems(body: &str) -> Vec<String> {
        check("fix: a title", body, "someone")
            .lines()
            .filter_map(|line| line.strip_prefix("::error::description: "))
            .map(str::to_string)
            .collect()
    }

    /// Returns the titles that the script accepts
    fn accepted<'a>(titles: &[&'a str]) -> Vec<&'a str> {
        titles
            .iter()
            .copied()
            .filter(|title| check(title, BODY, "someone").is_empty())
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

    #[test]
    fn test_description_check_accepts_the_sections_of_the_template() {
        let fixture = [
            BODY.to_string(),
            BODY.replace('\n', "\r\n"),
            format!("<!-- a\n## Comment -->\n{BODY}\n## Release note\n\nD.\n"),
            BODY.replace("B.", "### Detail\n\n```md\n## Not a heading\n<!--\n```"),
        ];

        let actual: Vec<Vec<String>> = fixture.iter().map(|body| problems(body)).collect();

        let expected: Vec<Vec<String>> = vec![Vec::new(); fixture.len()];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_description_check_reports_each_problem() {
        let fixture = [
            "",
            "Intro.\n\n## Problem\n\nA.\n\n## Verification\n\nC.\n\n## Change\n\n<!-- B -->\n",
            &format!("{BODY}\n## Tests\n\nD.\n\nGenerated with [a tool](https://example.com)\n"),
        ];

        let actual: Vec<Vec<String>> = fixture.iter().map(|body| problems(body)).collect();

        let expected = vec![
            vec![
                "the section \"## Problem\" is missing",
                "the section \"## Change\" is missing",
                "the section \"## Verification\" is missing",
            ],
            vec![
                "text before the first section, move it into a section",
                "the section \"Change\" is not in the order of the template",
                "the section \"Change\" is empty, fill it in or remove it if it is optional",
            ],
            vec![
                "the section \"Tests\" is not in the template, use a heading with ### inside a section of the template",
                "remove the line \"Generated with\"",
            ],
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_description_check_rejects_the_unchanged_template() {
        let fixture = include_str!("../../../../.github/PULL_REQUEST_TEMPLATE.md");

        let actual = problems(fixture);

        let expected: Vec<String> = [
            "Problem",
            "Change",
            "Verification",
            "Known limits",
            "Merge notes",
            "Release note",
        ]
        .iter()
        .map(|name| {
            format!("the section \"{name}\" is empty, fill it in or remove it if it is optional")
        })
        .collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_description_check_skips_dependabot() {
        let actual = check("chore(deps): Bump vite", "Bumps vite.", "dependabot[bot]");

        let expected = String::new();
        assert_eq!(actual, expected);
    }
}
