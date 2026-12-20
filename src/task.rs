use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug)]
pub struct Task {
    id: Uuid,
    category_id: Uuid,
    title: String,
    description: Option<String>,
    created_at: DateTime<Utc>,
    events: Vec<TaskEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskEvent {
    Completed { occurred_at: DateTime<Utc> },
    Reopened { occurred_at: DateTime<Utc> },
}

#[derive(Debug, PartialEq, Eq)]
pub enum TaskError {
    InvalidTitle,
    AlreadyCompleted,
    NotCompleted,
}

impl Task {
    pub(crate) fn from_persistence(
        id: Uuid,
        category_id: Uuid,
        title: String,
        description: Option<String>,
        created_at: DateTime<Utc>,
        events: Vec<TaskEvent>,
    ) -> Self {
        Self {
            id,
            category_id,
            title,
            description,
            created_at,
            events,
        }
    }

    pub fn new(
        category_id: Uuid,
        title: &str,
        description: Option<&str>,
    ) -> Result<Self, TaskError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(TaskError::InvalidTitle);
        }

        Ok(Self {
            id: Uuid::new_v4(),
            category_id,
            title: title.to_string(),
            description: description.map(str::to_string),
            created_at: Utc::now(),
            events: Vec::new(),
        })
    }

    pub fn complete(&mut self) -> Result<(), TaskError> {
        if self.is_completed() {
            return Err(TaskError::AlreadyCompleted);
        }

        self.events.push(TaskEvent::Completed {
            occurred_at: Utc::now(),
        });
        Ok(())
    }

    pub fn reopen(&mut self) -> Result<(), TaskError> {
        if !self.is_completed() {
            return Err(TaskError::NotCompleted);
        }

        self.events.push(TaskEvent::Reopened {
            occurred_at: Utc::now(),
        });
        Ok(())
    }

    pub fn is_completed(&self) -> bool {
        matches!(self.events.last(), Some(TaskEvent::Completed { .. }))
    }

    pub fn latest_completed_at(&self) -> Option<&DateTime<Utc>> {
        self.events.iter().rev().find_map(|event| match event {
            TaskEvent::Completed { occurred_at } => Some(occurred_at),
            TaskEvent::Reopened { .. } => None,
        })
    }

    pub fn events(&self) -> &[TaskEvent] {
        &self.events
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn category_id(&self) -> Uuid {
        self.category_id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    pub fn created_at(&self) -> &DateTime<Utc> {
        &self.created_at
    }
}

#[cfg(test)]
mod tests;
