use super::*;
use crate::category_service::CategoryService;
use crate::database::Database;
use crate::project_service::ProjectService;
use crate::task::TaskEvent;
use uuid::Uuid;

struct Fixture {
    database: Database,
    projects: ProjectService,
    categories: CategoryService,
    tasks: TaskService,
}

impl Fixture {
    fn new() -> Self {
        Self {
            database: Database::in_memory().unwrap(),
            projects: ProjectService::new(),
            categories: CategoryService::new(),
            tasks: TaskService::new(),
        }
    }

    fn create_project_and_category(
        &mut self,
        project_name: &str,
        category_name: &str,
    ) -> (Uuid, Uuid) {
        let project_id = self
            .projects
            .create_project(&mut self.database, project_name)
            .unwrap()
            .0;
        let category_id = self
            .categories
            .create_category(&mut self.database, project_id, category_name)
            .unwrap();
        (project_id, category_id)
    }

    fn create_task(&mut self, category_id: Uuid, title: &str) -> Uuid {
        self.tasks
            .create_task(&mut self.database, category_id, title, None)
            .unwrap()
    }
}

#[test]
fn new_task_service_contains_no_tasks_when_listed() {
    let fixture = Fixture::new();

    assert!(
        fixture
            .tasks
            .list_tasks(&fixture.database)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn creates_and_retrieves_task_for_an_active_project() {
    let mut fixture = Fixture::new();
    let (project_id, category_id) = fixture.create_project_and_category("Focus", "Tasks");

    let task_id = fixture
        .tasks
        .create_task(
            &mut fixture.database,
            category_id,
            " Write docs ",
            Some("Outline the README"),
        )
        .unwrap();

    let task = fixture
        .tasks
        .get_task(&fixture.database, task_id)
        .unwrap()
        .unwrap();
    assert!(!task_id.is_nil());
    assert_eq!(task.id(), task_id);
    assert_eq!(task.category_id(), category_id);
    assert_eq!(task.title(), "Write docs");
    assert_eq!(task.description(), Some("Outline the README"));
    assert!(!task.is_completed());
    assert_eq!(
        fixture
            .categories
            .get_category(&fixture.database, task.category_id())
            .unwrap()
            .unwrap()
            .project_id(),
        project_id
    );
}

#[test]
fn assigns_unique_ids_to_created_tasks() {
    let mut fixture = Fixture::new();
    let (_, category_id) = fixture.create_project_and_category("Focus", "Tasks");

    let first_id = fixture.create_task(category_id, "Task");
    let second_id = fixture.create_task(category_id, "Task");

    assert_ne!(first_id, second_id);
    assert_eq!(
        fixture.tasks.list_tasks(&fixture.database).unwrap().len(),
        2
    );
}

#[test]
fn rejects_creation_for_a_nonexistent_category() {
    let mut fixture = Fixture::new();

    let result = fixture
        .tasks
        .create_task(&mut fixture.database, Uuid::new_v4(), "Task", None);

    assert_eq!(result, Err(TaskServiceError::CategoryNotFound));
}

#[test]
fn rejects_creation_for_an_archived_project() {
    let mut fixture = Fixture::new();
    let (project_id, category_id) = fixture.create_project_and_category("Focus", "Tasks");
    fixture
        .projects
        .archive_project(&mut fixture.database, project_id)
        .unwrap();

    let result = fixture
        .tasks
        .create_task(&mut fixture.database, category_id, "Task", None);

    assert_eq!(result, Err(TaskServiceError::ProjectArchived));
}

#[test]
fn rejects_titles_that_fail_task_domain_validation() {
    let mut fixture = Fixture::new();
    let (_, category_id) = fixture.create_project_and_category("Focus", "Tasks");

    let result = fixture
        .tasks
        .create_task(&mut fixture.database, category_id, "   ", None);

    assert_eq!(result, Err(TaskServiceError::Task(TaskError::InvalidTitle)));
}

#[test]
fn permits_duplicate_titles_and_lists_tasks_by_project() {
    let mut fixture = Fixture::new();
    let (first_project_id, first_category_id) =
        fixture.create_project_and_category("First", "Inbox");
    let (_, second_category_id) = fixture.create_project_and_category("Second", "Inbox");
    let another_first_category_id = fixture
        .categories
        .create_category(&mut fixture.database, first_project_id, "Planning")
        .unwrap();
    fixture.create_task(first_category_id, "Same title");
    fixture.create_task(second_category_id, "Same title");
    fixture.create_task(another_first_category_id, "Another task");

    let all_tasks = fixture.tasks.list_tasks(&fixture.database).unwrap();
    let project_tasks = fixture
        .tasks
        .list_tasks_for_project(&fixture.database, first_project_id)
        .unwrap();

    assert_eq!(all_tasks.len(), 3);
    assert_eq!(project_tasks.len(), 2);
    assert!(project_tasks.iter().all(|task| {
        fixture
            .categories
            .get_category(&fixture.database, task.category_id())
            .unwrap()
            .unwrap()
            .project_id()
            == first_project_id
    }));
}

#[test]
fn returns_none_for_a_nonexistent_task() {
    let fixture = Fixture::new();

    assert!(
        fixture
            .tasks
            .get_task(&fixture.database, Uuid::new_v4())
            .unwrap()
            .is_none()
    );
}

#[test]
fn archived_project_tasks_remain_retrievable_and_listed() {
    let mut fixture = Fixture::new();
    let (project_id, category_id) = fixture.create_project_and_category("Focus", "Tasks");
    let task_id = fixture.create_task(category_id, "Historical task");
    fixture
        .projects
        .archive_project(&mut fixture.database, project_id)
        .unwrap();

    assert!(
        fixture
            .tasks
            .get_task(&fixture.database, task_id)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        fixture.tasks.list_tasks(&fixture.database).unwrap().len(),
        1
    );
    assert_eq!(
        fixture
            .tasks
            .list_tasks_for_project(&fixture.database, project_id)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn completes_and_reopens_a_task_with_persisted_history() {
    let mut fixture = Fixture::new();
    let (_, category_id) = fixture.create_project_and_category("Focus", "Tasks");
    let task_id = fixture.create_task(category_id, "Task");

    fixture
        .tasks
        .complete_task(&mut fixture.database, task_id)
        .unwrap();
    let completed = fixture
        .tasks
        .get_task(&fixture.database, task_id)
        .unwrap()
        .unwrap();
    assert!(completed.is_completed());
    assert!(matches!(
        completed.events().first(),
        Some(TaskEvent::Completed { .. })
    ));

    fixture
        .tasks
        .reopen_task(&mut fixture.database, task_id)
        .unwrap();
    let reopened = fixture
        .tasks
        .get_task(&fixture.database, task_id)
        .unwrap()
        .unwrap();
    assert!(!reopened.is_completed());
    assert_eq!(reopened.events().len(), 2);
    assert!(matches!(
        reopened.events().get(1),
        Some(TaskEvent::Reopened { .. })
    ));
}

#[test]
fn rejects_invalid_state_transitions_without_changing_persisted_history() {
    let mut fixture = Fixture::new();
    let (_, category_id) = fixture.create_project_and_category("Focus", "Tasks");
    let task_id = fixture.create_task(category_id, "Task");

    assert_eq!(
        fixture.tasks.reopen_task(&mut fixture.database, task_id),
        Err(TaskServiceError::Task(TaskError::NotCompleted))
    );
    assert_eq!(
        fixture
            .tasks
            .complete_task(&mut fixture.database, task_id)
            .unwrap(),
        ()
    );
    let events = fixture
        .tasks
        .get_task(&fixture.database, task_id)
        .unwrap()
        .unwrap()
        .events()
        .to_vec();

    assert_eq!(
        fixture.tasks.complete_task(&mut fixture.database, task_id),
        Err(TaskServiceError::Task(TaskError::AlreadyCompleted))
    );
    assert_eq!(
        fixture
            .tasks
            .get_task(&fixture.database, task_id)
            .unwrap()
            .unwrap()
            .events(),
        events.as_slice()
    );
}

#[test]
fn rejects_completing_a_task_when_its_project_is_archived() {
    let mut fixture = Fixture::new();
    let (project_id, category_id) = fixture.create_project_and_category("Focus", "Tasks");
    let task_id = fixture.create_task(category_id, "Task");
    fixture
        .projects
        .archive_project(&mut fixture.database, project_id)
        .unwrap();

    let result = fixture.tasks.complete_task(&mut fixture.database, task_id);

    assert_eq!(result, Err(TaskServiceError::ProjectArchived));
    let task = fixture
        .tasks
        .get_task(&fixture.database, task_id)
        .unwrap()
        .unwrap();
    assert!(!task.is_completed());
    assert!(task.events().is_empty());
}

#[test]
fn rejects_transitions_for_a_nonexistent_task() {
    let mut fixture = Fixture::new();

    assert_eq!(
        fixture
            .tasks
            .complete_task(&mut fixture.database, Uuid::new_v4()),
        Err(TaskServiceError::TaskNotFound)
    );
}
