use super::*;
use chrono::Utc;
use uuid::Uuid;

#[test]
fn creates_task_with_normalized_title_and_initial_values() {
    let category_id = Uuid::new_v4();
    let before = Utc::now();

    let task = Task::new(category_id, "  Write Tests  ", Some("Add focused coverage")).unwrap();

    let after = Utc::now();
    assert!(!task.id().is_nil());
    assert_eq!(task.category_id(), category_id);
    assert_eq!(task.title(), "Write Tests");
    assert_eq!(task.description(), Some("Add focused coverage"));
    assert!(*task.created_at() >= before);
    assert!(*task.created_at() <= after);
    assert!(!task.is_completed());
    assert!(task.events().is_empty());
}

#[test]
fn accepts_missing_description() {
    let task = Task::new(Uuid::new_v4(), "Read Rust", None).unwrap();

    assert_eq!(task.description(), None);
}

#[test]
fn rejects_empty_and_whitespace_only_titles() {
    for title in ["", "   "] {
        assert!(matches!(
            Task::new(Uuid::new_v4(), title, None),
            Err(TaskError::InvalidTitle)
        ));
    }
}

#[test]
fn completes_pending_task_and_records_event() {
    let mut task = Task::new(Uuid::new_v4(), "Implement Task", None).unwrap();
    let created_at = *task.created_at();

    task.complete().unwrap();

    assert!(task.is_completed());
    assert_eq!(task.events().len(), 1);
    assert!(matches!(
        task.events().first(),
        Some(TaskEvent::Completed { .. })
    ));
    assert_eq!(*task.created_at(), created_at);
    assert!(task.latest_completed_at().is_some());
}

#[test]
fn cannot_complete_an_already_completed_task() {
    let mut task = Task::new(Uuid::new_v4(), "Implement Task", None).unwrap();
    task.complete().unwrap();
    let events = task.events().to_vec();

    assert!(matches!(task.complete(), Err(TaskError::AlreadyCompleted)));
    assert_eq!(task.events(), events.as_slice());
}

#[test]
fn cannot_reopen_a_pending_task() {
    let mut task = Task::new(Uuid::new_v4(), "Implement Task", None).unwrap();

    assert!(matches!(task.reopen(), Err(TaskError::NotCompleted)));
    assert!(task.events().is_empty());
}

#[test]
fn reopening_preserves_history_and_task_can_be_completed_again() {
    let mut task = Task::new(Uuid::new_v4(), "Implement Task", None).unwrap();
    task.complete().unwrap();
    task.reopen().unwrap();

    assert!(!task.is_completed());
    assert_eq!(task.events().len(), 2);
    assert!(matches!(
        task.events().first(),
        Some(TaskEvent::Completed { .. })
    ));
    assert!(matches!(
        task.events().get(1),
        Some(TaskEvent::Reopened { .. })
    ));

    task.complete().unwrap();

    assert!(task.is_completed());
    assert_eq!(task.events().len(), 3);
    assert!(matches!(
        task.events().get(2),
        Some(TaskEvent::Completed { .. })
    ));
}

#[test]
fn latest_completion_time_remains_available_after_reopening() {
    let mut task = Task::new(Uuid::new_v4(), "Implement Task", None).unwrap();
    task.complete().unwrap();
    let first_completion = task.latest_completed_at().copied().unwrap();
    task.reopen().unwrap();

    assert_eq!(task.latest_completed_at(), Some(&first_completion));

    task.complete().unwrap();

    assert_eq!(task.events().len(), 3);
    let first_event_time = match task.events().first() {
        Some(TaskEvent::Completed { occurred_at }) => occurred_at,
        _ => panic!("first event should be the original completion"),
    };
    assert_eq!(first_event_time, &first_completion);
    let latest_completion = task.latest_completed_at().unwrap();
    assert!(matches!(
        task.events().last(),
        Some(TaskEvent::Completed { occurred_at }) if occurred_at == latest_completion
    ));
}
