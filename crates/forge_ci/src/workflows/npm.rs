use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::jobs::npm_publish_job;

const RELEASE_TAG: &str = "${{ inputs.tag }}";

/// Generate the workflow that publishes the binaries of a release to npm.
///
/// The release starts it at the end. It is a separate workflow, so a problem
/// with npm cannot stop a release, and it can be run again for the same tag.
/// The settings of the npm packages contain the file name of this workflow.
pub fn generate_npm_workflow() {
    let tag = WorkflowDispatchInput::default()
        .description("Tag of the published release, for example v1.0.0")
        .required(true)
        .input_type("string");

    let workflow = Workflow::default()
        .name("npm")
        .on(Event {
            workflow_dispatch: Some(WorkflowDispatch {
                inputs: [("tag".to_string(), tag)].into_iter().collect(),
            }),
            ..Event::default()
        })
        .permissions(Permissions::default().contents(Level::Read))
        .concurrency(Concurrency::default().group("npm"))
        .add_job("publish", npm_publish_job(RELEASE_TAG));

    Generate::new(workflow).name("npm.yml").generate().unwrap();
}
