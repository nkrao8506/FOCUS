use crate::category::{Category, CategoryError};
use crate::repository::{CategoryRepository, ProjectRepository};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum CategoryServiceError {
    #[error("project was not found")]
    ProjectNotFound,
    #[error("project is archived")]
    ProjectArchived,
    #[error("category was not found")]
    CategoryNotFound,
    #[error("a category with this name already exists in the project")]
    DuplicateName,
    #[error("invalid category: {0:?}")]
    Category(CategoryError),
    #[error(transparent)]
    Persistence(#[from] crate::database::DatabaseError),
}

impl PartialEq for CategoryServiceError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::ProjectNotFound, Self::ProjectNotFound)
            | (Self::ProjectArchived, Self::ProjectArchived)
            | (Self::CategoryNotFound, Self::CategoryNotFound)
            | (Self::DuplicateName, Self::DuplicateName) => true,
            (Self::Category(left), Self::Category(right)) => left == right,
            (Self::Persistence(left), Self::Persistence(right)) => {
                left.to_string() == right.to_string()
            }
            _ => false,
        }
    }
}

#[derive(Default)]
pub struct CategoryService;

impl CategoryService {
    pub fn new() -> Self {
        Self
    }

    pub fn create_category(
        &self,
        repository: &mut (impl ProjectRepository + CategoryRepository),
        project_id: Uuid,
        name: &str,
    ) -> Result<Uuid, CategoryServiceError> {
        let project = repository
            .find_project(project_id)?
            .ok_or(CategoryServiceError::ProjectNotFound)?;
        if project.is_archived() {
            return Err(CategoryServiceError::ProjectArchived);
        }

        let category = Category::new(project_id, name).map_err(CategoryServiceError::Category)?;
        let normalized_name = category.name().to_lowercase();
        if repository
            .list_categories_for_project(project_id)?
            .iter()
            .any(|existing| existing.name().to_lowercase() == normalized_name)
        {
            return Err(CategoryServiceError::DuplicateName);
        }

        let category_id = category.id();
        repository.insert_category(&category)?;
        Ok(category_id)
    }

    pub fn get_category(
        &self,
        repository: &impl CategoryRepository,
        category_id: Uuid,
    ) -> Result<Option<Category>, CategoryServiceError> {
        Ok(repository.find_category(category_id)?)
    }

    pub fn list_categories_for_project(
        &self,
        repository: &impl CategoryRepository,
        project_id: Uuid,
    ) -> Result<Vec<Category>, CategoryServiceError> {
        Ok(repository.list_categories_for_project(project_id)?)
    }

    pub fn rename_category(
        &self,
        repository: &mut (impl ProjectRepository + CategoryRepository),
        category_id: Uuid,
        name: &str,
    ) -> Result<(), CategoryServiceError> {
        let mut category = repository
            .find_category(category_id)?
            .ok_or(CategoryServiceError::CategoryNotFound)?;
        let project = repository
            .find_project(category.project_id())?
            .ok_or(CategoryServiceError::ProjectNotFound)?;
        if project.is_archived() {
            return Err(CategoryServiceError::ProjectArchived);
        }

        let normalized_name =
            Category::new(category.project_id(), name).map_err(CategoryServiceError::Category)?;
        if repository
            .list_categories_for_project(category.project_id())?
            .iter()
            .any(|existing| {
                existing.id() != category_id
                    && existing.name().to_lowercase() == normalized_name.name().to_lowercase()
            })
        {
            return Err(CategoryServiceError::DuplicateName);
        }

        category
            .rename(name)
            .map_err(CategoryServiceError::Category)?;
        if !repository.update_category(&category)? {
            return Err(CategoryServiceError::CategoryNotFound);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
