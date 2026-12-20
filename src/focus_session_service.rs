use crate::database::DatabaseError;
use crate::focus_session::{FocusSession, FocusSessionError, SessionKind, SessionStatus};
use crate::project::Project;
use crate::repository::{
    CategoryRepository, FocusSessionRepository, ProjectRepository, TaskRepository,
};
use crate::settings::Settings;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum FocusSessionServiceError {
    #[error("a focus session is already active")]
    ActiveSessionExists,
    #[error("no active focus session was found")]
    ActiveSessionNotFound,
    #[error("task was not found")]
    TaskNotFound,
    #[error("category was not found")]
    CategoryNotFound,
    #[error("project was not found")]
    ProjectNotFound,
    #[error("project is archived")]
    ProjectArchived,
    #[error("duration is too large")]
    DurationTooLarge,
    #[error("duration must be positive")]
    InvalidDuration,
    #[error("sessions until long break must be positive")]
    InvalidInterval,
    #[error("only short and long breaks can be started as breaks")]
    InvalidSessionKind,
    #[error("invalid focus session transition")]
    InvalidTransition,
    #[error(transparent)]
    Persistence(#[from] DatabaseError),
}

impl PartialEq for FocusSessionServiceError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::ActiveSessionExists, Self::ActiveSessionExists)
            | (Self::ActiveSessionNotFound, Self::ActiveSessionNotFound)
            | (Self::TaskNotFound, Self::TaskNotFound)
            | (Self::CategoryNotFound, Self::CategoryNotFound)
            | (Self::ProjectNotFound, Self::ProjectNotFound)
            | (Self::ProjectArchived, Self::ProjectArchived)
            | (Self::DurationTooLarge, Self::DurationTooLarge)
            | (Self::InvalidDuration, Self::InvalidDuration)
            | (Self::InvalidInterval, Self::InvalidInterval)
            | (Self::InvalidSessionKind, Self::InvalidSessionKind)
            | (Self::InvalidTransition, Self::InvalidTransition) => true,
            (Self::Persistence(left), Self::Persistence(right)) => {
                left.to_string() == right.to_string()
            }
            _ => false,
        }
    }
}

impl Eq for FocusSessionServiceError {}

#[derive(Default)]
pub struct FocusSessionService;

impl FocusSessionService {
    pub fn new() -> Self {
        Self
    }

    pub fn start_configured_focus_session(
        &self,
        repository: &mut (
                 impl ProjectRepository + CategoryRepository + TaskRepository + FocusSessionRepository
             ),
        task_id: Uuid,
        settings: Settings,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<Uuid, FocusSessionServiceError> {
        let duration = settings
            .focus_minutes()
            .checked_mul(60)
            .ok_or(FocusSessionServiceError::DurationTooLarge)?;
        self.start_focus_session(repository, task_id, duration, now)
    }

    pub fn start_focus_session(
        &self,
        repository: &mut (
                 impl ProjectRepository + CategoryRepository + TaskRepository + FocusSessionRepository
             ),
        task_id: Uuid,
        planned_seconds: u32,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<Uuid, FocusSessionServiceError> {
        let task = repository
            .find_task(task_id)?
            .ok_or(FocusSessionServiceError::TaskNotFound)?;
        let category = repository
            .find_category(task.category_id())?
            .ok_or(FocusSessionServiceError::CategoryNotFound)?;
        let project = repository
            .find_project(category.project_id())?
            .ok_or(FocusSessionServiceError::ProjectNotFound)?;
        ensure_project_active(&project)?;
        self.start_session(
            repository,
            SessionKind::Focus,
            Some(task_id),
            planned_seconds,
            now,
        )
    }

    pub fn start_break_session(
        &self,
        repository: &mut impl FocusSessionRepository,
        kind: SessionKind,
        planned_seconds: u32,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<Uuid, FocusSessionServiceError> {
        if !matches!(kind, SessionKind::ShortBreak | SessionKind::LongBreak) {
            return Err(FocusSessionServiceError::InvalidSessionKind);
        }
        self.start_session(repository, kind, None, planned_seconds, now)
    }

    pub fn current_session(
        &self,
        repository: &mut impl FocusSessionRepository,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<Option<FocusSession>, FocusSessionServiceError> {
        let Some(mut session) = repository.find_active_session()? else {
            return Ok(None);
        };
        if session.refresh(now) && !repository.update_session(&session)? {
            return Err(FocusSessionServiceError::ActiveSessionNotFound);
        }
        Ok(Some(session))
    }

    pub fn pause_active_session(
        &self,
        repository: &mut impl FocusSessionRepository,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), FocusSessionServiceError> {
        let mut session = repository
            .find_active_session()?
            .ok_or(FocusSessionServiceError::ActiveSessionNotFound)?;
        let result = session.pause(now);
        if session.status() == SessionStatus::Completed {
            persist_session(repository, &session)?;
            return Err(FocusSessionServiceError::InvalidTransition);
        } else {
            result.map_err(map_transition_error)?;
            persist_session(repository, &session)?;
        }
        Ok(())
    }

    pub fn resume_active_session(
        &self,
        repository: &mut impl FocusSessionRepository,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), FocusSessionServiceError> {
        let mut session = repository
            .find_active_session()?
            .ok_or(FocusSessionServiceError::ActiveSessionNotFound)?;
        session.resume(now).map_err(map_transition_error)?;
        persist_session(repository, &session)
    }

    pub fn cancel_active_session(
        &self,
        repository: &mut impl FocusSessionRepository,
    ) -> Result<(), FocusSessionServiceError> {
        let mut session = repository
            .find_active_session()?
            .ok_or(FocusSessionServiceError::ActiveSessionNotFound)?;
        session.cancel().map_err(map_transition_error)?;
        persist_session(repository, &session)
    }

    pub fn list_sessions(
        &self,
        repository: &impl FocusSessionRepository,
    ) -> Result<Vec<FocusSession>, FocusSessionServiceError> {
        Ok(repository.list_sessions()?)
    }

    pub fn next_break_kind(
        &self,
        repository: &impl FocusSessionRepository,
        sessions_until_long_break: u32,
    ) -> Result<SessionKind, FocusSessionServiceError> {
        if sessions_until_long_break == 0 {
            return Err(FocusSessionServiceError::InvalidInterval);
        }
        let sessions = repository.list_sessions()?;
        let last_long_break = sessions
            .iter()
            .filter(|session| {
                session.kind() == SessionKind::LongBreak
                    && session.status() == SessionStatus::Completed
            })
            .filter_map(FocusSession::completed_at)
            .max();
        let completed_focus_sessions = sessions
            .iter()
            .filter(|session| {
                session.kind() == SessionKind::Focus
                    && session.status() == SessionStatus::Completed
                    && session.completed_at().is_some_and(|completed_at| {
                        last_long_break.is_none_or(|last_break| completed_at > last_break)
                    })
            })
            .count();
        if completed_focus_sessions >= sessions_until_long_break as usize {
            Ok(SessionKind::LongBreak)
        } else {
            Ok(SessionKind::ShortBreak)
        }
    }

    fn start_session(
        &self,
        repository: &mut impl FocusSessionRepository,
        kind: SessionKind,
        task_id: Option<Uuid>,
        planned_seconds: u32,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<Uuid, FocusSessionServiceError> {
        if repository.find_active_session()?.is_some() {
            return Err(FocusSessionServiceError::ActiveSessionExists);
        }
        let session = FocusSession::start(kind, task_id, planned_seconds, now)
            .map_err(map_transition_error)?;
        let session_id = session.id();
        repository.insert_session(&session)?;
        Ok(session_id)
    }
}

fn persist_session(
    repository: &mut impl FocusSessionRepository,
    session: &FocusSession,
) -> Result<(), FocusSessionServiceError> {
    if repository.update_session(session)? {
        Ok(())
    } else {
        Err(FocusSessionServiceError::ActiveSessionNotFound)
    }
}

fn ensure_project_active(project: &Project) -> Result<(), FocusSessionServiceError> {
    if project.is_archived() {
        return Err(FocusSessionServiceError::ProjectArchived);
    }
    Ok(())
}

fn map_transition_error(error: FocusSessionError) -> FocusSessionServiceError {
    match error {
        FocusSessionError::InvalidDuration => FocusSessionServiceError::InvalidDuration,
        FocusSessionError::InvalidTransition => FocusSessionServiceError::InvalidTransition,
    }
}

#[cfg(test)]
mod tests;
