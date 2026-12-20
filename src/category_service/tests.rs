use super::*;
use crate::category::CategoryError;
use crate::database::Database;
use crate::project_service::ProjectService;
use uuid::Uuid;

struct Fixture {
    database: Database,
    projects: ProjectService,
    categories: CategoryService,
}

impl Fixture {
    fn new() -> Self {
        Self {
            database: Database::in_memory().unwrap(),
            projects: ProjectService::new(),
            categories: CategoryService::new(),
        }
    }

    fn create_project(&mut self, name: &str) -> Uuid {
        self.projects
            .create_project(&mut self.database, name)
            .unwrap()
            .0
    }

    fn create_category(&mut self, project_id: Uuid, name: &str) -> Uuid {
        self.categories
            .create_category(&mut self.database, project_id, name)
            .unwrap()
    }
}

#[test]
fn creates_category_for_active_project_and_returns_its_id() {
    let mut fixture = Fixture::new();
    let project_id = fixture.create_project("Focus");

    let category_id = fixture.create_category(project_id, "  Weekly Review  ");

    let category = fixture
        .categories
        .get_category(&fixture.database, category_id)
        .unwrap()
        .unwrap();
    assert_eq!(category.id(), category_id);
    assert_eq!(category.project_id(), project_id);
    assert_eq!(category.name(), "Weekly Review");
}

#[test]
fn rejects_invalid_category_name() {
    let mut fixture = Fixture::new();
    let project_id = fixture.create_project("Focus");

    let result = fixture
        .categories
        .create_category(&mut fixture.database, project_id, "  ");

    assert_eq!(
        result,
        Err(CategoryServiceError::Category(CategoryError::InvalidName))
    );
}

#[test]
fn rejects_category_creation_for_missing_project() {
    let mut fixture = Fixture::new();

    let result = fixture
        .categories
        .create_category(&mut fixture.database, Uuid::new_v4(), "Inbox");

    assert_eq!(result, Err(CategoryServiceError::ProjectNotFound));
}

#[test]
fn rejects_category_creation_for_archived_project() {
    let mut fixture = Fixture::new();
    let project_id = fixture.create_project("Focus");
    fixture
        .projects
        .archive_project(&mut fixture.database, project_id)
        .unwrap();

    let result = fixture
        .categories
        .create_category(&mut fixture.database, project_id, "Inbox");

    assert_eq!(result, Err(CategoryServiceError::ProjectArchived));
}

#[test]
fn category_names_are_unique_within_a_project_ignoring_case_and_whitespace() {
    let mut fixture = Fixture::new();
    let project_id = fixture.create_project("Focus");
    fixture.create_category(project_id, "Inbox");

    let result = fixture
        .categories
        .create_category(&mut fixture.database, project_id, "  inbox  ");

    assert_eq!(result, Err(CategoryServiceError::DuplicateName));
    assert_eq!(
        fixture
            .categories
            .list_categories_for_project(&fixture.database, project_id)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn same_category_names_are_allowed_in_different_projects() {
    let mut fixture = Fixture::new();
    let first_project_id = fixture.create_project("First");
    let second_project_id = fixture.create_project("Second");

    fixture.create_category(first_project_id, "Inbox");
    fixture.create_category(second_project_id, "Inbox");

    assert_eq!(
        fixture
            .categories
            .list_categories_for_project(&fixture.database, first_project_id)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        fixture
            .categories
            .list_categories_for_project(&fixture.database, second_project_id)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn retrieves_category_and_lists_only_categories_for_the_requested_project() {
    let mut fixture = Fixture::new();
    let first_project_id = fixture.create_project("First");
    let second_project_id = fixture.create_project("Second");
    let first_category_id = fixture.create_category(first_project_id, "Inbox");
    fixture.create_category(second_project_id, "Inbox");

    assert_eq!(
        fixture
            .categories
            .get_category(&fixture.database, first_category_id)
            .unwrap()
            .unwrap()
            .project_id(),
        first_project_id
    );
    let categories = fixture
        .categories
        .list_categories_for_project(&fixture.database, first_project_id)
        .unwrap();
    assert_eq!(categories.len(), 1);
    assert!(
        categories
            .iter()
            .all(|category| category.project_id() == first_project_id)
    );
}

#[test]
fn returns_none_for_missing_category() {
    let fixture = Fixture::new();

    assert!(
        fixture
            .categories
            .get_category(&fixture.database, Uuid::new_v4())
            .unwrap()
            .is_none()
    );
}

#[test]
fn renames_category_without_changing_its_identity() {
    let mut fixture = Fixture::new();
    let project_id = fixture.create_project("Focus");
    let category_id = fixture.create_category(project_id, "Inbox");

    fixture
        .categories
        .rename_category(&mut fixture.database, category_id, "  Planning  ")
        .unwrap();

    let category = fixture
        .categories
        .get_category(&fixture.database, category_id)
        .unwrap()
        .unwrap();
    assert_eq!(category.id(), category_id);
    assert_eq!(category.name(), "Planning");
}

#[test]
fn rejects_rename_to_another_categories_name_without_mutating_the_category() {
    let mut fixture = Fixture::new();
    let project_id = fixture.create_project("Focus");
    let first_id = fixture.create_category(project_id, "Inbox");
    let second_id = fixture.create_category(project_id, "Planning");

    let result = fixture
        .categories
        .rename_category(&mut fixture.database, first_id, " planning ");

    assert_eq!(result, Err(CategoryServiceError::DuplicateName));
    assert_eq!(
        fixture
            .categories
            .get_category(&fixture.database, first_id)
            .unwrap()
            .unwrap()
            .name(),
        "Inbox"
    );
    assert_eq!(
        fixture
            .categories
            .get_category(&fixture.database, second_id)
            .unwrap()
            .unwrap()
            .name(),
        "Planning"
    );
}

#[test]
fn rejects_invalid_rename_without_mutating_the_category() {
    let mut fixture = Fixture::new();
    let project_id = fixture.create_project("Focus");
    let category_id = fixture.create_category(project_id, "Inbox");

    let result = fixture
        .categories
        .rename_category(&mut fixture.database, category_id, "  ");

    assert_eq!(
        result,
        Err(CategoryServiceError::Category(CategoryError::InvalidName))
    );
    assert_eq!(
        fixture
            .categories
            .get_category(&fixture.database, category_id)
            .unwrap()
            .unwrap()
            .name(),
        "Inbox"
    );
}

#[test]
fn rejects_rename_for_missing_category() {
    let mut fixture = Fixture::new();

    let result =
        fixture
            .categories
            .rename_category(&mut fixture.database, Uuid::new_v4(), "Planning");

    assert_eq!(result, Err(CategoryServiceError::CategoryNotFound));
}

#[test]
fn categories_remain_listed_after_archival_but_cannot_be_renamed() {
    let mut fixture = Fixture::new();
    let project_id = fixture.create_project("Focus");
    let category_id = fixture.create_category(project_id, "Inbox");
    fixture
        .projects
        .archive_project(&mut fixture.database, project_id)
        .unwrap();

    let result = fixture
        .categories
        .rename_category(&mut fixture.database, category_id, "Planning");

    assert_eq!(result, Err(CategoryServiceError::ProjectArchived));
    assert_eq!(
        fixture
            .categories
            .get_category(&fixture.database, category_id)
            .unwrap()
            .unwrap()
            .name(),
        "Inbox"
    );
    assert_eq!(
        fixture
            .categories
            .list_categories_for_project(&fixture.database, project_id)
            .unwrap()
            .len(),
        1
    );
}
