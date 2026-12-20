use crate::database::DatabaseError;
use crate::project::{Project, ProjectPriority};
use crate::repository::ProjectRepository;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum ProjectServiceError {
    #[error("project name is invalid")]
    InvalidName,
    #[error("a project with that name already exists")]
    DuplicateName,
    #[error("project was not found")]
    ProjectNotFound,
    #[error("project is already archived")]
    AlreadyArchived,
    #[error(transparent)]
    Persistence(#[from] DatabaseError),
}

impl PartialEq for ProjectServiceError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::InvalidName, Self::InvalidName)
            | (Self::DuplicateName, Self::DuplicateName)
            | (Self::ProjectNotFound, Self::ProjectNotFound)
            | (Self::AlreadyArchived, Self::AlreadyArchived) => true,
            (Self::Persistence(left), Self::Persistence(right)) => {
                left.to_string() == right.to_string()
            }
            _ => false,
        }
    }
}

impl Eq for ProjectServiceError {}

#[derive(Default)]
pub struct ProjectService;

impl ProjectService {
    pub fn new() -> Self {
        Self
    }

    pub fn list_projects(
        &self,
        repository: &impl ProjectRepository,
    ) -> Result<Vec<Project>, ProjectServiceError> {
        Ok(repository.list_projects()?)
    }

    pub fn create_project(
        &self,
        repository: &mut impl ProjectRepository,
        name: &str,
    ) -> Result<(Uuid, String), ProjectServiceError> {
        let project = Project::new(name).map_err(|_| ProjectServiceError::InvalidName)?;
        if repository
            .list_projects()?
            .iter()
            .any(|existing| existing.name() == project.name())
        {
            return Err(ProjectServiceError::DuplicateName);
        }

        let id = project.id();
        let name = project.name().to_string();
        repository.insert_project(&project)?;
        Ok((id, name))
    }

    pub fn get_project(
        &self,
        repository: &impl ProjectRepository,
        id: Uuid,
    ) -> Result<Option<Project>, ProjectServiceError> {
        Ok(repository.find_project(id)?)
    }

    pub fn set_project_priority(
        &self,
        repository: &mut impl ProjectRepository,
        id: Uuid,
        priority: ProjectPriority,
    ) -> Result<(), ProjectServiceError> {
        let mut project = repository
            .find_project(id)?
            .ok_or(ProjectServiceError::ProjectNotFound)?;
        project.set_priority(priority);
        if !repository.update_project(&project)? {
            return Err(ProjectServiceError::ProjectNotFound);
        }
        Ok(())
    }

    pub fn list_active_projects_by_priority(
        &self,
        repository: &impl ProjectRepository,
        priority: ProjectPriority,
    ) -> Result<Vec<Project>, ProjectServiceError> {
        Ok(repository
            .list_projects()?
            .into_iter()
            .filter(|project| !project.is_archived() && project.priority() == priority)
            .collect())
    }

    pub fn archive_project(
        &self,
        repository: &mut impl ProjectRepository,
        id: Uuid,
    ) -> Result<(), ProjectServiceError> {
        let mut project = repository
            .find_project(id)?
            .ok_or(ProjectServiceError::ProjectNotFound)?;
        project
            .archive()
            .map_err(|_| ProjectServiceError::AlreadyArchived)?;
        if !repository.update_project(&project)? {
            return Err(ProjectServiceError::ProjectNotFound);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
