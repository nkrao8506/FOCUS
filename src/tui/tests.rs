use super::*;
use crate::database::Database;

fn press(
    state: &mut UiState,
    application: &mut Application,
    projects: &[Project],
    tasks: &[Task],
    code: KeyCode,
) {
    assert!(!handle_key(code, state, application, projects, tasks).unwrap());
}

fn type_text(
    value: &str,
    state: &mut UiState,
    application: &mut Application,
    projects: &[Project],
    tasks: &[Task],
) {
    for character in value.chars() {
        press(
            state,
            application,
            projects,
            tasks,
            KeyCode::Char(character),
        );
    }
}

#[test]
fn creates_project_and_task_through_the_tui_workflow() {
    let mut application = Application::new(Database::in_memory().unwrap());
    let mut state = UiState::new();
    let no_projects = [];
    let no_tasks = [];

    press(
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
        KeyCode::Char('n'),
    );
    type_text(
        "Writing",
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
    );
    press(
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
        KeyCode::Enter,
    );

    let projects = application.list_projects().unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].name(), "writing");
    state.pane = Pane::Tasks;
    press(
        &mut state,
        &mut application,
        &projects,
        &no_tasks,
        KeyCode::Char('n'),
    );
    type_text(
        "Draft chapter",
        &mut state,
        &mut application,
        &projects,
        &no_tasks,
    );
    press(
        &mut state,
        &mut application,
        &projects,
        &no_tasks,
        KeyCode::Enter,
    );

    let tasks = application.list_tasks(Some(projects[0].id())).unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].title(), "Draft chapter");
    let categories = application
        .list_categories_for_project(projects[0].id())
        .unwrap();
    assert_eq!(categories.len(), 1);
    assert_eq!(categories[0].name(), "Tasks");
}

#[test]
fn task_creation_lets_the_user_choose_an_existing_category() {
    let mut application = Application::new(Database::in_memory().unwrap());
    let (project_id, _) = application.create_project("Writing").unwrap();
    application.create_category(project_id, "Research").unwrap();
    let mut state = UiState::new();
    state.pane = Pane::Tasks;
    let projects = application.list_projects().unwrap();
    let no_tasks = [];

    press(
        &mut state,
        &mut application,
        &projects,
        &no_tasks,
        KeyCode::Char('n'),
    );
    type_text(
        "Read sources",
        &mut state,
        &mut application,
        &projects,
        &no_tasks,
    );
    press(
        &mut state,
        &mut application,
        &projects,
        &no_tasks,
        KeyCode::Enter,
    );

    assert!(matches!(state.mode, InputMode::TaskCategory { .. }));
    press(
        &mut state,
        &mut application,
        &projects,
        &no_tasks,
        KeyCode::Enter,
    );
    let tasks = application.list_tasks(Some(project_id)).unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].title(), "Read sources");
}

#[test]
fn task_pane_can_complete_and_reopen_tasks() {
    let mut application = Application::new(Database::in_memory().unwrap());
    let (project_id, _) = application.create_project("Writing").unwrap();
    let category_id = application.create_category(project_id, "Tasks").unwrap();
    let task_id = application.create_task(category_id, "Draft", None).unwrap();
    let projects = application.list_projects().unwrap();
    let mut state = UiState::new();
    state.pane = Pane::Tasks;

    let tasks = application.list_tasks(Some(project_id)).unwrap();
    press(
        &mut state,
        &mut application,
        &projects,
        &tasks,
        KeyCode::Char(' '),
    );
    assert!(application.list_tasks(Some(project_id)).unwrap()[0].is_completed());

    let tasks = application.list_tasks(Some(project_id)).unwrap();
    press(
        &mut state,
        &mut application,
        &projects,
        &tasks,
        KeyCode::Char(' '),
    );
    let reopened = application.list_tasks(Some(project_id)).unwrap();
    assert_eq!(reopened[0].id(), task_id);
    assert!(!reopened[0].is_completed());
}

#[test]
fn project_pane_confirms_archival() {
    let mut application = Application::new(Database::in_memory().unwrap());
    let (project_id, _) = application.create_project("Writing").unwrap();
    let projects = application.list_projects().unwrap();
    let no_tasks = [];
    let mut state = UiState::new();

    press(
        &mut state,
        &mut application,
        &projects,
        &no_tasks,
        KeyCode::Char('x'),
    );
    assert!(matches!(state.mode, InputMode::ConfirmArchive { .. }));
    press(
        &mut state,
        &mut application,
        &projects,
        &no_tasks,
        KeyCode::Enter,
    );

    assert!(
        application
            .list_projects()
            .unwrap()
            .iter()
            .find(|project| project.id() == project_id)
            .unwrap()
            .is_archived()
    );
}

#[test]
fn timer_settings_can_be_changed_and_saved_from_the_tui() {
    let mut application = Application::new(Database::in_memory().unwrap());
    let mut state = UiState::new();
    let no_projects = [];
    let no_tasks = [];

    press(
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
        KeyCode::Char('t'),
    );
    type_text("40", &mut state, &mut application, &no_projects, &no_tasks);
    press(
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
        KeyCode::Down,
    );
    type_text("7", &mut state, &mut application, &no_projects, &no_tasks);
    press(
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
        KeyCode::Down,
    );
    type_text("12", &mut state, &mut application, &no_projects, &no_tasks);
    press(
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
        KeyCode::Down,
    );
    type_text("3", &mut state, &mut application, &no_projects, &no_tasks);
    press(
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
        KeyCode::Down,
    );
    press(
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
        KeyCode::Char(' '),
    );
    press(
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
        KeyCode::Enter,
    );

    assert_eq!(
        application.settings().unwrap(),
        Settings::new(40, 7, 12, 3, false).unwrap()
    );
    assert!(matches!(state.mode, InputMode::Normal));
}

#[test]
fn timer_settings_reject_zero_values_without_saving() {
    let mut application = Application::new(Database::in_memory().unwrap());
    let mut state = UiState::new();
    let no_projects = [];
    let no_tasks = [];

    press(
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
        KeyCode::Char('t'),
    );
    press(
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
        KeyCode::Char('0'),
    );
    press(
        &mut state,
        &mut application,
        &no_projects,
        &no_tasks,
        KeyCode::Enter,
    );

    assert_eq!(application.settings().unwrap(), Settings::default());
    assert!(matches!(state.mode, InputMode::TimerSettings { .. }));
    assert_eq!(state.message, "focus and break durations must be positive");
}
