use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Focus,
    ShortBreak,
    LongBreak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionStatus {
    Running,
    Paused,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusSession {
    id: Uuid,
    task_id: Option<Uuid>,
    kind: SessionKind,
    status: SessionStatus,
    planned_seconds: u32,
    started_at: DateTime<Utc>,
    ends_at: Option<DateTime<Utc>>,
    paused_remaining_seconds: Option<u32>,
    completed_at: Option<DateTime<Utc>>,
}

pub(crate) struct FocusSessionPersistence {
    pub id: Uuid,
    pub task_id: Option<Uuid>,
    pub kind: SessionKind,
    pub status: SessionStatus,
    pub planned_seconds: u32,
    pub started_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
    pub paused_remaining_seconds: Option<u32>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FocusSessionError {
    InvalidDuration,
    InvalidTransition,
}

impl FocusSession {
    pub(crate) fn from_persistence(data: FocusSessionPersistence) -> Self {
        Self {
            id: data.id,
            task_id: data.task_id,
            kind: data.kind,
            status: data.status,
            planned_seconds: data.planned_seconds,
            started_at: data.started_at,
            ends_at: data.ends_at,
            paused_remaining_seconds: data.paused_remaining_seconds,
            completed_at: data.completed_at,
        }
    }

    pub fn start(
        kind: SessionKind,
        task_id: Option<Uuid>,
        planned_seconds: u32,
        now: DateTime<Utc>,
    ) -> Result<Self, FocusSessionError> {
        if planned_seconds == 0 {
            return Err(FocusSessionError::InvalidDuration);
        }
        Ok(Self {
            id: Uuid::new_v4(),
            task_id,
            kind,
            status: SessionStatus::Running,
            planned_seconds,
            started_at: now,
            ends_at: Some(now + Duration::seconds(i64::from(planned_seconds))),
            paused_remaining_seconds: None,
            completed_at: None,
        })
    }

    pub fn pause(&mut self, now: DateTime<Utc>) -> Result<(), FocusSessionError> {
        if self.status != SessionStatus::Running {
            return Err(FocusSessionError::InvalidTransition);
        }
        if self.refresh(now) {
            return Err(FocusSessionError::InvalidTransition);
        }
        let Some(ends_at) = self.ends_at else {
            return Err(FocusSessionError::InvalidTransition);
        };
        let remaining = (ends_at - now).num_seconds().clamp(0, i64::from(u32::MAX));
        self.paused_remaining_seconds = Some(remaining as u32);
        self.ends_at = None;
        self.status = SessionStatus::Paused;
        self.refresh(now);
        Ok(())
    }

    pub fn resume(&mut self, now: DateTime<Utc>) -> Result<(), FocusSessionError> {
        if self.status != SessionStatus::Paused {
            return Err(FocusSessionError::InvalidTransition);
        }
        let Some(remaining) = self.paused_remaining_seconds else {
            return Err(FocusSessionError::InvalidTransition);
        };
        self.ends_at = Some(now + Duration::seconds(i64::from(remaining)));
        self.paused_remaining_seconds = None;
        self.status = SessionStatus::Running;
        self.refresh(now);
        Ok(())
    }

    pub fn cancel(&mut self) -> Result<(), FocusSessionError> {
        if !matches!(self.status, SessionStatus::Running | SessionStatus::Paused) {
            return Err(FocusSessionError::InvalidTransition);
        }
        self.status = SessionStatus::Cancelled;
        self.ends_at = None;
        self.paused_remaining_seconds = None;
        Ok(())
    }

    pub fn refresh(&mut self, now: DateTime<Utc>) -> bool {
        if self.status == SessionStatus::Running
            && self.ends_at.is_some_and(|ends_at| now >= ends_at)
        {
            self.status = SessionStatus::Completed;
            self.completed_at = self.ends_at.take();
            self.paused_remaining_seconds = None;
            return true;
        }
        false
    }

    pub fn remaining_seconds(&self, now: DateTime<Utc>) -> u32 {
        match self.status {
            SessionStatus::Running => self
                .ends_at
                .map(|ends_at| (ends_at - now).num_seconds().clamp(0, i64::from(u32::MAX)) as u32)
                .unwrap_or(0),
            SessionStatus::Paused => self.paused_remaining_seconds.unwrap_or(0),
            SessionStatus::Completed | SessionStatus::Cancelled => 0,
        }
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn task_id(&self) -> Option<Uuid> {
        self.task_id
    }

    pub fn kind(&self) -> SessionKind {
        self.kind
    }

    pub fn status(&self) -> SessionStatus {
        self.status
    }

    pub fn planned_seconds(&self) -> u32 {
        self.planned_seconds
    }

    pub fn started_at(&self) -> DateTime<Utc> {
        self.started_at
    }

    pub fn ends_at(&self) -> Option<DateTime<Utc>> {
        self.ends_at
    }

    pub fn paused_remaining_seconds(&self) -> Option<u32> {
        self.paused_remaining_seconds
    }

    pub fn completed_at(&self) -> Option<DateTime<Utc>> {
        self.completed_at
    }
}

#[cfg(test)]
mod tests;
