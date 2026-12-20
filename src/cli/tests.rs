use super::*;
use clap::Parser;

#[test]
fn parses_settings_with_sound_explicitly_disabled() {
    let cli = Cli::try_parse_from([
        "focus",
        "settings",
        "set",
        "--focus-minutes",
        "30",
        "--short-break-minutes",
        "5",
        "--long-break-minutes",
        "15",
        "--sessions-until-long-break",
        "4",
        "--sound-enabled",
        "false",
    ])
    .unwrap();

    assert!(matches!(
        cli.command,
        Some(Command::Settings {
            action: SettingsCommand::Set {
                sound_enabled: false,
                ..
            }
        })
    ));
}

#[test]
fn parses_task_list_with_optional_project_filter() {
    let project_id = Uuid::new_v4();
    let cli = Cli::try_parse_from([
        "focus",
        "tasks",
        "list",
        "--project",
        &project_id.to_string(),
    ])
    .unwrap();

    assert!(matches!(
        cli.command,
        Some(Command::Tasks {
            action: TaskCommand::List {
                project: Some(id)
            }
        }) if id == project_id
    ));
}
