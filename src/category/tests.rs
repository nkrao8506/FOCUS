use super::*;
use chrono::Utc;
use uuid::Uuid;

#[test]
fn creates_category_with_trimmed_name_and_timestamps() {
    let project_id = Uuid::new_v4();
    let before = Utc::now();

    let category = Category::new(project_id, "  Weekly Review  ").unwrap();

    let after = Utc::now();
    assert!(!category.id().is_nil());
    assert_eq!(category.project_id(), project_id);
    assert_eq!(category.name(), "Weekly Review");
    assert!(*category.created_at() >= before);
    assert!(*category.created_at() <= after);
}

#[test]
fn rejects_empty_and_whitespace_only_category_names() {
    for name in ["", "   "] {
        assert!(matches!(
            Category::new(Uuid::new_v4(), name),
            Err(CategoryError::InvalidName)
        ));
    }
}

#[test]
fn renames_category_without_changing_its_identity_or_parent() {
    let project_id = Uuid::new_v4();
    let mut category = Category::new(project_id, "Backlog").unwrap();
    let category_id = category.id();

    category.rename("  In Progress  ").unwrap();

    assert_eq!(category.id(), category_id);
    assert_eq!(category.project_id(), project_id);
    assert_eq!(category.name(), "In Progress");
}

#[test]
fn invalid_rename_preserves_existing_category_name() {
    let mut category = Category::new(Uuid::new_v4(), "Backlog").unwrap();

    assert_eq!(category.rename("  "), Err(CategoryError::InvalidName));
    assert_eq!(category.name(), "Backlog");
}
