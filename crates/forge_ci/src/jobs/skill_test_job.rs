use gh_workflow::*;
use serde_json::json;

use crate::actions;

/// Create a job that tests the built-in skills on macOS and Windows
///
/// The skills write files and bring shell scripts, which depend on the file
/// system, on Bash and on awk of the platform. The other tests run on Linux.
pub fn skill_test_job() -> Job {
    Job::new("Test Skills")
        .strategy(Strategy {
            fail_fast: Some(json!(false)),
            max_parallel: None,
            matrix: Some(json!({ "os": ["macos-latest", "windows-latest"] })),
        })
        .runs_on("${{ matrix.os }}")
        .permissions(Permissions::default().contents(Level::Read))
        .add_step(actions::checkout())
        .add_step(actions::stable_toolchain())
        .add_step(
            Step::new("Test Skill Files and List")
                .run("cargo test --locked -p forge_repo -p forge_main skill"),
        )
        .add_step(
            Step::new("Test Skill Output")
                .run("cargo test --locked -p forge_app skill_operation")
                .if_condition(Expression::new("runner.os == 'macOS'")),
        )
}
