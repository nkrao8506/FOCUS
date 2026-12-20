use super::*;

#[test]
fn creates_project_with_valid_name() {
    let project = Project::new("GATE 2027");
    assert!(project.is_ok());
    let project = project.unwrap();
    assert_eq!(project.name, "gate 2027");
}
#[test]
fn rejects_empty_project_name() {
    let project = Project::new("");
    assert!(project.is_err());
}
#[test]
fn rejects_whitespace_only_project_name() {
    let project = Project::new("   ");
    assert!(project.is_err());
}
#[test]
fn trims_and_normalizes_project_name() {
    let project = Project::new("  Deep Learning  ").unwrap();
    assert_eq!(project.name, "deep learning");
}
#[test]
fn assigns_unique_ids_to_projects() {
    let first = Project::new("gate").unwrap();
    let second = Project::new("deep learning").unwrap();
    assert_ne!(first.id, second.id);
}
#[test]
fn new_project_is_not_archived() {
    let project = Project::new("gate").unwrap();
    assert!(project.archived_at.is_none());
}
#[test]
fn archives_an_active_project() {
    let mut project = Project::new("gate").unwrap();
    let result = project.archive();
    assert!(result.is_ok());
    assert!(project.is_archived());
}
#[test]
fn records_archival_timestamp() {
    let mut project = Project::new("gate").unwrap();
    project.archive().unwrap();
    assert!(project.archived_at().is_some());
}
#[test]
fn rejects_archiving_an_already_archived_project() {
    let mut project = Project::new("gate").unwrap();
    project.archive().unwrap();
    let result = project.archive();
    assert_eq!(result, Err(ProjectError::AlreadyArchived));
}
#[test]
fn preserves_original_archival_timestamp() {
    let mut project = Project::new("gate").unwrap();
    project.archive().unwrap();
    let original_timestamp = project.archived_at;
    let _ = project.archive();
    assert_eq!(project.archived_at, original_timestamp);
}
#[test]
fn records_project_creation_timestamp() {
    let before = Utc::now();
    let project = Project::new("gate").unwrap();
    let after = Utc::now();
    assert!(project.created_at >= before);
    assert!(project.created_at <= after);
}
#[test]
fn returns_normalized_project_name() {
    let project = Project::new("  GATE 2027  ").unwrap();
    assert_eq!(project.name(), "gate 2027");
}
#[test]
fn returns_project_id() {
    let project = Project::new("GATE 2027").unwrap();
    assert!(!project.id().is_nil());
}
#[test]
fn returns_project_creation_timestamp() {
    let project = Project::new("GATE 2027").unwrap();
    assert!(*project.created_at() <= Utc::now());
}

#[test]
fn new_projects_default_to_medium_priority() {
    let project = Project::new("Focus").unwrap();

    assert_eq!(project.priority(), ProjectPriority::Medium);
}

#[test]
fn project_priority_can_be_changed() {
    let mut project = Project::new("Focus").unwrap();

    project.set_priority(ProjectPriority::Critical);

    assert_eq!(project.priority(), ProjectPriority::Critical);
}

#[test]
fn archiving_preserves_project_priority() {
    let mut project = Project::new("Focus").unwrap();
    project.set_priority(ProjectPriority::High);

    project.archive().unwrap();

    assert_eq!(project.priority(), ProjectPriority::High);
}
