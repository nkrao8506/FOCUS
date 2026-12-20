use super::*;
use crate::focus_session::SessionStatus;

#[test]
fn application_coordinates_project_task_settings_and_focus_session() {
    let mut application = Application::new(Database::in_memory().unwrap());
    let (project_id, _) = application.create_project("Focus").unwrap();
    let category_id = application.create_category(project_id, "Planning").unwrap();
    let task_id = application
        .create_task(category_id, "Ship feature", None)
        .unwrap();
    let settings = Settings::new(1, 2, 3, 4, false).unwrap();
    application.save_settings(&settings).unwrap();

    application.start_focus_session(task_id).unwrap();

    let session = application.current_session().unwrap().unwrap();
    assert_eq!(session.task_id(), Some(task_id));
    assert_eq!(session.status(), SessionStatus::Running);
    assert_eq!(session.planned_seconds(), 60);
    assert_eq!(application.list_tasks(Some(project_id)).unwrap().len(), 1);
}
