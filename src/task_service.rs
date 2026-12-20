use crate::project_service::ProjectService;
use crate::task::{Task, TaskError};
use uuid::Uuid;

#[derive(Debug, PartialEq, Eq)]
pub enum TaskServiceError {
    ProjectNotFound,
    ProjectArchived,
    TaskNotFound,
    Task(TaskError),
}

impl From<TaskError> for TaskServiceError {
    fn from(error: TaskError) -> Self {
        Self::Task(error)
    }
}

#[derive(Default)]
pub struct TaskService {
    tasks: Vec<Task>,
}

impl TaskService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list_tasks(&self) -> Vec<&Task> {
        self.tasks.iter().collect()
    }

    pub fn get_task(&self, id: Uuid) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id() == id)
    }

    pub fn list_tasks_for_project(&self, project_id: Uuid) -> Vec<&Task> {
        self.tasks
            .iter()
            .filter(|task| task.project_id() == project_id)
            .collect()
    }

    pub fn create_task(
        &mut self,
        project_service: &ProjectService,
        project_id: Uuid,
        title: &str,
        description: Option<&str>,
    ) -> Result<Uuid, TaskServiceError> {
        let project = project_service
            .get_project(project_id)
            .ok_or(TaskServiceError::ProjectNotFound)?;
        if project.is_archived() {
            return Err(TaskServiceError::ProjectArchived);
        }

        let task = Task::new(project_id, title, description)?;
        let task_id = task.id();
        self.tasks.push(task);
        Ok(task_id)
    }

    pub fn complete_task(
        &mut self,
        project_service: &ProjectService,
        task_id: Uuid,
    ) -> Result<(), TaskServiceError> {
        let task = self
            .tasks
            .iter_mut()
            .find(|task| task.id() == task_id)
            .ok_or(TaskServiceError::TaskNotFound)?;
        let project = project_service
            .get_project(task.project_id())
            .ok_or(TaskServiceError::ProjectNotFound)?;
        if project.is_archived() {
            return Err(TaskServiceError::ProjectArchived);
        }

        task.complete()?;
        Ok(())
    }

    pub fn reopen_task(
        &mut self,
        project_service: &ProjectService,
        task_id: Uuid,
    ) -> Result<(), TaskServiceError> {
        let task = self
            .tasks
            .iter_mut()
            .find(|task| task.id() == task_id)
            .ok_or(TaskServiceError::TaskNotFound)?;
        let project = project_service
            .get_project(task.project_id())
            .ok_or(TaskServiceError::ProjectNotFound)?;
        if project.is_archived() {
            return Err(TaskServiceError::ProjectArchived);
        }

        task.reopen()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
