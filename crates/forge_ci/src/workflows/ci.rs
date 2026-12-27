use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::actions;
use crate::jobs::{self, ReleaseBuilderJob};

/// Generate the main CI workflow
pub fn generate_ci_workflow() {
    // Create a basic build job for CI with coverage
    let build_job = Job::new("Build and Test")
        .permissions(Permissions::default().contents(Level::Read))
        .add_step(actions::checkout())
        .add_step(actions::stable_toolchain())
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

    let draft_release_pr_job = jobs::create_draft_release_pr_job();
    let events = Event::default()
        .push(Push::default().add_branch("main"))
        .pull_request(
            PullRequest::default()
                .add_type(PullRequestType::Opened)
                .add_type(PullRequestType::Synchronize)
                .add_type(PullRequestType::Reopened)
                .add_type(PullRequestType::Labeled)
                .add_branch("main"),
        );
    let build_release_pr_job =
        ReleaseBuilderJob::new("${{ needs.draft_release_pr.outputs.crate_release_name }}")
            .into_job()
            .add_needs("draft_release_pr")
            .cond(all_targets());
    let skill_test_job = jobs::skill_test_job().cond(all_targets());
    let bash_test_macos_job = jobs::bash_test_macos_job().cond(all_targets());
    let workflow = Workflow::default()
        .name("ci")
        .add_env(RustFlags::deny("warnings"))
        .on(events)
        .permissions(Permissions::default().contents(Level::Read))
        .concurrency(Concurrency::default().group("${{ github.workflow }}-${{ github.ref }}"))
        .add_job("build", build_job)
        .add_job("zsh_rprompt_perf", perf_test_job)
        .add_job("draft_release_pr", draft_release_pr_job)
        .add_job("build_release_pr", build_release_pr_job)
        .add_job("skill_test", skill_test_job)
        .add_job("bash_test", jobs::bash_test_job())
        .add_job("bash_test_macos", bash_test_macos_job)
        .add_job("powershell_test", jobs::powershell_test_job());

    Generate::new(workflow).name("ci.yml").generate().unwrap();
}

/// Condition for jobs on the runners of other platforms, which a pull request
/// has to ask for with a label
fn all_targets() -> Expression {
    Expression::new(
        [
            "github.event_name == 'pull_request'",
            "contains(github.event.pull_request.labels.*.name, 'ci: build all targets')",
        ]
        .join(" && "),
    )
}
