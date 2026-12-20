use crate::analytics::{AnalyticsError, AnalyticsPeriod, AnalyticsService, AnalyticsSummary};
use crate::category::Category;
use crate::category_service::{CategoryService, CategoryServiceError};
use crate::database::{Database, DatabaseError};
use crate::focus_session::{FocusSession, SessionKind};
use crate::focus_session_service::{FocusSessionService, FocusSessionServiceError};
use crate::project::{Project, ProjectPriority};
use crate::project_service::{ProjectService, ProjectServiceError};
use crate::settings::Settings;
use crate::settings_service::{SettingsService, SettingsServiceError};
use crate::task::Task;
use crate::task_service::{TaskService, TaskServiceError};
use chrono::Utc;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum ApplicationError {
    #[error(transparent)]
    Database(#[from] DatabaseError),
    #[error(transparent)]
    Project(#[from] ProjectServiceError),
    #[error(transparent)]
    Category(#[from] CategoryServiceError),
    #[error(transparent)]
    Task(#[from] TaskServiceError),
    #[error(transparent)]
    Settings(#[from] SettingsServiceError),
    #[error(transparent)]
    FocusSession(#[from] FocusSessionServiceError),
    #[error(transparent)]
    Analytics(#[from] AnalyticsError),
}

pub struct Application {
    database: Database,
    projects: ProjectService,
    categories: CategoryService,
    tasks: TaskService,
    settings: SettingsService,
    focus_sessions: FocusSessionService,
    analytics: AnalyticsService,
}

impl Application {
    pub fn open_app_data() -> Result<Self, ApplicationError> {
        Ok(Self::new(Database::open_app_data()?))
    }

    pub fn new(database: Database) -> Self {
        Self {
            database,
            projects: ProjectService::new(),
            categories: CategoryService::new(),
            tasks: TaskService::new(),
            settings: SettingsService::new(),
            focus_sessions: FocusSessionService::new(),
            analytics: AnalyticsService,
        }
    }

    pub fn list_projects(&self) -> Result<Vec<Project>, ApplicationError> {
        Ok(self.projects.list_projects(&self.database)?)
    }

    pub fn create_project(&mut self, name: &str) -> Result<(Uuid, String), ApplicationError> {
        Ok(self.projects.create_project(&mut self.database, name)?)
    }

    pub fn archive_project(&mut self, project_id: Uuid) -> Result<(), ApplicationError> {
        self.projects
            .archive_project(&mut self.database, project_id)?;
        Ok(())
    }

    pub fn set_project_priority(
        &mut self,
        project_id: Uuid,
        priority: ProjectPriority,
    ) -> Result<(), ApplicationError> {
        self.projects
            .set_project_priority(&mut self.database, project_id, priority)?;
        Ok(())
    }

    pub fn create_category(
        &mut self,
        project_id: Uuid,
        name: &str,
    ) -> Result<Uuid, ApplicationError> {
        Ok(self
            .categories
            .create_category(&mut self.database, project_id, name)?)
    }

    pub fn list_categories_for_project(
        &self,
        project_id: Uuid,
    ) -> Result<Vec<Category>, ApplicationError> {
        Ok(self
            .categories
            .list_categories_for_project(&self.database, project_id)?)
    }

    pub fn rename_category(
        &mut self,
        category_id: Uuid,
        name: &str,
    ) -> Result<(), ApplicationError> {
        self.categories
            .rename_category(&mut self.database, category_id, name)?;
        Ok(())
    }

    pub fn create_task(
        &mut self,
        category_id: Uuid,
        title: &str,
        description: Option<&str>,
    ) -> Result<Uuid, ApplicationError> {
        Ok(self
            .tasks
            .create_task(&mut self.database, category_id, title, description)?)
    }

    pub fn list_tasks(&self, project_id: Option<Uuid>) -> Result<Vec<Task>, ApplicationError> {
        match project_id {
            Some(project_id) => Ok(self
                .tasks
                .list_tasks_for_project(&self.database, project_id)?),
            None => Ok(self.tasks.list_tasks(&self.database)?),
        }
    }

    pub fn complete_task(&mut self, task_id: Uuid) -> Result<(), ApplicationError> {
        self.tasks.complete_task(&mut self.database, task_id)?;
        Ok(())
    }

    pub fn reopen_task(&mut self, task_id: Uuid) -> Result<(), ApplicationError> {
        self.tasks.reopen_task(&mut self.database, task_id)?;
        Ok(())
    }

    pub fn settings(&self) -> Result<Settings, ApplicationError> {
        Ok(self.settings.get_settings(&self.database)?)
    }

    pub fn save_settings(&mut self, settings: &Settings) -> Result<(), ApplicationError> {
        self.settings.save_settings(&mut self.database, settings)?;
        Ok(())
    }

    pub fn start_focus_session(&mut self, task_id: Uuid) -> Result<Uuid, ApplicationError> {
        let settings = self.settings()?;
        Ok(self.focus_sessions.start_configured_focus_session(
            &mut self.database,
            task_id,
            settings,
            Utc::now(),
        )?)
    }

    pub fn start_break_session(&mut self, kind: SessionKind) -> Result<Uuid, ApplicationError> {
        let settings = self.settings()?;
        let minutes = match kind {
            SessionKind::ShortBreak => settings.short_break_minutes(),
            SessionKind::LongBreak => settings.long_break_minutes(),
            SessionKind::Focus => {
                return Err(FocusSessionServiceError::InvalidSessionKind.into());
            }
        };
        let seconds = minutes
            .checked_mul(60)
            .ok_or(FocusSessionServiceError::DurationTooLarge)?;
        Ok(self.focus_sessions.start_break_session(
            &mut self.database,
            kind,
            seconds,
            Utc::now(),
        )?)
    }

    pub fn start_next_break_session(&mut self) -> Result<Uuid, ApplicationError> {
        let settings = self.settings()?;
        let kind = self
            .focus_sessions
            .next_break_kind(&self.database, settings.sessions_until_long_break())?;
        let minutes = match kind {
            SessionKind::ShortBreak => settings.short_break_minutes(),
            SessionKind::LongBreak => settings.long_break_minutes(),
            SessionKind::Focus => {
                return Err(FocusSessionServiceError::InvalidSessionKind.into());
            }
        };
        let seconds = minutes
            .checked_mul(60)
            .ok_or(FocusSessionServiceError::DurationTooLarge)?;
        Ok(self.focus_sessions.start_break_session(
            &mut self.database,
            kind,
            seconds,
            Utc::now(),
        )?)
    }

    pub fn current_session(&mut self) -> Result<Option<FocusSession>, ApplicationError> {
        Ok(self
            .focus_sessions
            .current_session(&mut self.database, Utc::now())?)
    }

    pub fn pause_session(&mut self) -> Result<(), ApplicationError> {
        self.focus_sessions
            .pause_active_session(&mut self.database, Utc::now())?;
        Ok(())
    }

    pub fn resume_session(&mut self) -> Result<(), ApplicationError> {
        self.focus_sessions
            .resume_active_session(&mut self.database, Utc::now())?;
        Ok(())
    }

    pub fn cancel_session(&mut self) -> Result<(), ApplicationError> {
        self.focus_sessions
            .cancel_active_session(&mut self.database)?;
        Ok(())
    }

    pub fn summarize(&self, period: AnalyticsPeriod) -> Result<AnalyticsSummary, ApplicationError> {
        Ok(self.analytics.summarize(&self.database, period)?)
    }
}

#[cfg(test)]
mod tests;
