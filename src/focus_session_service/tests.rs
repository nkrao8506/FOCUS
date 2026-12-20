use super::*;
use crate::category_service::CategoryService;
use crate::database::Database;
use crate::focus_session::SessionStatus;
use crate::project_service::ProjectService;
use crate::settings::Settings;
use crate::task_service::TaskService;
use chrono::{TimeZone, Utc};

fn time(seconds: i64) -> chrono::DateTime<Utc> {
    Utc.timestamp_opt(seconds, 0).unwrap()
}

fn active_task() -> (Database, Uuid) {
    let mut database = Database::in_memory().unwrap();
    let project_id = ProjectService::new()
        .create_project(&mut database, "Focus")
        .unwrap()
        .0;
    let category_id = CategoryService::new()
        .create_category(&mut database, project_id, "Tasks")
        .unwrap();
    let task_id = TaskService::new()
        .create_task(&mut database, category_id, "Task", None)
        .unwrap();
    (database, task_id)
}

#[test]
fn starts_and_recovers_configured_focus_session_from_database() {
    let (mut database, task_id) = active_task();
    let service = FocusSessionService::new();
    let settings = Settings::new(1, 5, 15, 4, true).unwrap();

    let id = service
        .start_configured_focus_session(&mut database, task_id, settings, time(1_000))
        .unwrap();

    let recovered = service
        .current_session(&mut database, time(1_010))
        .unwrap()
        .unwrap();
    assert_eq!(recovered.id(), id);
    assert_eq!(recovered.task_id(), Some(task_id));
    assert_eq!(recovered.remaining_seconds(time(1_010)), 50);
}

#[test]
fn pause_resume_and_cancel_are_persisted() {
    let (mut database, task_id) = active_task();
    let service = FocusSessionService::new();
    service
        .start_focus_session(&mut database, task_id, 100, time(1_000))
        .unwrap();

    service
        .pause_active_session(&mut database, time(1_030))
        .unwrap();
    assert_eq!(
        service
            .current_session(&mut database, time(1_100))
            .unwrap()
            .unwrap()
            .status(),
        SessionStatus::Paused
    );
    service
        .resume_active_session(&mut database, time(1_200))
        .unwrap();
    service.cancel_active_session(&mut database).unwrap();

    assert!(
        service
            .current_session(&mut database, time(1_201))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        service.list_sessions(&database).unwrap()[0].status(),
        SessionStatus::Cancelled
    );
}

#[test]
fn completion_is_persisted_when_timer_deadline_passes() {
    let (mut database, task_id) = active_task();
    let service = FocusSessionService::new();
    service
        .start_focus_session(&mut database, task_id, 10, time(1_000))
        .unwrap();

    let completed = service
        .current_session(&mut database, time(1_010))
        .unwrap()
        .unwrap();

    assert_eq!(completed.status(), SessionStatus::Completed);
    assert_eq!(completed.completed_at(), Some(time(1_010)));
    assert!(
        service
            .current_session(&mut database, time(1_011))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        service.list_sessions(&database).unwrap()[0].status(),
        SessionStatus::Completed
    );
}

#[test]
fn rejects_second_active_session_and_missing_task() {
    let (mut database, task_id) = active_task();
    let service = FocusSessionService::new();
    service
        .start_focus_session(&mut database, task_id, 30, time(1_000))
        .unwrap();

    assert_eq!(
        service.start_break_session(&mut database, SessionKind::ShortBreak, 10, time(1_001)),
        Err(FocusSessionServiceError::ActiveSessionExists)
    );
    assert_eq!(
        service.start_focus_session(&mut database, Uuid::new_v4(), 30, time(1_001)),
        Err(FocusSessionServiceError::TaskNotFound)
    );
}

#[test]
fn refuses_to_start_focus_session_for_archived_project_task() {
    let (mut database, task_id) = active_task();
    let task = TaskService::new()
        .get_task(&database, task_id)
        .unwrap()
        .unwrap();
    let category = CategoryService::new()
        .get_category(&database, task.category_id())
        .unwrap()
        .unwrap();
    ProjectService::new()
        .archive_project(&mut database, category.project_id())
        .unwrap();

    let result =
        FocusSessionService::new().start_focus_session(&mut database, task_id, 60, time(1_000));

    assert_eq!(result, Err(FocusSessionServiceError::ProjectArchived));
}

#[test]
fn recommends_a_long_break_at_the_configured_completed_focus_interval() {
    let (mut database, task_id) = active_task();
    let service = FocusSessionService::new();
    let interval = 4;

    for completed_count in 1..=interval {
        let started_at = time(1_000 + i64::from(completed_count) * 10);
        service
            .start_focus_session(&mut database, task_id, 1, started_at)
            .unwrap();
        service
            .current_session(&mut database, started_at + chrono::Duration::seconds(1))
            .unwrap();

        let expected = if completed_count == interval {
            SessionKind::LongBreak
        } else {
            SessionKind::ShortBreak
        };
        assert_eq!(
            service.next_break_kind(&database, interval).unwrap(),
            expected
        );

        if completed_count != interval {
            let break_started_at = started_at + chrono::Duration::seconds(2);
            service
                .start_break_session(&mut database, SessionKind::ShortBreak, 1, break_started_at)
                .unwrap();
            service
                .current_session(
                    &mut database,
                    break_started_at + chrono::Duration::seconds(1),
                )
                .unwrap();
        }
    }

    let long_break_started_at = time(1_100);
    service
        .start_break_session(
            &mut database,
            SessionKind::LongBreak,
            1,
            long_break_started_at,
        )
        .unwrap();
    service
        .current_session(
            &mut database,
            long_break_started_at + chrono::Duration::seconds(1),
        )
        .unwrap();
    assert_eq!(
        service.next_break_kind(&database, interval).unwrap(),
        SessionKind::ShortBreak
    );
}
