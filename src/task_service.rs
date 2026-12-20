use crate::database::DatabaseError;
use crate::project::Project;
use crate::repository::{CategoryRepository, ProjectRepository, TaskRepository};
use crate::task::{Task, TaskError};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum TaskServiceError {
    #[error("category was not found")]
    CategoryNotFound,
    #[error("project was not found")]
    ProjectNotFound,
    #[error("project is archived")]
    ProjectArchived,
    #[error("task was not found")]
    TaskNotFound,
    #[error("task transition did not produce an event")]
    TaskHistoryNotUpdated,
    #[error("task error: {0:?}")]
    Task(TaskError),
    #[error(transparent)]
    Persistence(#[from] DatabaseError),
}

impl PartialEq for TaskServiceError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::CategoryNotFound, Self::CategoryNotFound)
            | (Self::ProjectNotFound, Self::ProjectNotFound)
            | (Self::ProjectArchived, Self::ProjectArchived)
            | (Self::TaskNotFound, Self::TaskNotFound)
            | (Self::TaskHistoryNotUpdated, Self::TaskHistoryNotUpdated) => true,
            (Self::Task(left), Self::Task(right)) => left == right,
            (Self::Persistence(left), Self::Persistence(right)) => {
                left.to_string() == right.to_string()
            }
            _ => false,
        }
    }
}

impl Eq for TaskServiceError {}

#[derive(Default)]
pub struct TaskService;

impl TaskService {
    pub fn new() -> Self {
        Self
    }

    pub fn list_tasks(
        &self,
        repository: &impl TaskRepository,
    ) -> Result<Vec<Task>, TaskServiceError> {
        Ok(repository.list_tasks()?)
    }

    pub fn get_task(
        &self,
        repository: &impl TaskRepository,
        id: Uuid,
    ) -> Result<Option<Task>, TaskServiceError> {
        Ok(repository.find_task(id)?)
    }

    pub fn list_tasks_for_project(
        &self,
        repository: &(impl TaskRepository + CategoryRepository),
        project_id: Uuid,
    ) -> Result<Vec<Task>, TaskServiceError> {
        let mut project_tasks = Vec::new();
        for task in repository.list_tasks()? {
            let category = repository
                .find_category(task.category_id())?
                .ok_or(TaskServiceError::CategoryNotFound)?;
            if category.project_id() == project_id {
                project_tasks.push(task);
            }
        }
        Ok(project_tasks)
    }

    pub fn create_task(
        &self,
        repository: &mut (impl ProjectRepository + CategoryRepository + TaskRepository),
        category_id: Uuid,
        title: &str,
        description: Option<&str>,
    ) -> Result<Uuid, TaskServiceError> {
        let category = repository
            .find_category(category_id)?
            .ok_or(TaskServiceError::CategoryNotFound)?;
        let project = repository
            .find_project(category.project_id())?
            .ok_or(TaskServiceError::ProjectNotFound)?;
        ensure_project_active(&project)?;

        let task = Task::new(category_id, title, description).map_err(TaskServiceError::Task)?;
        let task_id = task.id();
        repository.insert_task(&task)?;
        Ok(task_id)
    }

    pub fn complete_task(
        &self,
        repository: &mut (impl ProjectRepository + CategoryRepository + TaskRepository),
        task_id: Uuid,
    ) -> Result<(), TaskServiceError> {
        let mut task = repository
            .find_task(task_id)?
            .ok_or(TaskServiceError::TaskNotFound)?;
        ensure_task_project_active(repository, &task)?;
        task.complete().map_err(TaskServiceError::Task)?;
        append_latest_event(repository, &task)
    }

    pub fn reopen_task(
        &self,
        repository: &mut (impl ProjectRepository + CategoryRepository + TaskRepository),
        task_id: Uuid,
    ) -> Result<(), TaskServiceError> {
        let mut task = repository
            .find_task(task_id)?
            .ok_or(TaskServiceError::TaskNotFound)?;
        ensure_task_project_active(repository, &task)?;
        task.reopen().map_err(TaskServiceError::Task)?;
        append_latest_event(repository, &task)
    }
}

fn ensure_task_project_active(
    repository: &(impl ProjectRepository + CategoryRepository),
    task: &Task,
) -> Result<(), TaskServiceError> {
    let category = repository
        .find_category(task.category_id())?
        .ok_or(TaskServiceError::CategoryNotFound)?;
    let project = repository
        .find_project(category.project_id())?
        .ok_or(TaskServiceError::ProjectNotFound)?;
    ensure_project_active(&project)
}

fn ensure_project_active(project: &Project) -> Result<(), TaskServiceError> {
    if project.is_archived() {
        return Err(TaskServiceError::ProjectArchived);
    }
    Ok(())
}

fn append_latest_event(
    repository: &mut impl TaskRepository,
    task: &Task,
) -> Result<(), TaskServiceError> {
    let event = task
        .events()
        .last()
        .cloned()
        .ok_or(TaskServiceError::TaskHistoryNotUpdated)?;
    if !repository.append_task_event(task.id(), &event)? {
        return Err(TaskServiceError::TaskNotFound);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
