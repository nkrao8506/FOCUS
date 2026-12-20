use super::*;
use crate::database::Database;
use crate::project::ProjectPriority;
use uuid::Uuid;

fn new_service() -> (Database, ProjectService) {
    (Database::in_memory().unwrap(), ProjectService::new())
}

#[test]
fn new_service_contains_no_projects() {
    let (database, service) = new_service();

    assert!(service.list_projects(&database).unwrap().is_empty());
}

#[test]
fn creates_project_and_returns_its_id_and_name() {
    let (mut database, service) = new_service();

    let (id, name) = service.create_project(&mut database, "My Project").unwrap();

    assert_eq!(name, "my project");
    let projects = service.list_projects(&database).unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].id(), id);
}

#[test]
fn rejects_duplicate_project_names() {
    let (mut database, service) = new_service();

    service.create_project(&mut database, "Focus").unwrap();

    let result = service.create_project(&mut database, "Focus");

    assert_eq!(result, Err(ProjectServiceError::DuplicateName));
}

#[test]
fn rejects_duplicate_names_regardless_of_case() {
    let (mut database, service) = new_service();

    service.create_project(&mut database, "Focus").unwrap();

    let result = service.create_project(&mut database, "FOCUS");

    assert_eq!(result, Err(ProjectServiceError::DuplicateName));
}

#[test]
fn rejects_duplicate_names_with_surrounding_whitespace() {
    let (mut database, service) = new_service();

    service.create_project(&mut database, "Focus").unwrap();

    let result = service.create_project(&mut database, "  Focus  ");

    assert_eq!(result, Err(ProjectServiceError::DuplicateName));
}

#[test]
fn does_not_store_duplicate_project() {
    let (mut database, service) = new_service();

    service.create_project(&mut database, "Focus").unwrap();

    let _ = service.create_project(&mut database, "FOCUS");

    assert_eq!(service.list_projects(&database).unwrap().len(), 1);
}

#[test]
fn rejects_empty_project_name() {
    let (mut database, service) = new_service();

    let result = service.create_project(&mut database, "");

    assert_eq!(result, Err(ProjectServiceError::InvalidName));
}

#[test]
fn rejects_whitespace_only_project_name() {
    let (mut database, service) = new_service();

    let result = service.create_project(&mut database, "   ");

    assert_eq!(result, Err(ProjectServiceError::InvalidName));
}

#[test]
fn assigns_unique_ids_to_created_projects() {
    let (mut database, service) = new_service();

    let (first_id, _) = service.create_project(&mut database, "Focus").unwrap();
    let (second_id, _) = service.create_project(&mut database, "Nudge").unwrap();

    assert_ne!(first_id, second_id);
    assert_eq!(service.list_projects(&database).unwrap().len(), 2);
}

#[test]
fn retrieves_project_using_its_id() {
    // creates a project, captures its UUID, and then verifies that the service can retrieve that project using the UUID
    let (mut database, service) = new_service();

    let (project_id, project_name) = service.create_project(&mut database, "Focus").unwrap();
    let project = service.get_project(&database, project_id).unwrap();

    assert!(project.is_some());
    assert_eq!(project.unwrap().name(), project_name);
}

#[test]
fn returns_none_when_project_does_not_exist() {
    let (database, service) = new_service();

    let unknown_id = Uuid::new_v4();

    let project = service.get_project(&database, unknown_id).unwrap();

    assert!(project.is_none());
}

#[test]
fn archives_existing_project() {
    let (mut database, service) = new_service();

    let (project_id, _) = service.create_project(&mut database, "Focus").unwrap();

    service.archive_project(&mut database, project_id).unwrap();

    let project = service.get_project(&database, project_id).unwrap().unwrap();

    assert!(project.is_archived());
}

#[test]
fn returns_error_when_archiving_nonexistent_project() {
    let (mut database, service) = new_service();

    let unknown_id = Uuid::new_v4();

    let result = service.archive_project(&mut database, unknown_id);

    assert_eq!(result, Err(ProjectServiceError::ProjectNotFound));
}

#[test]
fn rejects_archiving_an_already_archived_project() {
    let (mut database, service) = new_service();

    let (project_id, _) = service.create_project(&mut database, "Focus").unwrap();

    // First archival should succeed.
    service.archive_project(&mut database, project_id).unwrap();

    // Second archival should fail.
    let result = service.archive_project(&mut database, project_id);

    assert_eq!(result, Err(ProjectServiceError::AlreadyArchived));
}

#[test]
fn archived_project_names_remain_reserved() {
    let (mut database, service) = new_service();

    let (project_id, _) = service.create_project(&mut database, "Focus").unwrap();

    service.archive_project(&mut database, project_id).unwrap();

    let result = service.create_project(&mut database, "Focus");

    assert_eq!(result, Err(ProjectServiceError::DuplicateName));
}

#[test]
fn changes_project_priority() {
    let (mut database, service) = new_service();
    let (project_id, _) = service.create_project(&mut database, "Focus").unwrap();

    service
        .set_project_priority(&mut database, project_id, ProjectPriority::Critical)
        .unwrap();

    assert_eq!(
        service
            .get_project(&database, project_id)
            .unwrap()
            .unwrap()
            .priority(),
        ProjectPriority::Critical
    );
}

#[test]
fn returns_error_when_changing_priority_for_a_nonexistent_project() {
    let (mut database, service) = new_service();

    let result = service.set_project_priority(&mut database, Uuid::new_v4(), ProjectPriority::High);

    assert_eq!(result, Err(ProjectServiceError::ProjectNotFound));
}

#[test]
fn projects_can_share_priorities_and_active_projects_can_be_filtered_by_priority() {
    let (mut database, service) = new_service();
    let (critical_id, _) = service.create_project(&mut database, "Critical").unwrap();
    let (first_high_id, _) = service.create_project(&mut database, "High One").unwrap();
    let (second_high_id, _) = service.create_project(&mut database, "High Two").unwrap();
    let (low_id, _) = service.create_project(&mut database, "Low").unwrap();

    service
        .set_project_priority(&mut database, critical_id, ProjectPriority::Critical)
        .unwrap();
    service
        .set_project_priority(&mut database, first_high_id, ProjectPriority::High)
        .unwrap();
    service
        .set_project_priority(&mut database, second_high_id, ProjectPriority::High)
        .unwrap();
    service
        .set_project_priority(&mut database, low_id, ProjectPriority::Low)
        .unwrap();

    let high_projects = service
        .list_active_projects_by_priority(&database, ProjectPriority::High)
        .unwrap();

    assert_eq!(high_projects.len(), 2);
    assert!(
        high_projects
            .iter()
            .all(|project| project.priority() == ProjectPriority::High)
    );
    assert_eq!(
        service
            .list_active_projects_by_priority(&database, ProjectPriority::Critical)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        service
            .list_active_projects_by_priority(&database, ProjectPriority::Medium)
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        service
            .list_active_projects_by_priority(&database, ProjectPriority::Low)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn changing_priority_is_allowed_after_archiving_and_archived_projects_are_not_active() {
    let (mut database, service) = new_service();
    let (project_id, _) = service.create_project(&mut database, "Focus").unwrap();
    service.archive_project(&mut database, project_id).unwrap();

    service
        .set_project_priority(&mut database, project_id, ProjectPriority::Critical)
        .unwrap();

    assert_eq!(
        service
            .get_project(&database, project_id)
            .unwrap()
            .unwrap()
            .priority(),
        ProjectPriority::Critical
    );
    assert!(
        service
            .list_active_projects_by_priority(&database, ProjectPriority::Critical)
            .unwrap()
            .is_empty()
    );
}
