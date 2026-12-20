use super::*;

#[test]
fn defaults_to_common_focus_and_break_durations() {
    let settings = Settings::default();

    assert_eq!(settings.focus_minutes(), 25);
    assert_eq!(settings.short_break_minutes(), 5);
    assert_eq!(settings.long_break_minutes(), 15);
    assert_eq!(settings.sessions_until_long_break(), 4);
    assert!(settings.sound_enabled());
}

#[test]
fn creates_settings_with_custom_values() {
    let settings = Settings::new(40, 8, 20, 3, false).unwrap();

    assert_eq!(settings.focus_minutes(), 40);
    assert_eq!(settings.short_break_minutes(), 8);
    assert_eq!(settings.long_break_minutes(), 20);
    assert_eq!(settings.sessions_until_long_break(), 3);
    assert!(!settings.sound_enabled());
}

#[test]
fn rejects_zero_durations() {
    assert_eq!(
        Settings::new(0, 5, 15, 4, true),
        Err(SettingsError::DurationsMustBePositive)
    );
    assert_eq!(
        Settings::new(25, 0, 15, 4, true),
        Err(SettingsError::DurationsMustBePositive)
    );
    assert_eq!(
        Settings::new(25, 5, 0, 4, true),
        Err(SettingsError::DurationsMustBePositive)
    );
}

#[test]
fn rejects_zero_long_break_interval() {
    assert_eq!(
        Settings::new(25, 5, 15, 0, true),
        Err(SettingsError::SessionsUntilLongBreakMustBePositive)
    );
}
