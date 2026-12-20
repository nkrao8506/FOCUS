#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    focus_minutes: u32,
    short_break_minutes: u32,
    long_break_minutes: u32,
    sessions_until_long_break: u32,
    sound_enabled: bool,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SettingsError {
    #[error("focus and break durations must be positive")]
    DurationsMustBePositive,
    #[error("sessions until long break must be positive")]
    SessionsUntilLongBreakMustBePositive,
}

impl Settings {
    pub fn new(
        focus_minutes: u32,
        short_break_minutes: u32,
        long_break_minutes: u32,
        sessions_until_long_break: u32,
        sound_enabled: bool,
    ) -> Result<Self, SettingsError> {
        if focus_minutes == 0 || short_break_minutes == 0 || long_break_minutes == 0 {
            return Err(SettingsError::DurationsMustBePositive);
        }
        if sessions_until_long_break == 0 {
            return Err(SettingsError::SessionsUntilLongBreakMustBePositive);
        }
        Ok(Self {
            focus_minutes,
            short_break_minutes,
            long_break_minutes,
            sessions_until_long_break,
            sound_enabled,
        })
    }

    pub fn focus_minutes(self) -> u32 {
        self.focus_minutes
    }

    pub fn short_break_minutes(self) -> u32 {
        self.short_break_minutes
    }

    pub fn long_break_minutes(self) -> u32 {
        self.long_break_minutes
    }

    pub fn sessions_until_long_break(self) -> u32 {
        self.sessions_until_long_break
    }

    pub fn sound_enabled(self) -> bool {
        self.sound_enabled
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            focus_minutes: 25,
            short_break_minutes: 5,
            long_break_minutes: 15,
            sessions_until_long_break: 4,
            sound_enabled: true,
        }
    }
}

#[cfg(test)]
mod tests;
