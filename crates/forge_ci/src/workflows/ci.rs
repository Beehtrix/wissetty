use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::{actions, jobs};

/// Generate the main CI workflow
///
/// It does not run when a label is added, because a pull request created with a
/// label would run it twice. Jobs that need a label are in
/// [`generate_all_targets_workflow`](super::generate_all_targets_workflow).
pub fn generate_ci_workflow() {
    // Create a basic build job for CI with coverage
    let build_job = Job::new("Build and Test")
        .permissions(Permissions::default().contents(Level::Read))
        .add_step(actions::checkout())
        .add_step(actions::stable_toolchain())
        // Without them the tests of the shell plugins in tmux are skipped
        .add_step(
            Step::new("Install tmux and ZSH")
                .run("sudo apt-get update && sudo apt-get install -y tmux zsh"),
        )
        .add_step(Step::new("Install cargo-llvm-cov").run("cargo install cargo-llvm-cov --locked"))
        .add_step(
            Step::new("Generate coverage")
                .run("cargo llvm-cov --all-features --workspace --lcov --output-path lcov.info"),
        );

    // Create a performance test job to ensure zsh rprompt stays fast
    let perf_test_job = Job::new("zsh-rprompt-performance")
        .name("Performance: zsh rprompt")
        .permissions(Permissions::default().contents(Level::Read))
        .add_step(actions::checkout())
        .add_step(actions::stable_toolchain())
        .add_step(
            Step::new("Run performance benchmark")
                .run("./scripts/benchmark.sh --threshold 60 zsh rprompt"),
        );

    let events = Event::default()
        .push(Push::default().add_branch("main"))
        .pull_request(
            PullRequest::default()
                .add_type(PullRequestType::Opened)
                .add_type(PullRequestType::Synchronize)
                .add_type(PullRequestType::Reopened)
                .add_branch("main"),
        );
    let workflow = Workflow::default()
        .name("ci")
        .add_env(RustFlags::deny("warnings"))
        .on(events)
        .permissions(Permissions::default().contents(Level::Read))
        .concurrency(Concurrency::default().group("${{ github.workflow }}-${{ github.ref }}"))
        .add_job("build", build_job)
        .add_job("zsh_rprompt_perf", perf_test_job)
        .add_job("bash_test", jobs::bash_test_job())
        .add_job("powershell_test", jobs::powershell_test_job());

    Generate::new(workflow).name("ci.yml").generate().unwrap();
}
