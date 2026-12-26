use gh_workflow::*;
use serde_json::json;

use crate::actions;

/// The last release of `ble.sh`, which distributions call stable
const BLESH_RELEASE: &str = "1a5c451c8baa71439a6be4ea0f92750de35a7620";
/// A nightly version of `ble.sh`
const BLESH_NIGHTLY: &str = "152942758f567e51fd17bdc7b3783d27b3c476aa";

/// Runs the terminal tests in the Bash that the job has built
const TEST: &str =
    "WISSETTY_TEST_BASH=\"$RUNNER_TEMP/bash/bash\" cargo test --locked -p forge_main --test bash";

/// Create a job that runs the Bash plugin in the oldest supported version, the
/// first one of the next major version and the newest one, each with two
/// versions of `ble.sh`
///
/// Bash 3.2, the one of macOS, only has to print a message.
pub fn bash_test_job() -> Job {
    Job::new("Test Bash Plugin")
        .name("Test Bash Plugin (${{ matrix.bash }})")
        .strategy(Strategy {
            fail_fast: Some(json!(false)),
            max_parallel: None,
            matrix: Some(json!({ "bash": ["3.2.57", "4.4.18", "5.0", "5.3"] })),
        })
        .permissions(Permissions::default().contents(Level::Read))
        .add_step(actions::checkout())
        .add_step(actions::stable_toolchain())
        .add_step(
            Step::new("Build Bash")
                .run("./scripts/bash-test-tools.sh bash \"$BASH_VERSION_TO_TEST\" \"$RUNNER_TEMP/bash\"")
                .add_env(("BASH_VERSION_TO_TEST", "${{ matrix.bash }}")),
        )
        .add_step(
            Step::new("Test with Readline")
                .run(TEST)
                .add_env(("WISSETTY_TEST_BASH_VERSION", "${{ matrix.bash }}")),
        )
        .add_step(blesh_step("Test with the ble.sh Release", BLESH_RELEASE))
        .add_step(blesh_step("Test with the ble.sh Nightly", BLESH_NIGHTLY))
}

/// Create a job that runs the Bash plugin on macOS, in the Bash of the system
/// and in the current one
pub fn bash_test_macos_job() -> Job {
    Job::new("Test Bash Plugin (macOS)")
        .runs_on("macos-latest")
        .permissions(Permissions::default().contents(Level::Read))
        .add_step(actions::checkout())
        .add_step(actions::stable_toolchain())
        .add_step(
            Step::new("Test with the Bash of macOS")
                .run("WISSETTY_TEST_BASH=/bin/bash cargo test --locked -p forge_main --test bash"),
        )
        .add_step(Step::new("Test with the Current Bash").run(
            "brew install bash\nWISSETTY_TEST_BASH=\"$(brew --prefix)/bin/bash\" WISSETTY_TEST_BASH_VERSION=5 cargo test --locked -p forge_main --test bash",
        ))
}

/// Builds a version of `ble.sh` and runs the tests that need it
fn blesh_step(name: &str, commit: &str) -> Step<Run> {
    Step::new(name)
        .run(format!(
            "./scripts/bash-test-tools.sh blesh {commit} \"$RUNNER_TEMP/{commit}\"\nWISSETTY_TEST_BLESH=\"$RUNNER_TEMP/{commit}/ble.sh\" {TEST} blesh::"
        ))
        .if_condition(Expression::new("matrix.bash != '3.2.57'"))
}
