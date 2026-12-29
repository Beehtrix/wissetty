use gh_workflow::*;

use crate::actions;

/// Downloads the files of a published release and creates the packages, which
/// also checks the SHA-256 sums
const BUILD_SCRIPT: &str = r#"set -euo pipefail
fail() { echo "::error::$1"; exit 1; }
[ "$GITHUB_REF" = refs/heads/main ] || fail "packages are published from main"
draft=$(gh release view "$RELEASE_TAG" --json isDraft --jq .isDraft) || fail "there is no release $RELEASE_TAG"
[ "$draft" = false ] || fail "$RELEASE_TAG is not published yet"
gh release download "$RELEASE_TAG" --dir files
node packaging/npm/build.mjs "$RELEASE_TAG" files packages"#;

/// Starts the binary through the packages for the runner
const START_SCRIPT: &str = r#"set -euo pipefail
mkdir -p installed/node_modules/@wissetty
cp -R packages/cli packages/cli-linux-x64 installed/node_modules/@wissetty/
actual=$(node installed/node_modules/@wissetty/cli/bin/wissetty.js --version)
echo "$actual"
if [ "$actual" != "wissetty ${RELEASE_TAG#v}" ]; then
  echo "::error::expected version ${RELEASE_TAG#v}"
  exit 1
fi"#;

/// Create a job that starts the npm workflow for a published release
///
/// It starts the workflow instead of calling it, because npm checks the file
/// name of the workflow that was started. `workflow_dispatch` is one of the few
/// events that the token of a workflow can trigger.
///
/// # Arguments
///
/// * `release_tag` - Tag of the published release
pub fn npm_start_job(release_tag: &str) -> Job {
    Job::new("Start npm")
        .permissions(Permissions::default().actions(Level::Write))
        .add_step(
            Step::new("Start npm")
                .run(r#"gh workflow run npm.yml --ref main -f "tag=$RELEASE_TAG""#)
                .add_env(("GH_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_env(("GH_REPO", "${{ github.repository }}"))
                .add_env(("RELEASE_TAG", release_tag)),
        )
}

/// Create a job that publishes the binaries of a release to npm
///
/// There is no npm token. npm trusts this workflow and checks its identity
/// through OpenID Connect.
///
/// # Arguments
///
/// * `release_tag` - Tag of the published release
pub fn npm_publish_job(release_tag: &str) -> Job {
    Job::new("Publish to npm")
        .permissions(
            Permissions::default()
                .contents(Level::Read)
                .id_token(Level::Write),
        )
        .add_step(actions::checkout())
        .add_step(actions::setup_node())
        .add_step(
            Step::new("Create Packages")
                .run(BUILD_SCRIPT)
                .add_env(("GH_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_env(("GH_REPO", "${{ github.repository }}"))
                .add_env(("RELEASE_TAG", release_tag)),
        )
        .add_step(
            Step::new("Start Binary")
                .run(START_SCRIPT)
                .add_env(("RELEASE_TAG", release_tag)),
        )
        .add_step(Step::new("Publish Packages").run("packaging/npm/publish.sh packages"))
}
