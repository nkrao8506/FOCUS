use crate::category::Category;
use crate::database::{Database, DatabaseError};
use crate::focus_session::{FocusSession, FocusSessionPersistence, SessionKind, SessionStatus};
use crate::project::{Project, ProjectPriority};
use crate::repository::SettingsRepository;
use crate::repository::{
    CategoryRepository, FocusSessionRepository, ProjectRepository, TaskRepository,
};
use crate::settings::{Settings, SettingsError};
use crate::task::{Task, TaskEvent};
use chrono::{DateTime, Utc};
use rusqlite::{OptionalExtension, params};
use uuid::Uuid;

impl ProjectRepository for Database {
    fn insert_project(&mut self, project: &Project) -> Result<(), DatabaseError> {
        self.connection_mut().execute(
            "INSERT INTO projects (id, name, priority, created_at, archived_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                project.id().to_string(),
                project.name(),
                priority_name(project.priority()),
                project.created_at().to_rfc3339(),
                project.archived_at().map(DateTime::to_rfc3339),
            ],
        )?;
        Ok(())
    }

    fn find_project(&self, id: Uuid) -> Result<Option<Project>, DatabaseError> {
        let project = self
            .connection()
            .query_row(
                "SELECT id, name, priority, created_at, archived_at
                 FROM projects WHERE id = ?1",
                [id.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<String>>(4)?,
                    ))
                },
            )
            .optional()?;

        project.map(project_from_row).transpose()
    }

    fn list_projects(&self) -> Result<Vec<Project>, DatabaseError> {
        let mut statement = self.connection().prepare(
            "SELECT id, name, priority, created_at, archived_at FROM projects ORDER BY name",
        )?;
        let projects = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        projects.into_iter().map(project_from_row).collect()
    }

    fn update_project(&mut self, project: &Project) -> Result<bool, DatabaseError> {
        let changed = self.connection_mut().execute(
            "UPDATE projects
             SET name = ?2, priority = ?3, created_at = ?4, archived_at = ?5
             WHERE id = ?1",
            params![
                project.id().to_string(),
                project.name(),
                priority_name(project.priority()),
                project.created_at().to_rfc3339(),
                project.archived_at().map(DateTime::to_rfc3339),
            ],
        )?;
        Ok(changed != 0)
    }
}

impl CategoryRepository for Database {
    fn insert_category(&mut self, category: &Category) -> Result<(), DatabaseError> {
        self.connection_mut().execute(
            "INSERT INTO categories (id, project_id, name, normalized_name, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                category.id().to_string(),
                category.project_id().to_string(),
                category.name(),
                normalized_name(category.name()),
                category.created_at().to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    fn find_category(&self, id: Uuid) -> Result<Option<Category>, DatabaseError> {
        let category = self
            .connection()
            .query_row(
                "SELECT id, project_id, name, created_at FROM categories WHERE id = ?1",
                [id.to_string()],
                category_row,
            )
            .optional()?;
        category.map(category_from_row).transpose()
    }

    fn list_categories_for_project(
        &self,
        project_id: Uuid,
    ) -> Result<Vec<Category>, DatabaseError> {
        let mut statement = self.connection().prepare(
            "SELECT id, project_id, name, created_at
             FROM categories WHERE project_id = ?1 ORDER BY name",
        )?;
        let categories = statement
            .query_map([project_id.to_string()], category_row)?
            .collect::<Result<Vec<_>, _>>()?;

        categories.into_iter().map(category_from_row).collect()
    }

    fn update_category(&mut self, category: &Category) -> Result<bool, DatabaseError> {
        let changed = self.connection_mut().execute(
            "UPDATE categories
             SET project_id = ?2, name = ?3, normalized_name = ?4, created_at = ?5
             WHERE id = ?1",
            params![
                category.id().to_string(),
                category.project_id().to_string(),
                category.name(),
                normalized_name(category.name()),
                category.created_at().to_rfc3339(),
            ],
        )?;
        Ok(changed != 0)
    }
}

impl TaskRepository for Database {
    fn insert_task(&mut self, task: &Task) -> Result<(), DatabaseError> {
        let transaction = self.connection_mut().transaction()?;
        transaction.execute(
            "INSERT INTO tasks (id, category_id, title, description, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                task.id().to_string(),
                task.category_id().to_string(),
                task.title(),
                task.description(),
                task.created_at().to_rfc3339(),
            ],
        )?;

        for (sequence, event) in task.events().iter().enumerate() {
            insert_task_event(&transaction, task.id(), sequence, event)?;
        }

        transaction.commit()?;
        Ok(())
    }

    fn find_task(&self, id: Uuid) -> Result<Option<Task>, DatabaseError> {
        let task = self
            .connection()
            .query_row(
                "SELECT id, category_id, title, description, created_at
                 FROM tasks WHERE id = ?1",
                [id.to_string()],
                task_row,
            )
            .optional()?;

        task.map(|row| task_from_row(self.connection(), row))
            .transpose()
    }

    fn list_tasks(&self) -> Result<Vec<Task>, DatabaseError> {
        let mut statement = self.connection().prepare(
            "SELECT id, category_id, title, description, created_at FROM tasks ORDER BY created_at",
        )?;
        let rows = statement
            .query_map([], task_row)?
            .collect::<Result<Vec<_>, _>>()?;

        rows.into_iter()
            .map(|row| task_from_row(self.connection(), row))
            .collect()
    }

    fn append_task_event(
        &mut self,
        task_id: Uuid,
        event: &TaskEvent,
    ) -> Result<bool, DatabaseError> {
        let transaction = self.connection_mut().transaction()?;
        let latest_event: Option<String> = transaction
            .query_row(
                "SELECT event_type FROM task_events
                 WHERE task_id = ?1 ORDER BY sequence DESC LIMIT 1",
                [task_id.to_string()],
                |row| row.get(0),
            )
            .optional()?;

        let task_exists: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM tasks WHERE id = ?1)",
            [task_id.to_string()],
            |row| row.get(0),
        )?;
        if !task_exists {
            transaction.rollback()?;
            return Ok(false);
        }

        if !is_valid_transition(latest_event.as_deref(), event) {
            return Err(DatabaseError::InvalidStoredValue(
                "task event is not a valid state transition".to_string(),
            ));
        }

        let sequence: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(sequence) + 1, 0) FROM task_events WHERE task_id = ?1",
            [task_id.to_string()],
            |row| row.get(0),
        )?;
        transaction.execute(
            "INSERT INTO task_events (task_id, sequence, event_type, occurred_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                task_id.to_string(),
                sequence,
                event_name(event),
                event_time(event).to_rfc3339(),
            ],
        )?;
        transaction.commit()?;
        Ok(true)
    }
}

impl SettingsRepository for Database {
    fn load_settings(&self) -> Result<Option<Settings>, DatabaseError> {
        let mut statement = self
            .connection()
            .prepare("SELECT key, value FROM app_settings")?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<std::collections::HashMap<_, _>, _>>()?;
        if rows.is_empty() {
            return Ok(None);
        }

        let sound_enabled = match required_setting(&rows, "sound_enabled")? {
            "true" => true,
            "false" => false,
            other => {
                return Err(DatabaseError::InvalidStoredValue(format!(
                    "invalid sound_enabled setting: {other}"
                )));
            }
        };
        Settings::new(
            parse_setting_u32(&rows, "focus_minutes")?,
            parse_setting_u32(&rows, "short_break_minutes")?,
            parse_setting_u32(&rows, "long_break_minutes")?,
            parse_setting_u32(&rows, "sessions_until_long_break")?,
            sound_enabled,
        )
        .map(Some)
        .map_err(settings_error)
    }

    fn save_settings(&mut self, settings: &Settings) -> Result<(), DatabaseError> {
        let transaction = self.connection_mut().transaction()?;
        for (key, value) in [
            ("focus_minutes", settings.focus_minutes().to_string()),
            (
                "short_break_minutes",
                settings.short_break_minutes().to_string(),
            ),
            (
                "long_break_minutes",
                settings.long_break_minutes().to_string(),
            ),
            (
                "sessions_until_long_break",
                settings.sessions_until_long_break().to_string(),
            ),
            ("sound_enabled", settings.sound_enabled().to_string()),
        ] {
            transaction.execute(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }
}

impl FocusSessionRepository for Database {
    fn insert_session(&mut self, session: &FocusSession) -> Result<(), DatabaseError> {
        self.connection_mut().execute(
            "INSERT INTO focus_sessions (
                id, task_id, kind, status, planned_seconds, started_at, ends_at,
                paused_remaining_seconds, completed_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                session.id().to_string(),
                session.task_id().map(|id| id.to_string()),
                session_kind_name(session.kind()),
                session_status_name(session.status()),
                i64::from(session.planned_seconds()),
                session.started_at().to_rfc3339(),
                session.ends_at().map(|time| time.to_rfc3339()),
                session.paused_remaining_seconds().map(i64::from),
                session.completed_at().map(|time| time.to_rfc3339()),
            ],
        )?;
        Ok(())
    }

    fn find_session(&self, id: Uuid) -> Result<Option<FocusSession>, DatabaseError> {
        let row = self
            .connection()
            .query_row(
                "SELECT id, task_id, kind, status, planned_seconds, started_at, ends_at,
                        paused_remaining_seconds, completed_at
                 FROM focus_sessions WHERE id = ?1",
                [id.to_string()],
                session_row,
            )
            .optional()?;
        row.map(session_from_row).transpose()
    }

    fn find_active_session(&self) -> Result<Option<FocusSession>, DatabaseError> {
        let row = self
            .connection()
            .query_row(
                "SELECT id, task_id, kind, status, planned_seconds, started_at, ends_at,
                        paused_remaining_seconds, completed_at
                 FROM focus_sessions
                 WHERE status IN ('running', 'paused')
                 ORDER BY started_at LIMIT 1",
                [],
                session_row,
            )
            .optional()?;
        row.map(session_from_row).transpose()
    }

    fn list_sessions(&self) -> Result<Vec<FocusSession>, DatabaseError> {
        let mut statement = self.connection().prepare(
            "SELECT id, task_id, kind, status, planned_seconds, started_at, ends_at,
                    paused_remaining_seconds, completed_at
             FROM focus_sessions ORDER BY started_at",
        )?;
        statement
            .query_map([], session_row)?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(session_from_row)
            .collect()
    }

    fn update_session(&mut self, session: &FocusSession) -> Result<bool, DatabaseError> {
        let changed = self.connection_mut().execute(
            "UPDATE focus_sessions
             SET task_id = ?2, kind = ?3, status = ?4, planned_seconds = ?5,
                 started_at = ?6, ends_at = ?7, paused_remaining_seconds = ?8,
                 completed_at = ?9
             WHERE id = ?1",
            params![
                session.id().to_string(),
                session.task_id().map(|id| id.to_string()),
                session_kind_name(session.kind()),
                session_status_name(session.status()),
                i64::from(session.planned_seconds()),
                session.started_at().to_rfc3339(),
                session.ends_at().map(|time| time.to_rfc3339()),
                session.paused_remaining_seconds().map(i64::from),
                session.completed_at().map(|time| time.to_rfc3339()),
            ],
        )?;
        Ok(changed != 0)
    }
}

fn project_from_row(
    (id, name, priority, created_at, archived_at): (String, String, String, String, Option<String>),
) -> Result<Project, DatabaseError> {
    Ok(Project::from_persistence(
        parse_uuid(id)?,
        name,
        parse_priority(&priority)?,
        parse_datetime(created_at)?,
        archived_at.map(parse_datetime).transpose()?,
    ))
}

fn category_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<(String, String, String, String)> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
}

fn category_from_row(
    (id, project_id, name, created_at): (String, String, String, String),
) -> Result<Category, DatabaseError> {
    Ok(Category::from_persistence(
        parse_uuid(id)?,
        parse_uuid(project_id)?,
        name,
        parse_datetime(created_at)?,
    ))
}

fn task_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(String, String, String, Option<String>, String)> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
    ))
}

type SessionRow = (
    String,
    Option<String>,
    String,
    String,
    i64,
    String,
    Option<String>,
    Option<i64>,
    Option<String>,
);

fn session_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SessionRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
    ))
}

fn session_from_row(
    (
        id,
        task_id,
        kind,
        status,
        planned_seconds,
        started_at,
        ends_at,
        paused_remaining_seconds,
        completed_at,
    ): SessionRow,
) -> Result<FocusSession, DatabaseError> {
    Ok(FocusSession::from_persistence(FocusSessionPersistence {
        id: parse_uuid(id)?,
        task_id: task_id.map(parse_uuid).transpose()?,
        kind: parse_session_kind(&kind)?,
        status: parse_session_status(&status)?,
        planned_seconds: u32::try_from(planned_seconds).map_err(|error| {
            DatabaseError::InvalidStoredValue(format!("invalid planned duration: {error}"))
        })?,
        started_at: parse_datetime(started_at)?,
        ends_at: ends_at.map(parse_datetime).transpose()?,
        paused_remaining_seconds: paused_remaining_seconds
            .map(|seconds| {
                u32::try_from(seconds).map_err(|error| {
                    DatabaseError::InvalidStoredValue(format!("invalid paused duration: {error}"))
                })
            })
            .transpose()?,
        completed_at: completed_at.map(parse_datetime).transpose()?,
    }))
}

fn task_from_row(
    connection: &rusqlite::Connection,
    (id, category_id, title, description, created_at): (
        String,
        String,
        String,
        Option<String>,
        String,
    ),
) -> Result<Task, DatabaseError> {
    let task_id = parse_uuid(id)?;
    let mut statement = connection.prepare(
        "SELECT event_type, occurred_at FROM task_events
         WHERE task_id = ?1 ORDER BY sequence",
    )?;
    let events = statement
        .query_map([task_id.to_string()], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|(event_type, occurred_at)| {
            let occurred_at = parse_datetime(occurred_at)?;
            match event_type.as_str() {
                "completed" => Ok(TaskEvent::Completed { occurred_at }),
                "reopened" => Ok(TaskEvent::Reopened { occurred_at }),
                _ => Err(DatabaseError::InvalidStoredValue(format!(
                    "unknown task event type: {event_type}"
                ))),
            }
        })
        .collect::<Result<Vec<_>, DatabaseError>>()?;

    Ok(Task::from_persistence(
        task_id,
        parse_uuid(category_id)?,
        title,
        description,
        parse_datetime(created_at)?,
        events,
    ))
}

fn insert_task_event(
    transaction: &rusqlite::Transaction<'_>,
    task_id: Uuid,
    sequence: usize,
    event: &TaskEvent,
) -> Result<(), DatabaseError> {
    let sequence = i64::try_from(sequence)
        .map_err(|_| DatabaseError::InvalidStoredValue("too many task events".to_string()))?;
    transaction.execute(
        "INSERT INTO task_events (task_id, sequence, event_type, occurred_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            task_id.to_string(),
            sequence,
            event_name(event),
            event_time(event).to_rfc3339(),
        ],
    )?;
    Ok(())
}

fn is_valid_transition(previous: Option<&str>, event: &TaskEvent) -> bool {
    matches!(
        (previous, event),
        (None, TaskEvent::Completed { .. })
            | (Some("reopened"), TaskEvent::Completed { .. })
            | (Some("completed"), TaskEvent::Reopened { .. })
    )
}

fn event_name(event: &TaskEvent) -> &'static str {
    match event {
        TaskEvent::Completed { .. } => "completed",
        TaskEvent::Reopened { .. } => "reopened",
    }
}

fn event_time(event: &TaskEvent) -> &DateTime<Utc> {
    match event {
        TaskEvent::Completed { occurred_at } | TaskEvent::Reopened { occurred_at } => occurred_at,
    }
}

fn normalized_name(name: &str) -> String {
    name.trim().to_lowercase()
}

fn required_setting<'a>(
    settings: &'a std::collections::HashMap<String, String>,
    key: &str,
) -> Result<&'a str, DatabaseError> {
    settings
        .get(key)
        .map(String::as_str)
        .ok_or_else(|| DatabaseError::InvalidStoredValue(format!("missing setting: {key}")))
}

fn parse_setting_u32(
    settings: &std::collections::HashMap<String, String>,
    key: &str,
) -> Result<u32, DatabaseError> {
    required_setting(settings, key)?.parse().map_err(|error| {
        DatabaseError::InvalidStoredValue(format!("invalid setting {key}: {error}"))
    })
}

fn settings_error(error: SettingsError) -> DatabaseError {
    DatabaseError::InvalidStoredValue(format!("invalid persisted settings: {error:?}"))
}

fn session_kind_name(kind: SessionKind) -> &'static str {
    match kind {
        SessionKind::Focus => "focus",
        SessionKind::ShortBreak => "short_break",
        SessionKind::LongBreak => "long_break",
    }
}

fn parse_session_kind(value: &str) -> Result<SessionKind, DatabaseError> {
    match value {
        "focus" => Ok(SessionKind::Focus),
        "short_break" => Ok(SessionKind::ShortBreak),
        "long_break" => Ok(SessionKind::LongBreak),
        _ => Err(DatabaseError::InvalidStoredValue(format!(
            "invalid focus session kind: {value}"
        ))),
    }
}

fn session_status_name(status: SessionStatus) -> &'static str {
    match status {
        SessionStatus::Running => "running",
        SessionStatus::Paused => "paused",
        SessionStatus::Completed => "completed",
        SessionStatus::Cancelled => "cancelled",
    }
}

fn parse_session_status(value: &str) -> Result<SessionStatus, DatabaseError> {
    match value {
        "running" => Ok(SessionStatus::Running),
        "paused" => Ok(SessionStatus::Paused),
        "completed" => Ok(SessionStatus::Completed),
        "cancelled" => Ok(SessionStatus::Cancelled),
        _ => Err(DatabaseError::InvalidStoredValue(format!(
            "invalid focus session status: {value}"
        ))),
    }
}

fn parse_uuid(value: String) -> Result<Uuid, DatabaseError> {
    Uuid::parse_str(&value).map_err(|error| {
        DatabaseError::InvalidStoredValue(format!("invalid UUID {value}: {error}"))
    })
}

fn parse_datetime(value: String) -> Result<DateTime<Utc>, DatabaseError> {
    DateTime::parse_from_rfc3339(&value)
        .map(|datetime| datetime.with_timezone(&Utc))
        .map_err(|error| {
            DatabaseError::InvalidStoredValue(format!("invalid UTC timestamp {value}: {error}"))
        })
}

fn priority_name(priority: ProjectPriority) -> &'static str {
    match priority {
        ProjectPriority::Critical => "critical",
        ProjectPriority::High => "high",
        ProjectPriority::Medium => "medium",
        ProjectPriority::Low => "low",
    }
}

fn parse_priority(value: &str) -> Result<ProjectPriority, DatabaseError> {
    match value {
        "critical" => Ok(ProjectPriority::Critical),
        "high" => Ok(ProjectPriority::High),
        "medium" => Ok(ProjectPriority::Medium),
        "low" => Ok(ProjectPriority::Low),
        _ => Err(DatabaseError::InvalidStoredValue(format!(
            "invalid project priority: {value}"
        ))),
    }
}
