use super::*;
use chrono::TimeZone;

fn time(seconds: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(seconds, 0).unwrap()
}

#[test]
fn starts_running_with_planned_end_time() {
    let started = time(1_000);
    let session = FocusSession::start(SessionKind::Focus, None, 90, started).unwrap();

    assert_eq!(session.status(), SessionStatus::Running);
    assert_eq!(session.started_at(), started);
    assert_eq!(session.ends_at(), Some(time(1_090)));
    assert_eq!(session.remaining_seconds(time(1_020)), 70);
}

#[test]
fn rejects_zero_duration() {
    assert_eq!(
        FocusSession::start(SessionKind::Focus, None, 0, time(0)),
        Err(FocusSessionError::InvalidDuration)
    );
}

#[test]
fn pause_and_resume_preserve_remaining_time() {
    let mut session = FocusSession::start(SessionKind::Focus, None, 100, time(1_000)).unwrap();

    session.pause(time(1_030)).unwrap();
    assert_eq!(session.status(), SessionStatus::Paused);
    assert_eq!(session.remaining_seconds(time(1_100)), 70);
    assert_eq!(session.ends_at(), None);

    session.resume(time(1_200)).unwrap();
    assert_eq!(session.status(), SessionStatus::Running);
    assert_eq!(session.ends_at(), Some(time(1_270)));
}

#[test]
fn refresh_completes_expired_session_using_deadline() {
    let mut session = FocusSession::start(SessionKind::Focus, None, 10, time(1_000)).unwrap();

    assert!(session.refresh(time(1_011)));
    assert_eq!(session.status(), SessionStatus::Completed);
    assert_eq!(session.completed_at(), Some(time(1_010)));
    assert!(!session.refresh(time(1_020)));
}

#[test]
fn cancel_stops_running_or_paused_sessions() {
    let mut session = FocusSession::start(SessionKind::Focus, None, 10, time(1_000)).unwrap();
    session.cancel().unwrap();

    assert_eq!(session.status(), SessionStatus::Cancelled);
    assert_eq!(session.remaining_seconds(time(1_001)), 0);
    assert_eq!(session.cancel(), Err(FocusSessionError::InvalidTransition));
}

#[test]
fn rejects_invalid_pause_and_resume_transitions() {
    let mut session = FocusSession::start(SessionKind::Focus, None, 10, time(1_000)).unwrap();
    assert_eq!(
        session.resume(time(1_001)),
        Err(FocusSessionError::InvalidTransition)
    );

    session.pause(time(1_001)).unwrap();
    assert_eq!(
        session.pause(time(1_002)),
        Err(FocusSessionError::InvalidTransition)
    );
}
