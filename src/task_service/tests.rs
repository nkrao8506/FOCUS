use super::*;
use crate::project_service::ProjectService;
use crate::task::TaskError;
use uuid::Uuid;

fn create_project(project_service: &mut ProjectService, name: &str) -> Uuid {
    project_service.create_project(name).unwrap().0
}

#[test]
fn new_task_service_contains_no_tasks_when_listed() {
    let service = TaskService::new();

    assert!(service.list_tasks().is_empty());
}

#[test]
fn creates_task_for_an_active_project() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    let mut task_service = TaskService::new();

    let task_id = task_service
        .create_task(
            &project_service,
            project_id,
            "Write docs",
            Some("Outline the README"),
        )
        .unwrap();

    assert!(!task_id.is_nil());
    assert_eq!(task_service.list_tasks().len(), 1);
    let task = task_service.list_tasks()[0];
    assert_eq!(task.id(), task_id);
    assert_eq!(task.project_id(), project_id);
    assert_eq!(task.title(), "Write docs");
    assert_eq!(task.description(), Some("Outline the README"));
    assert!(!task.is_completed());
}

#[test]
fn assigns_unique_ids_to_created_tasks() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    let mut task_service = TaskService::new();

    let first_id = task_service
        .create_task(&project_service, project_id, "Task", None)
        .unwrap();
    let second_id = task_service
        .create_task(&project_service, project_id, "Task", None)
        .unwrap();

    assert_ne!(first_id, second_id);
}

#[test]
fn rejects_creation_for_a_nonexistent_project() {
    let project_service = ProjectService::new();
    let mut task_service = TaskService::new();

    let result = task_service.create_task(&project_service, Uuid::new_v4(), "Task", None);

    assert_eq!(result, Err(TaskServiceError::ProjectNotFound));
}

#[test]
fn rejects_creation_for_an_archived_project() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    project_service.archive_project(project_id).unwrap();
    let mut task_service = TaskService::new();

    let result = task_service.create_task(&project_service, project_id, "Task", None);

    assert_eq!(result, Err(TaskServiceError::ProjectArchived));
}

#[test]
fn rejects_titles_that_fail_task_domain_validation() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    let mut task_service = TaskService::new();

    let result = task_service.create_task(&project_service, project_id, "   ", None);

    assert_eq!(result, Err(TaskServiceError::Task(TaskError::InvalidTitle)));
}

#[test]
fn permits_duplicate_titles_within_the_same_project() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    let mut task_service = TaskService::new();

    task_service
        .create_task(&project_service, project_id, "Same title", None)
        .unwrap();
    task_service
        .create_task(&project_service, project_id, "Same title", None)
        .unwrap();

    assert_eq!(task_service.list_tasks().len(), 2);
}

#[test]
fn permits_duplicate_titles_across_projects() {
    let mut project_service = ProjectService::new();
    let first_project_id = create_project(&mut project_service, "First");
    let second_project_id = create_project(&mut project_service, "Second");
    let mut task_service = TaskService::new();

    task_service
        .create_task(&project_service, first_project_id, "Same title", None)
        .unwrap();
    task_service
        .create_task(&project_service, second_project_id, "Same title", None)
        .unwrap();

    assert_eq!(task_service.list_tasks().len(), 2);
}

#[test]
fn retrieves_task_by_id() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    let mut task_service = TaskService::new();
    let task_id = task_service
        .create_task(&project_service, project_id, "Task", None)
        .unwrap();

    let task = task_service.get_task(task_id).unwrap();

    assert_eq!(task.id(), task_id);
    assert_eq!(task.project_id(), project_id);
}

#[test]
fn returns_none_for_a_nonexistent_task() {
    let task_service = TaskService::new();

    assert!(task_service.get_task(Uuid::new_v4()).is_none());
}

#[test]
fn lists_tasks_for_only_the_requested_project() {
    let mut project_service = ProjectService::new();
    let first_project_id = create_project(&mut project_service, "First");
    let second_project_id = create_project(&mut project_service, "Second");
    let mut task_service = TaskService::new();
    task_service
        .create_task(&project_service, first_project_id, "First task", None)
        .unwrap();
    task_service
        .create_task(&project_service, second_project_id, "Second task", None)
        .unwrap();
    task_service
        .create_task(
            &project_service,
            first_project_id,
            "Another first task",
            None,
        )
        .unwrap();

    let all_tasks = task_service.list_tasks();
    let first_project_tasks = task_service.list_tasks_for_project(first_project_id);

    assert_eq!(all_tasks.len(), 3);
    assert_eq!(first_project_tasks.len(), 2);
    assert!(
        first_project_tasks
            .iter()
            .all(|task| task.project_id() == first_project_id)
    );
}

#[test]
fn archived_project_tasks_remain_retrievable_and_listed() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    let mut task_service = TaskService::new();
    let task_id = task_service
        .create_task(&project_service, project_id, "Historical task", None)
        .unwrap();
    project_service.archive_project(project_id).unwrap();

    assert!(task_service.get_task(task_id).is_some());
    assert_eq!(task_service.list_tasks().len(), 1);
    assert_eq!(task_service.list_tasks_for_project(project_id).len(), 1);
}

#[test]
fn completes_an_existing_pending_task_and_records_its_event() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    let mut task_service = TaskService::new();
    let task_id = task_service
        .create_task(&project_service, project_id, "Task", None)
        .unwrap();

    task_service
        .complete_task(&project_service, task_id)
        .unwrap();

    let task = task_service.get_task(task_id).unwrap();
    assert!(task.is_completed());
    assert_eq!(task.events().len(), 1);
    assert!(matches!(
        task.events().first(),
        Some(crate::task::TaskEvent::Completed { .. })
    ));
}

#[test]
fn rejects_completing_an_already_completed_task_without_changing_history() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    let mut task_service = TaskService::new();
    let task_id = task_service
        .create_task(&project_service, project_id, "Task", None)
        .unwrap();
    task_service
        .complete_task(&project_service, task_id)
        .unwrap();
    let events = task_service.get_task(task_id).unwrap().events().to_vec();

    let result = task_service.complete_task(&project_service, task_id);

    assert_eq!(
        result,
        Err(TaskServiceError::Task(TaskError::AlreadyCompleted))
    );
    assert_eq!(
        task_service.get_task(task_id).unwrap().events(),
        events.as_slice()
    );
}

#[test]
fn rejects_completing_a_nonexistent_task() {
    let project_service = ProjectService::new();
    let mut task_service = TaskService::new();

    let result = task_service.complete_task(&project_service, Uuid::new_v4());

    assert_eq!(result, Err(TaskServiceError::TaskNotFound));
}

#[test]
fn rejects_completing_a_task_when_its_project_is_missing() {
    let mut original_project_service = ProjectService::new();
    let project_id = create_project(&mut original_project_service, "Focus");
    let mut task_service = TaskService::new();
    let task_id = task_service
        .create_task(&original_project_service, project_id, "Task", None)
        .unwrap();
    let missing_project_service = ProjectService::new();

    let result = task_service.complete_task(&missing_project_service, task_id);

    assert_eq!(result, Err(TaskServiceError::ProjectNotFound));
    assert!(!task_service.get_task(task_id).unwrap().is_completed());
}

#[test]
fn rejects_completing_a_task_when_its_project_is_archived() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    let mut task_service = TaskService::new();
    let task_id = task_service
        .create_task(&project_service, project_id, "Task", None)
        .unwrap();
    project_service.archive_project(project_id).unwrap();

    let result = task_service.complete_task(&project_service, task_id);

    assert_eq!(result, Err(TaskServiceError::ProjectArchived));
    assert!(!task_service.get_task(task_id).unwrap().is_completed());
    assert!(task_service.get_task(task_id).unwrap().events().is_empty());
}

#[test]
fn reopens_a_completed_task_and_preserves_its_history() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    let mut task_service = TaskService::new();
    let task_id = task_service
        .create_task(&project_service, project_id, "Task", None)
        .unwrap();
    task_service
        .complete_task(&project_service, task_id)
        .unwrap();
    let original_completion = task_service.get_task(task_id).unwrap().events()[0].clone();

    task_service.reopen_task(&project_service, task_id).unwrap();

    let task = task_service.get_task(task_id).unwrap();
    assert!(!task.is_completed());
    assert_eq!(task.events().len(), 2);
    assert_eq!(task.events()[0], original_completion);
    assert!(matches!(
        task.events().get(1),
        Some(crate::task::TaskEvent::Reopened { .. })
    ));
}

#[test]
fn rejects_reopening_a_pending_task() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    let mut task_service = TaskService::new();
    let task_id = task_service
        .create_task(&project_service, project_id, "Task", None)
        .unwrap();

    let result = task_service.reopen_task(&project_service, task_id);

    assert_eq!(result, Err(TaskServiceError::Task(TaskError::NotCompleted)));
    assert!(task_service.get_task(task_id).unwrap().events().is_empty());
}

#[test]
fn rejects_reopening_a_nonexistent_task() {
    let project_service = ProjectService::new();
    let mut task_service = TaskService::new();

    let result = task_service.reopen_task(&project_service, Uuid::new_v4());

    assert_eq!(result, Err(TaskServiceError::TaskNotFound));
}

#[test]
fn rejects_reopening_a_task_when_its_project_is_missing() {
    let mut original_project_service = ProjectService::new();
    let project_id = create_project(&mut original_project_service, "Focus");
    let mut task_service = TaskService::new();
    let task_id = task_service
        .create_task(&original_project_service, project_id, "Task", None)
        .unwrap();
    task_service
        .complete_task(&original_project_service, task_id)
        .unwrap();
    let missing_project_service = ProjectService::new();

    let result = task_service.reopen_task(&missing_project_service, task_id);

    assert_eq!(result, Err(TaskServiceError::ProjectNotFound));
    assert!(task_service.get_task(task_id).unwrap().is_completed());
}

#[test]
fn rejects_reopening_a_task_when_its_project_is_archived() {
    let mut project_service = ProjectService::new();
    let project_id = create_project(&mut project_service, "Focus");
    let mut task_service = TaskService::new();
    let task_id = task_service
        .create_task(&project_service, project_id, "Task", None)
        .unwrap();
    task_service
        .complete_task(&project_service, task_id)
        .unwrap();
    project_service.archive_project(project_id).unwrap();

    let result = task_service.reopen_task(&project_service, task_id);

    assert_eq!(result, Err(TaskServiceError::ProjectArchived));
    let task = task_service.get_task(task_id).unwrap();
    assert!(task.is_completed());
    assert_eq!(task.events().len(), 1);
}
