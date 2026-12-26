use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::jobs::{ReleaseBuilderJob, check_release_job, license_check_job, publish_release_job};

const RELEASE_TAG: &str = "${{ inputs.tag }}";

/// Generate the workflow that builds the binaries of a draft release, starts
/// them, attaches them to the draft and then publishes it
pub fn release_publish() {
    let tag = WorkflowDispatchInput::default()
        .description("Tag of the draft release, for example v1.0.0")
        .required(true)
        .input_type("string");

    let build = ReleaseBuilderJob::new(RELEASE_TAG)
        .release_tag(RELEASE_TAG)
        .into_job()
        .add_needs("check_release")
        .add_needs("check_licenses");

    let workflow = Workflow::default()
        .name("Release")
        .on(Event {
            workflow_dispatch: Some(WorkflowDispatch {
                inputs: [("tag".to_string(), tag)].into_iter().collect(),
            }),
            ..Event::default()
        })
        .permissions(Permissions::default().contents(Level::Read))
        .concurrency(Concurrency::default().group("release"))
        .add_job("check_release", check_release_job(RELEASE_TAG))
        .add_job("check_licenses", license_check_job())
        .add_job("build_release", build)
        .add_job(
            "publish_release",
            publish_release_job(RELEASE_TAG).add_needs("build_release"),
        );

    Generate::new(workflow)
        .name("release.yml")
        .generate()
        .unwrap();
}
