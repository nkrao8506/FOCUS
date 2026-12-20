use crate::database::DatabaseError;
use crate::focus_session::{FocusSession, SessionKind, SessionStatus};
use crate::repository::{FocusSessionRepository, TaskRepository};
use crate::task::TaskEvent;
use chrono::{DateTime, Utc};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalyticsPeriod {
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AnalyticsPeriodError {
    EndMustBeAfterStart,
}

impl AnalyticsPeriod {
    pub fn new(start: DateTime<Utc>, end: DateTime<Utc>) -> Result<Self, AnalyticsPeriodError> {
        if end <= start {
            return Err(AnalyticsPeriodError::EndMustBeAfterStart);
        }
        Ok(Self { start, end })
    }

    fn contains(self, timestamp: DateTime<Utc>) -> bool {
        timestamp >= self.start && timestamp < self.end
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalyticsSummary {
    completed_task_events: u64,
    completed_focus_sessions: u64,
    planned_focus_seconds: u64,
}

impl AnalyticsSummary {
    pub fn completed_task_events(self) -> u64 {
        self.completed_task_events
    }

    pub fn completed_focus_sessions(self) -> u64 {
        self.completed_focus_sessions
    }

    pub fn planned_focus_seconds(self) -> u64 {
        self.planned_focus_seconds
    }
}

#[derive(Debug, Error)]
pub enum AnalyticsError {
    #[error(transparent)]
    Persistence(#[from] DatabaseError),
    #[error("analytics total exceeds the supported range")]
    TotalOverflow,
}

#[derive(Default)]
pub struct AnalyticsService;

impl AnalyticsService {
    pub fn summarize(
        &self,
        repository: &(impl TaskRepository + FocusSessionRepository),
        period: AnalyticsPeriod,
    ) -> Result<AnalyticsSummary, AnalyticsError> {
        let completed_task_events = repository
            .list_tasks()?
            .iter()
            .flat_map(|task| task.events())
            .filter(|event| match event {
                TaskEvent::Completed { occurred_at } => period.contains(*occurred_at),
                TaskEvent::Reopened { .. } => false,
            })
            .count();

        let completed_focus_sessions = repository
            .list_sessions()?
            .into_iter()
            .filter(|session| {
                session.kind() == SessionKind::Focus
                    && session.status() == SessionStatus::Completed
                    && session
                        .completed_at()
                        .is_some_and(|completed_at| period.contains(completed_at))
            })
            .collect::<Vec<FocusSession>>();
        let planned_focus_seconds = completed_focus_sessions
            .iter()
            .try_fold(0_u64, |total, session| {
                total.checked_add(u64::from(session.planned_seconds()))
            })
            .ok_or(AnalyticsError::TotalOverflow)?;

        Ok(AnalyticsSummary {
            completed_task_events: u64::try_from(completed_task_events)
                .map_err(|_| AnalyticsError::TotalOverflow)?,
            completed_focus_sessions: u64::try_from(completed_focus_sessions.len())
                .map_err(|_| AnalyticsError::TotalOverflow)?,
            planned_focus_seconds,
        })
    }
}

#[cfg(test)]
mod tests;
