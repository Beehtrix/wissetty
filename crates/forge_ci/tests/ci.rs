use forge_ci::workflows as workflow;

#[test]
fn generate() {
    workflow::generate_ci_workflow();
}

#[test]
fn test_all_targets_workflow() {
    workflow::generate_all_targets_workflow();
}

#[test]
fn test_release_drafter() {
    workflow::generate_release_drafter_workflow();
}

#[test]
fn test_release_workflow() {
    workflow::release_publish();
}

#[test]
fn test_labels_workflow() {
    workflow::generate_labels_workflow();
}

#[test]
fn test_stale_workflow() {
    workflow::generate_stale_workflow();
}

#[test]
fn test_autofix_workflow() {
    workflow::generate_autofix_workflow();
}

#[test]
fn test_audit_workflow() {
    workflow::generate_audit_workflow();
}

#[test]
fn test_licenses_workflow() {
    workflow::generate_licenses_workflow();
}

#[test]
fn test_npm_workflow() {
    workflow::generate_npm_workflow();
}

#[test]
fn test_sign_off_workflow() {
    workflow::generate_sign_off_workflow();
}

#[test]
fn test_plans_workflow() {
    workflow::generate_plans_workflow();
}

#[test]
fn test_title_workflow() {
    workflow::generate_title_workflow();
}
