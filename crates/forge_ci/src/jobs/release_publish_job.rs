use gh_workflow::*;

use crate::release_matrix::ReleaseMatrix;

/// Stops the release unless it is an unpublished draft with an unused tag
const CHECK_SCRIPT: &str = r#"set -euo pipefail
fail() { echo "::error::$1"; exit 1; }
[ "$GITHUB_REF" = refs/heads/main ] || fail "releases are built from main"
[[ "$RELEASE_TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "the tag must look like v1.0.0"
draft=$(gh release view "$RELEASE_TAG" --json isDraft --jq .isDraft) || fail "there is no draft $RELEASE_TAG"
[ "$draft" = true ] || fail "$RELEASE_TAG is already published"
tags=$(gh api "repos/$GH_REPO/git/matching-refs/tags/$RELEASE_TAG" --jq "map(select(.ref == \"refs/tags/$RELEASE_TAG\")) | length")
[ "$tags" = 0 ] || fail "the git tag $RELEASE_TAG already exists""#;

/// Checks the uploaded files, then publishes the draft at the built commit
const PUBLISH_SCRIPT: &str = r#"set -euo pipefail
gh release download "$RELEASE_TAG" --dir files
cd files
sha256sum --check --strict -- *.sha256
count=$(ls -- *.sha256 | wc -l)
if [ "$count" -ne "$BINARIES" ]; then
  echo "::error::expected $BINARIES binaries, found $count"
  exit 1
fi
gh release edit "$RELEASE_TAG" --draft=false --latest --target "$GITHUB_SHA""#;

/// Create a job that checks that the release can be built and published
///
/// # Arguments
///
/// * `release_tag` - Tag of the draft release
pub fn check_release_job(release_tag: &str) -> Job {
    release_job("Check Draft", CHECK_SCRIPT, release_tag)
}

/// Create a job that publishes the draft release with the uploaded binaries
///
/// # Arguments
///
/// * `release_tag` - Tag of the draft release
pub fn publish_release_job(release_tag: &str) -> Job {
    let mut job = release_job("Publish Release", PUBLISH_SCRIPT, release_tag);
    job.env = Some(Env::from((
        "BINARIES",
        ReleaseMatrix::default().entries().len().to_string(),
    )));
    job
}

fn release_job(name: &str, script: &str, release_tag: &str) -> Job {
    Job::new(name)
        // Drafts are only visible with write access
        .permissions(Permissions::default().contents(Level::Write))
        .add_step(
            Step::new(name)
                .run(script)
                .add_env(("GH_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_env(("GH_REPO", "${{ github.repository }}"))
                .add_env(("RELEASE_TAG", release_tag)),
        )
}
