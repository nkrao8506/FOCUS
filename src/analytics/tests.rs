use super::*;
use crate::database::Database;
use crate::focus_session::{FocusSession, SessionKind};
use crate::project::Project;
use crate::repository::{
    CategoryRepository, FocusSessionRepository, ProjectRepository, TaskRepository,
};
use crate::task::{Task, TaskEvent};
use chrono::TimeZone;
use uuid::Uuid;

fn time(seconds: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(seconds, 0).unwrap()
}

#[test]
fn summarizes_task_completions_and_focus_sessions_in_half_open_period() {
    let mut database = Database::in_memory().unwrap();
    let project = Project::new("Focus").unwrap();
    let category = crate::category::Category::new(project.id(), "Tasks").unwrap();
    database.insert_project(&project).unwrap();
    database.insert_category(&category).unwrap();

    let in_period_task = Task::from_persistence(
        Uuid::new_v4(),
        category.id(),
        "Completed".to_string(),
        None,
        time(900),
        vec![
            TaskEvent::Completed {
                occurred_at: time(1_100),
            },
            TaskEvent::Reopened {
                occurred_at: time(1_150),
            },
            TaskEvent::Completed {
                occurred_at: time(1_200),
            },
        ],
    );
    database.insert_task(&in_period_task).unwrap();
    let outside_task = Task::from_persistence(
        Uuid::new_v4(),
        category.id(),
        "Outside".to_string(),
        None,
        time(900),
        vec![TaskEvent::Completed {
            occurred_at: time(2_000),
        }],
    );
    database.insert_task(&outside_task).unwrap();

    let mut completed_session =
        FocusSession::start(SessionKind::Focus, None, 500, time(1_000)).unwrap();
    completed_session.refresh(time(1_500));
    database.insert_session(&completed_session).unwrap();
    let mut outside_session =
        FocusSession::start(SessionKind::Focus, None, 1_000, time(2_000)).unwrap();
    outside_session.refresh(time(3_000));
    database.insert_session(&outside_session).unwrap();
    let mut break_session =
        FocusSession::start(SessionKind::ShortBreak, None, 300, time(1_100)).unwrap();
    break_session.refresh(time(1_400));
    database.insert_session(&break_session).unwrap();

    let period = AnalyticsPeriod::new(time(1_000), time(2_000)).unwrap();
    let summary = AnalyticsService.summarize(&database, period).unwrap();

    assert_eq!(summary.completed_task_events(), 2);
    assert_eq!(summary.completed_focus_sessions(), 1);
    assert_eq!(summary.planned_focus_seconds(), 500);
}

#[test]
fn rejects_empty_or_reversed_periods() {
    assert_eq!(
        AnalyticsPeriod::new(time(100), time(100)),
        Err(AnalyticsPeriodError::EndMustBeAfterStart)
    );
    assert_eq!(
        AnalyticsPeriod::new(time(200), time(100)),
        Err(AnalyticsPeriodError::EndMustBeAfterStart)
    );
}
