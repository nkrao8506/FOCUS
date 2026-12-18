use crate::project::Project;
use uuid::Uuid;

#[derive(Debug, PartialEq, Eq)]
pub enum ProjectServiceError {
    InvalidName,
    DuplicateName,
    ProjectNotFound,
    AlreadyArchived,
}

#[derive(Default)]
pub struct ProjectService {
    projects: Vec<Project>,
}

impl ProjectService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list_projects(&self) -> Vec<&Project> {
        self.projects.iter().collect()
    }

    pub fn create_project(&mut self, name: &str) -> Result<(Uuid, String), ProjectServiceError> {
        // Check for duplicate project names (case-insensitive)
        let project = Project::new(name).map_err(|_| ProjectServiceError::InvalidName)?;
        if self.projects.iter().any(|p| p.name() == project.name()) {
            return Err(ProjectServiceError::DuplicateName);
        }

        let id = project.id();
        let name = project.name().to_string();

        self.projects.push(project);

        Ok((id, name))
    }

    pub fn get_project(&self, id: Uuid) -> Option<&Project> {
        self.projects.iter().find(|project| project.id() == id)
    }

    pub fn archive_project(&mut self, id: Uuid) -> Result<(), ProjectServiceError> {
        let project = self
            .projects
            .iter_mut()
            .find(|project| project.id() == id)
            .ok_or(ProjectServiceError::ProjectNotFound)?;

        project
            .archive()
            .map_err(|_| ProjectServiceError::AlreadyArchived)
    }
}

#[cfg(test)]
mod tests;
