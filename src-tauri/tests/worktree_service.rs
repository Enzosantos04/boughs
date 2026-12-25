#![cfg(unix)]

mod common;

use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use boughs_lib::{error::AppError, services::worktree_service::WorktreeService};
use common::{git, repository};
use tempfile::TempDir;

fn text(path: &Path) -> String {
    path.to_str().unwrap().to_string()
}

/// The folder does not exist yet and has a space, like "Application Support".
fn service(data: &TempDir) -> WorktreeService {
    WorktreeService::new(data.path().join("app data").join("worktrees"))
}

fn is_empty(data: &TempDir) -> bool {
    fs::read_dir(data.path().join("app data").join("worktrees"))
        .map_or(true, |mut entries| entries.next().is_none())
}

#[tokio::test]
async fn isolates_sessions_of_the_same_repository() {
    let (repo, data) = (repository(), TempDir::new().unwrap());
    let service = service(&data);
    fs::write(repo.path().join("file.txt"), "not committed").unwrap();

    let (first, second) = tokio::join!(
        service.create(text(repo.path()), None),
        service.create(text(repo.path()), None)
    );
    let ((root, first), (_, second)) = (first.unwrap(), second.unwrap());

    assert_eq!(Path::new(&root), repo.path().canonicalize().unwrap());
    assert_ne!(first.path, second.path);
    assert_ne!(first.branch, second.branch);
    assert_eq!(first.base_branch, "main");
    let first_dir = Path::new(&first.path);
    assert_eq!(git(first_dir, &["branch", "--show-current"]), first.branch);
    assert_eq!(
        fs::read_to_string(first_dir.join("file.txt")).unwrap(),
        "committed"
    );

    fs::write(first_dir.join("new.txt"), "").unwrap();
    assert!(!Path::new(&second.path).join("new.txt").exists());
    assert_eq!(git(repo.path(), &["status", "--short"]), "M file.txt");
    assert_eq!(git(repo.path(), &["branch", "--show-current"]), "main");
}

#[tokio::test]
async fn uses_the_repository_root_and_the_current_branch() {
    let (repo, data) = (repository(), TempDir::new().unwrap());
    git(repo.path(), &["switch", "--quiet", "-c", "feature/ação"]);
    let inner = repo.path().join("inner");
    fs::create_dir(&inner).unwrap();

    let (root, worktree) = service(&data)
        .create(text(&inner), Some("Fix the bug"))
        .await
        .unwrap();
    assert_eq!(Path::new(&root), repo.path().canonicalize().unwrap());
    assert_eq!(worktree.base_branch, "feature/ação");
    assert!(worktree.branch.starts_with("boughs/fix-the-bug-"));
}

#[tokio::test]
async fn discards_the_folder_and_the_branch() {
    let (repo, data) = (repository(), TempDir::new().unwrap());
    let service = service(&data);
    let (root, worktree) = service.create(text(repo.path()), None).await.unwrap();
    service.discard(root, worktree).await.unwrap();
    assert!(is_empty(&data));
    assert_eq!(git(repo.path(), &["branch", "--list", "boughs/*"]), "");
}

#[tokio::test]
async fn leaves_nothing_behind_when_a_hook_fails() {
    let (repo, data) = (repository(), TempDir::new().unwrap());
    let hook = repo.path().join(".git/hooks/post-checkout");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "#!/bin/sh\necho broken hook >&2\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    // Wins over a `core.hooksPath` in the user's configuration.
    let hooks = text(hook.parent().unwrap());
    git(repo.path(), &["config", "core.hooksPath", &hooks]);

    let result = service(&data).create(text(repo.path()), None).await;
    assert!(matches!(&result, Err(AppError::Git(message)) if message.contains("broken hook")));
    assert!(is_empty(&data));
    assert_eq!(git(repo.path(), &["branch", "--list", "boughs/*"]), "");
}

#[tokio::test]
async fn rejects_folders_it_cannot_branch_from() {
    let data = TempDir::new().unwrap();
    let service = service(&data);

    let plain = TempDir::new().unwrap();
    let result = service.create(text(plain.path()), None).await;
    assert!(matches!(result, Err(AppError::NotARepository(_))));

    let empty = TempDir::new().unwrap();
    git(empty.path(), &["init", "--quiet"]);
    let result = service.create(text(empty.path()), None).await;
    assert!(matches!(result, Err(AppError::EmptyRepository)));

    let detached = repository();
    git(detached.path(), &["switch", "--quiet", "--detach"]);
    let result = service.create(text(detached.path()), None).await;
    assert!(matches!(result, Err(AppError::DetachedHead)));

    assert!(is_empty(&data));
}
