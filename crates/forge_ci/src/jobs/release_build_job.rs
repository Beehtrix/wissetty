use derive_setters::Setters;
use gh_workflow::*;

use crate::actions;
use crate::release_matrix::ReleaseMatrix;

/// Names the binary after its target, then uploads it with its SHA-256 sum
const UPLOAD_SCRIPT: &str = r#"set -euo pipefail
cp "$BINARY_PATH" "$BINARY_NAME"
shasum -a 256 "$BINARY_NAME" > "$BINARY_NAME.sha256"
gh release upload "$RELEASE_TAG" "$BINARY_NAME" "$BINARY_NAME.sha256" --clobber"#;

/// Starts the binary and checks that it reports the version it was built for
const LAUNCH_SCRIPT: &str = r#"set -euo pipefail
launcher=
if [ "$LAUNCH" = qemu ]; then
  sudo apt-get update
  sudo apt-get install -y qemu-user libc6-arm64-cross libgcc-s1-arm64-cross
  launcher="qemu-aarch64 -L /usr/aarch64-linux-gnu"
fi
actual=$($launcher "$BINARY_PATH" --version)
echo "$actual"
if [ "$actual" != "wissetty ${VERSION#v}" ]; then
  echo "::error::expected version ${VERSION#v}"
  exit 1
fi"#;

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
                    .add_with(("args", "--locked --target ${{ matrix.target }}"))
                    .add_with(("use-cross", "${{ matrix.cross }}"))
                    .add_with(("cross-version", "0.2.5"))
                    .add_env(("RUSTFLAGS", "${{ env.RUSTFLAGS }}"))
                    .add_env(("APP_VERSION", value.version.to_string())),
            );

        let mut launch = Step::new("Launch Binary")
            .run(LAUNCH_SCRIPT)
            .if_condition(Expression::new("${{ matrix.launch != 'skip' }}"))
            .add_env(("LAUNCH", "${{ matrix.launch }}"))
            .add_env(("VERSION", value.version))
            .add_env(("BINARY_PATH", "${{ matrix.binary_path }}"));
        // The Windows runners default to PowerShell
        launch.value.shell = Some("bash".to_string());
        job = job.add_step(launch);

        if let Some(release_tag) = value.release_tag {
            let mut upload = Step::new("Upload to Release")
                .run(UPLOAD_SCRIPT)
                .add_env(("GH_TOKEN", "${{ secrets.GITHUB_TOKEN }}"))
                .add_env(("GH_REPO", "${{ github.repository }}"))
                .add_env(("RELEASE_TAG", release_tag))
                .add_env(("BINARY_PATH", "${{ matrix.binary_path }}"))
                .add_env(("BINARY_NAME", "${{ matrix.binary_name }}"));
            upload.value.shell = Some("bash".to_string());
            job = job.add_step(upload);
        }

        job
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    use pretty_assertions::assert_eq;

    use super::*;

    /// Runs the launch script for v3.0.0 against a binary with this body
    fn launch(binary: &str) -> bool {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wissetty");
        fs::write(&path, format!("#!/bin/sh\n{binary}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        Command::new("bash")
            .args(["-c", LAUNCH_SCRIPT])
            .env("LAUNCH", "direct")
            .env("VERSION", "v3.0.0")
            .env("BINARY_PATH", &path)
            .output()
            .unwrap()
            .status
            .success()
    }

    #[test]
    fn test_launch_accepts_only_a_working_binary_with_the_release_version() {
        let fixture = [
            "echo wissetty 3.0.0",
            "echo wissetty 0.1.0-dev",
            "echo wissetty 3.0.0; exit 1",
        ];

        let actual = fixture.map(launch);

        let expected = [true, false, false];
        assert_eq!(actual, expected);
    }
}
