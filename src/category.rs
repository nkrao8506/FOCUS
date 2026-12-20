use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug)]
pub struct Category {
    id: Uuid,
    project_id: Uuid,
    name: String,
    created_at: DateTime<Utc>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CategoryError {
    InvalidName,
}

impl Category {
    pub(crate) fn from_persistence(
        id: Uuid,
        project_id: Uuid,
        name: String,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            project_id,
            name,
            created_at,
        }
    }

    pub fn new(project_id: Uuid, name: &str) -> Result<Self, CategoryError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CategoryError::InvalidName);
        }

        Ok(Self {
            id: Uuid::new_v4(),
            project_id,
            name: name.to_string(),
            created_at: Utc::now(),
        })
    }

    pub fn rename(&mut self, name: &str) -> Result<(), CategoryError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CategoryError::InvalidName);
        }

        self.name = name.to_string();
        Ok(())
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn project_id(&self) -> Uuid {
        self.project_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn created_at(&self) -> &DateTime<Utc> {
        &self.created_at
    }
}

#[cfg(test)]
mod tests;
