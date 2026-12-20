CREATE TABLE focus_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    task_id TEXT REFERENCES tasks(id) ON UPDATE RESTRICT ON DELETE RESTRICT,
    kind TEXT NOT NULL CHECK (kind IN ('focus', 'short_break', 'long_break')),
    status TEXT NOT NULL CHECK (status IN ('running', 'paused', 'completed', 'cancelled')),
    planned_seconds INTEGER NOT NULL CHECK (planned_seconds > 0),
    started_at TEXT NOT NULL,
    ends_at TEXT,
    paused_remaining_seconds INTEGER CHECK (paused_remaining_seconds >= 0),
    completed_at TEXT,
    CHECK (
        (status = 'running' AND ends_at IS NOT NULL AND paused_remaining_seconds IS NULL)
        OR (status = 'paused' AND ends_at IS NULL AND paused_remaining_seconds IS NOT NULL)
        OR (status IN ('completed', 'cancelled') AND ends_at IS NULL AND paused_remaining_seconds IS NULL)
    )
);

CREATE UNIQUE INDEX idx_one_active_focus_session
ON focus_sessions ((1))
WHERE status IN ('running', 'paused');

CREATE INDEX idx_focus_sessions_started_at ON focus_sessions(started_at);
