use crate::category::Category;
use crate::database::DatabaseError;
use crate::focus_session::FocusSession;
use crate::project::Project;
use crate::settings::Settings;
use crate::task::{Task, TaskEvent};
use uuid::Uuid;

pub trait ProjectRepository {
    fn insert_project(&mut self, project: &Project) -> Result<(), DatabaseError>;
    fn find_project(&self, id: Uuid) -> Result<Option<Project>, DatabaseError>;
    fn list_projects(&self) -> Result<Vec<Project>, DatabaseError>;
    fn update_project(&mut self, project: &Project) -> Result<bool, DatabaseError>;
}

pub trait CategoryRepository {
    fn insert_category(&mut self, category: &Category) -> Result<(), DatabaseError>;
    fn find_category(&self, id: Uuid) -> Result<Option<Category>, DatabaseError>;
    fn list_categories_for_project(&self, project_id: Uuid)
    -> Result<Vec<Category>, DatabaseError>;
    fn update_category(&mut self, category: &Category) -> Result<bool, DatabaseError>;
}

pub trait TaskRepository {
    fn insert_task(&mut self, task: &Task) -> Result<(), DatabaseError>;
    fn find_task(&self, id: Uuid) -> Result<Option<Task>, DatabaseError>;
    fn list_tasks(&self) -> Result<Vec<Task>, DatabaseError>;
    fn append_task_event(
        &mut self,
        task_id: Uuid,
        event: &TaskEvent,
    ) -> Result<bool, DatabaseError>;
}

pub trait SettingsRepository {
    fn load_settings(&self) -> Result<Option<Settings>, DatabaseError>;
    fn save_settings(&mut self, settings: &Settings) -> Result<(), DatabaseError>;
}

pub trait FocusSessionRepository {
    fn insert_session(&mut self, session: &FocusSession) -> Result<(), DatabaseError>;
    fn find_session(&self, id: Uuid) -> Result<Option<FocusSession>, DatabaseError>;
    fn find_active_session(&self) -> Result<Option<FocusSession>, DatabaseError>;
    fn list_sessions(&self) -> Result<Vec<FocusSession>, DatabaseError>;
    fn update_session(&mut self, session: &FocusSession) -> Result<bool, DatabaseError>;
}
