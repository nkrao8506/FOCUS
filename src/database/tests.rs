use super::*;
use crate::category::Category;
use crate::focus_session::{FocusSession, SessionKind, SessionStatus};
use crate::project::{Project, ProjectPriority};
use crate::repository::{
    CategoryRepository, FocusSessionRepository, ProjectRepository, SettingsRepository,
    TaskRepository,
};
use crate::settings::Settings;
use crate::task::Task;
use chrono::{TimeZone, Utc};
use uuid::Uuid;

#[test]
fn initializes_versioned_schema_with_foreign_keys_enabled() {
    let database = Database::in_memory().unwrap();

    let migration_count: i64 = database
        .connection
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    let foreign_keys_enabled: i64 = database
        .connection
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .unwrap();

    assert_eq!(migration_count, 2);
    assert_eq!(database.schema_version().unwrap(), 2);
    assert_eq!(foreign_keys_enabled, 1);
}

#[test]
fn running_migrations_repeatedly_is_idempotent() {
    let mut database = Database::in_memory().unwrap();

    database.migrate().unwrap();
    database.migrate().unwrap();

    let migration_count: i64 = database
        .connection
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();

    assert_eq!(migration_count, 2);
}

#[test]
fn schema_enforces_category_project_relationship_and_scoped_name_uniqueness() {
    let database = Database::in_memory().unwrap();
    let created_at = "2026-01-01T00:00:00Z";
    let project_id = Uuid::new_v4().to_string();
    database
        .connection
        .execute(
            "INSERT INTO projects (id, name, priority, created_at) VALUES (?1, ?2, ?3, ?4)",
            [&project_id, "focus", "medium", created_at],
        )
        .unwrap();

    let missing_parent_result = database.connection.execute(
        "INSERT INTO categories (id, project_id, name, normalized_name, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        [
            Uuid::new_v4().to_string(),
            Uuid::new_v4().to_string(),
            "Inbox".to_string(),
            "inbox".to_string(),
            created_at.to_string(),
        ],
    );
    assert!(missing_parent_result.is_err());

    let category_id = Uuid::new_v4().to_string();
    database
        .connection
        .execute(
            "INSERT INTO categories (id, project_id, name, normalized_name, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            [
                category_id,
                project_id.clone(),
                "Inbox".to_string(),
                "inbox".to_string(),
                created_at.to_string(),
            ],
        )
        .unwrap();

    let duplicate_result = database.connection.execute(
        "INSERT INTO categories (id, project_id, name, normalized_name, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        [
            Uuid::new_v4().to_string(),
            project_id,
            " inbox ".to_string(),
            "inbox".to_string(),
            created_at.to_string(),
        ],
    );

    assert!(duplicate_result.is_err());
}

#[test]
fn database_file_keeps_records_across_reopens() {
    let path = std::env::temp_dir().join(format!("focus-{}.sqlite3", Uuid::new_v4()));
    let project_id = Uuid::new_v4().to_string();
    {
        let database = Database::open(&path).unwrap();
        database
            .connection
            .execute(
                "INSERT INTO projects (id, name, priority, created_at) VALUES (?1, ?2, ?3, ?4)",
                [&project_id, "focus", "medium", "2026-01-01T00:00:00Z"],
            )
            .unwrap();
    }

    let database = Database::open(&path).unwrap();
    let project_count: i64 = database
        .connection
        .query_row(
            "SELECT COUNT(*) FROM projects WHERE id = ?1",
            [&project_id],
            |row| row.get(0),
        )
        .unwrap();
    drop(database);
    std::fs::remove_file(path).unwrap();

    assert_eq!(project_count, 1);
}

#[test]
fn repositories_preserve_project_category_task_and_event_data_across_reopens() {
    let path = std::env::temp_dir().join(format!("focus-repository-{}.sqlite3", Uuid::new_v4()));
    let mut project = Project::new("Roadmap").unwrap();
    project.set_priority(ProjectPriority::Critical);
    project.archive().unwrap();
    let category = Category::new(project.id(), "Planning").unwrap();
    let mut task = Task::new(category.id(), "Ship milestone", None).unwrap();
    task.complete().unwrap();
    task.reopen().unwrap();
    let project_id = project.id();
    let category_id = category.id();
    let task_id = task.id();
    {
        let mut database = Database::open(&path).unwrap();
        database.insert_project(&project).unwrap();
        database.insert_category(&category).unwrap();
        database.insert_task(&task).unwrap();
    }

    let database = Database::open(&path).unwrap();
    let stored_project = database.find_project(project_id).unwrap().unwrap();
    let stored_category = database.find_category(category_id).unwrap().unwrap();
    let stored_task = database.find_task(task_id).unwrap().unwrap();
    drop(database);
    std::fs::remove_file(path).unwrap();

    assert_eq!(stored_project.priority(), ProjectPriority::Critical);
    assert!(stored_project.is_archived());
    assert_eq!(stored_category.project_id(), project_id);
    assert_eq!(stored_task.category_id(), category_id);
    assert_eq!(stored_task.events(), task.events());
    assert!(!stored_task.is_completed());
}

#[test]
fn inserting_a_task_and_events_rolls_back_atomically_on_event_failure() {
    let mut database = Database::in_memory().unwrap();
    let project = Project::new("Focus").unwrap();
    let category = Category::new(project.id(), "Planning").unwrap();
    let mut task = Task::new(category.id(), "Task", None).unwrap();
    task.complete().unwrap();
    database.insert_project(&project).unwrap();
    database.insert_category(&category).unwrap();
    database
        .connection
        .execute_batch(
            "CREATE TRIGGER reject_task_event BEFORE INSERT ON task_events
             BEGIN SELECT RAISE(FAIL, 'test failure'); END;",
        )
        .unwrap();

    assert!(database.insert_task(&task).is_err());
    let task_count: i64 = database
        .connection
        .query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get(0))
        .unwrap();

    assert_eq!(task_count, 0);
}

#[test]
fn settings_and_running_session_survive_database_reopen() {
    let path = std::env::temp_dir().join(format!("focus-session-{}.sqlite3", Uuid::new_v4()));
    let now = Utc.timestamp_opt(1_000, 0).unwrap();
    let settings = Settings::new(40, 8, 20, 3, false).unwrap();
    let session = FocusSession::start(SessionKind::Focus, None, 90, now).unwrap();
    let session_id = session.id();
    {
        let mut database = Database::open(&path).unwrap();
        database.save_settings(&settings).unwrap();
        database.insert_session(&session).unwrap();
    }

    let database = Database::open(&path).unwrap();
    let stored_settings = database.load_settings().unwrap().unwrap();
    let stored_session = database.find_session(session_id).unwrap().unwrap();
    drop(database);
    std::fs::remove_file(path).unwrap();

    assert_eq!(stored_settings, settings);
    assert_eq!(stored_session.status(), SessionStatus::Running);
    assert_eq!(
        stored_session.ends_at(),
        Some(now + chrono::Duration::seconds(90))
    );
}
