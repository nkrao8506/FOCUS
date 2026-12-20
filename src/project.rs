use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectPriority {
    Critical,
    High,
    Medium,
    Low,
}

#[derive(Debug)]
pub struct Project {
    id: Uuid,
    name: String,
    priority: ProjectPriority,
    created_at: DateTime<Utc>,
    archived_at: Option<DateTime<Utc>>,
}

impl Project {
    pub(crate) fn from_persistence(
        id: Uuid,
        name: String,
        priority: ProjectPriority,
        created_at: DateTime<Utc>,
        archived_at: Option<DateTime<Utc>>,
    ) -> Self {
        Self {
            id,
            name,
            priority,
            created_at,
            archived_at,
        }
    }

    pub fn new(name: &str) -> Result<Self, ProjectError> {
        // todo!("Implement project creation")
        // Trim whitespace and normalize the name to lowercase
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return Err(ProjectError::InvalidName);
        }
        let normalized_name = trimmed_name.to_lowercase();
        Ok(Project {
            id: Uuid::new_v4(),
            name: normalized_name,
            priority: ProjectPriority::Medium,
            created_at: Utc::now(),
            archived_at: None,
        })
    }

    pub fn archive(&mut self) -> Result<(), ProjectError> {
        if self.archived_at.is_some() {
            return Err(ProjectError::AlreadyArchived);
        }
        self.archived_at = Some(Utc::now());
        Ok(())
    }

    pub fn is_archived(&self) -> bool {
        self.archived_at.is_some()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn priority(&self) -> ProjectPriority {
        self.priority
    }

    pub fn set_priority(&mut self, priority: ProjectPriority) {
        self.priority = priority;
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn created_at(&self) -> &DateTime<Utc> {
        &self.created_at
    }

    pub fn archived_at(&self) -> Option<&DateTime<Utc>> {
        self.archived_at.as_ref()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ProjectError {
    InvalidName,
    AlreadyArchived,
}

#[cfg(test)]
mod tests;
