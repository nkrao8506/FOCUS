use super::*;
use uuid::Uuid;

#[test]
fn new_service_contains_no_projects() {
    let service = ProjectService::new();

    assert!(service.list_projects().is_empty());
}

#[test]
fn creates_project_and_returns_its_id_and_name() {
    let mut service = ProjectService::new();

    let (id, name) = service.create_project("My Project").unwrap();

    assert_eq!(name, "my project");
    assert_eq!(service.list_projects().len(), 1);
    assert_eq!(service.list_projects()[0].id(), id);
}

#[test]
fn rejects_duplicate_project_names() {
    let mut service = ProjectService::new();

    service.create_project("Focus").unwrap();

    let result = service.create_project("Focus");

    assert_eq!(result, Err(ProjectServiceError::DuplicateName));
}

#[test]
fn rejects_duplicate_names_regardless_of_case() {
    let mut service = ProjectService::new();

    service.create_project("Focus").unwrap();

    let result = service.create_project("FOCUS");

    assert_eq!(result, Err(ProjectServiceError::DuplicateName));
}

#[test]
fn rejects_duplicate_names_with_surrounding_whitespace() {
    let mut service = ProjectService::new();

    service.create_project("Focus").unwrap();

    let result = service.create_project("  Focus  ");

    assert_eq!(result, Err(ProjectServiceError::DuplicateName));
}

#[test]
fn does_not_store_duplicate_project() {
    let mut service = ProjectService::new();

    service.create_project("Focus").unwrap();

    let _ = service.create_project("FOCUS");

    assert_eq!(service.list_projects().len(), 1);
}

#[test]
fn rejects_empty_project_name() {
    let mut service = ProjectService::new();

    let result = service.create_project("");

    assert_eq!(result, Err(ProjectServiceError::InvalidName));
}

#[test]
fn rejects_whitespace_only_project_name() {
    let mut service = ProjectService::new();

    let result = service.create_project("   ");

    assert_eq!(result, Err(ProjectServiceError::InvalidName));
}

#[test]
fn assigns_unique_ids_to_created_projects() {
    let mut service = ProjectService::new();

    let (first_id, _) = service.create_project("Focus").unwrap();
    let (second_id, _) = service.create_project("Nudge").unwrap();

    assert_ne!(first_id, second_id);
    assert_eq!(service.list_projects().len(), 2);
}

#[test]
fn retrieves_project_using_its_id() {
    // creates a project, captures its UUID, and then verifies that the service can retrieve that project using the UUID
    let mut service = ProjectService::new();

    let (project_id, project_name) = service.create_project("Focus").unwrap();
    let project = service.get_project(project_id);

    assert!(project.is_some());
    assert_eq!(project.unwrap().name(), project_name);
}

#[test]
fn returns_none_when_project_does_not_exist() {
    let service = ProjectService::new();

    let unknown_id = Uuid::new_v4();

    let project = service.get_project(unknown_id);

    assert!(project.is_none());
}

#[test]
fn archives_existing_project() {
    let mut service = ProjectService::new();

    let (project_id, _) = service.create_project("Focus").unwrap();

    service.archive_project(project_id).unwrap();

    let project = service.get_project(project_id).unwrap();

    assert!(project.is_archived());
}

#[test]
fn returns_error_when_archiving_nonexistent_project() {
    let mut service = ProjectService::new();

    let unknown_id = Uuid::new_v4();

    let result = service.archive_project(unknown_id);

    assert_eq!(result, Err(ProjectServiceError::ProjectNotFound));
}

#[test]
fn rejects_archiving_an_already_archived_project() {
    let mut service = ProjectService::new();

    let (project_id, _) = service.create_project("Focus").unwrap();

    // First archival should succeed.
    service.archive_project(project_id).unwrap();

    // Second archival should fail.
    let result = service.archive_project(project_id);

    assert_eq!(result, Err(ProjectServiceError::AlreadyArchived));
}

#[test]
fn archived_project_names_remain_reserved() {
    let mut service = ProjectService::new();

    let (project_id, _) = service.create_project("Focus").unwrap();

    service.archive_project(project_id).unwrap();

    let result = service.create_project("Focus");

    assert_eq!(result, Err(ProjectServiceError::DuplicateName));
}
