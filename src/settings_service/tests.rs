use super::*;
use crate::database::Database;

#[test]
fn returns_defaults_when_no_settings_have_been_saved() {
    let database = Database::in_memory().unwrap();

    assert_eq!(
        SettingsService::new().get_settings(&database).unwrap(),
        Settings::default()
    );
}

#[test]
fn saves_and_loads_settings_from_the_database() {
    let mut database = Database::in_memory().unwrap();
    let service = SettingsService::new();
    let settings = Settings::new(40, 8, 20, 3, false).unwrap();

    service.save_settings(&mut database, &settings).unwrap();

    assert_eq!(service.get_settings(&database).unwrap(), settings);
}

#[test]
fn saving_settings_replaces_the_previous_values() {
    let mut database = Database::in_memory().unwrap();
    let service = SettingsService::new();
    service
        .save_settings(&mut database, &Settings::default())
        .unwrap();
    let replacement = Settings::new(50, 10, 25, 5, false).unwrap();

    service.save_settings(&mut database, &replacement).unwrap();

    assert_eq!(service.get_settings(&database).unwrap(), replacement);
    let rows: i64 = database
        .connection()
        .query_row("SELECT COUNT(*) FROM app_settings", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 5);
}
