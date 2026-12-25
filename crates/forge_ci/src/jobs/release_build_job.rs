use derive_setters::Setters;
use gh_workflow::*;

use crate::actions;
use crate::release_matrix::ReleaseMatrix;

/// Names the binary after its target, then uploads it with its SHA-256 sum
const UPLOAD_SCRIPT: &str = r#"set -euo pipefail
cp "$BINARY_PATH" "$BINARY_NAME"
shasum -a 256 "$BINARY_NAME" > "$BINARY_NAME.sha256"
gh release upload "$RELEASE_TAG" "$BINARY_NAME" "$BINARY_NAME.sha256" --clobber"#;

#[derive(Clone, Default, Setters)]
#[setters(strip_option, into)]
pub struct ReleaseBuilderJob {
    // Required to burn into the binary
    pub version: String,

    // When provided, the binaries are uploaded to the release with this tag
    pub release_tag: Option<String>,
}

impl ReleaseBuilderJob {
    pub fn new(version: impl AsRef<str>) -> Self {
        Self { version: version.as_ref().to_string(), release_tag: None }
    }

    pub fn into_job(self) -> Job {
        self.into()
    }
}

impl From<ReleaseBuilderJob> for Job {
    fn from(value: ReleaseBuilderJob) -> Job {
        // Only a build that uploads to a release may write to the repository
        let contents = if value.release_tag.is_some() {
            Level::Write
        } else {
            Level::Read
        };

        let mut job = Job::new("build-release")
            .strategy(Strategy {
                fail_fast: None,
                max_parallel: None,
                matrix: Some(ReleaseMatrix::default().into()),
            })
            .runs_on("${{ matrix.os }}")
            .permissions(Permissions::default().contents(contents))
            .add_step(actions::checkout())
            // Install Rust with cross-compilation target
            .add_step(
                actions::cross_toolchain()
                    .with(("target", "${{ matrix.target }}"))
                    .if_condition(Expression::new("${{ matrix.cross == 'false' }}")),
            )
            // Explicitly add the target to ensure it's available
            .add_step(
                Step::new("Add Rust target")
                    .run("rustup target add ${{ matrix.target }}")
                    .if_condition(Expression::new("${{ matrix.cross == 'false' }}")),
            )
            // Build add link flags
            .add_step(
                Step::new("Set Rust Flags")
                    .run(r#"echo "RUSTFLAGS=-C target-feature=+crt-static" >> $GITHUB_ENV"#)
                    .if_condition(Expression::new(
                        "!(contains(matrix.target, '-unknown-linux-') || contains(matrix.target, '-android'))",
                    )),
            )
            // Build release binary
            .add_step(
                actions::cargo("Build Binary")
                    .add_with(("command", "build --release"))
                    .add_with(("args", "--target ${{ matrix.target }}"))
                    .add_with(("use-cross", "${{ matrix.cross }}"))
                    .add_with(("cross-version", "0.2.5"))
                    .add_env(("RUSTFLAGS", "${{ env.RUSTFLAGS }}"))
                    .add_env(("APP_VERSION", value.version.to_string())),
            );

        if let Some(release_tag) = value.release_tag {
            let mut upload = Step::new("Upload to Release")
                .run(UPLOAD_SCRIPT)
                .add_env(("GH_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_env(("GH_REPO", "${{ github.repository }}"))
                .add_env(("RELEASE_TAG", release_tag))
                .add_env(("BINARY_PATH", "${{ matrix.binary_path }}"))
                .add_env(("BINARY_NAME", "${{ matrix.binary_name }}"));
            // The Windows runners default to PowerShell
            upload.value.shell = Some("bash".to_string());
            job = job.add_step(upload);
        }

        job
    }
}
