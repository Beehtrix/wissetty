use gh_workflow::generate::Generate;
use gh_workflow::*;

use crate::jobs::ReleaseBuilderJob;

/// Generate the workflow that builds the binaries of a published release and
/// attaches them to it
pub fn release_publish() {
    let release_build_job = ReleaseBuilderJob::new("${{ github.event.release.tag_name }}")
        .release_tag("${{ github.event.release.tag_name }}");

    let workflow = Workflow::default()
        .name("Release")
        .on(Event {
            release: Some(Release { types: vec![ReleaseType::Published] }),
            ..Event::default()
        })
        .permissions(Permissions::default().contents(Level::Read))
        .add_job("build_release", release_build_job.into_job());

    Generate::new(workflow)
        .name("release.yml")
        .generate()
        .unwrap();
}
