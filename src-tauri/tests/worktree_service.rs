#![cfg(unix)]

mod common;

use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use boughs_lib::{
    domain::worktree::KeepReason, error::AppError, services::worktree_service::WorktreeService,
};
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
    assert_eq!(worktree.branch, "fix-the-bug");
}

#[tokio::test]
async fn a_folder_without_git_is_a_project_without_a_branch() {
    let (plain, data) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let service = service(&data);
    let project = service.project(format!("{}/", text(plain.path()))).await;
    let project = project.unwrap();
    assert_eq!(project.path, text(plain.path()));
    assert_eq!(project.branch, None);
    assert!(project.can_start_git);

    // Broken, but not outside git: it must not lose the isolation in silence.
    fs::create_dir(plain.path().join(".git")).unwrap();
    let result = service.project(text(plain.path())).await;
    assert!(matches!(result, Err(AppError::NotARepository(_))));
}

#[tokio::test]
async fn starts_git_in_a_folder_without_it() {
    let (plain, data) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    fs::create_dir(plain.path().join("node_modules")).unwrap();
    for file in ["a.txt", ".env", ".env.example", "node_modules/b.js"] {
        fs::write(plain.path().join(file), "text").unwrap();
    }
    let service = service(&data);
    let folder = text(plain.path());
    let (from, to) = service.start_git(&folder).await.unwrap().unwrap();
    assert_eq!(from, folder);
    let project = service.project(folder.clone()).await.unwrap();
    assert_eq!(project.path, to);
    assert!(project.branch.is_some() && !project.can_start_git);
    let files = git(plain.path(), &["ls-tree", "-r", "--name-only", "HEAD"]);
    assert_eq!(files, ".env.example\na.txt");
    assert_eq!(git(plain.path(), &["status", "--porcelain"]), "");

    let (_, worktree) = service.create(folder.clone(), Some("Go")).await.unwrap();
    assert!(Path::new(&worktree.path).join("a.txt").exists());
    // Only once.
    assert_eq!(service.start_git(&folder).await.unwrap(), None);
}

#[tokio::test]
async fn starts_git_in_an_empty_folder() {
    let (plain, data) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let service = service(&data);
    let folder = text(plain.path());
    assert!(service.start_git(&folder).await.unwrap().is_some());
    service.create(folder, None).await.unwrap();
}

#[tokio::test]
async fn does_not_start_git_in_a_folder_of_projects() {
    let (folder, data) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let inner = folder.path().join("project");
    fs::create_dir(&inner).unwrap();
    git(&inner, &["init", "--quiet"]);
    let service = service(&data);
    assert_eq!(service.start_git(&text(folder.path())).await.unwrap(), None);
    assert!(!folder.path().join(".git").exists());
}

#[tokio::test]
async fn does_not_repeat_the_name_of_a_branch() {
    let (repo, data) = (repository(), TempDir::new().unwrap());
    let service = service(&data);
    let create = async |prompt| {
        let created = service.create(text(repo.path()), prompt).await;
        created.unwrap().1.branch
    };

    let (first, second) = tokio::join!(create(Some("Fix the bug")), create(Some("Fix the bug")));
    let mut names = [first, second];
    names.sort();
    assert_eq!(names, ["fix-the-bug", "fix-the-bug-2"]);

    // Only in the remote, as if someone else had pushed it.
    let remote = "refs/remotes/origin/add-a-page";
    git(repo.path(), &["update-ref", remote, "HEAD"]);
    assert_eq!(create(Some("Add a page")).await, "add-a-page-2");

    assert!(create(None).await.starts_with("session-"));
}

#[tokio::test]
async fn a_session_can_start_from_another_and_go_back_to_it() {
    let (repo, data) = (repository(), TempDir::new().unwrap());
    // Wins over the configuration of who runs the tests.
    for (name, value) in [("user.name", "Test"), ("user.email", "test@example.com")] {
        git(repo.path(), &["config", name, value]);
    }
    let service = service(&data);
    let created = service.create(text(repo.path()), Some("Plan")).await;
    let (root, parent) = created.unwrap();
    let parent_dir = Path::new(&parent.path);
    fs::write(parent_dir.join("plan.txt"), "").unwrap();
    git(parent_dir, &["add", "."]);
    git(parent_dir, &["commit", "--quiet", "-m", "plan"]);

    let create = async |prompt| {
        let created = service.create_from(root.clone(), parent.path.clone(), prompt);
        created.await.unwrap()
    };
    let child = create("Do it").await;
    assert_eq!((&*child.branch, &*child.base_branch), ("do-it", "plan"));
    let folder_name = |path: &Path| text(Path::new(path.file_name().unwrap()));
    assert!(folder_name(Path::new(&child.path)).starts_with(&folder_name(Path::new(&root))));
    assert!(Path::new(&child.path).join("plan.txt").exists());

    fs::write(Path::new(&child.path).join("done.txt"), "").unwrap();
    let message = Some("Do it".to_string());
    let merged = service.merge(parent.path.clone(), child, message).await;
    merged.unwrap();
    assert!(parent_dir.join("done.txt").exists());
    assert!(!repo.path().join("plan.txt").exists());

    // The branch has commits that the one of the user does not.
    let unused = create("Never mind").await;
    service.discard(parent.path.clone(), unused).await.unwrap();
    assert_eq!(git(repo.path(), &["branch", "--list", "never-mind"]), "");
}

#[tokio::test]
async fn discards_the_folder_and_the_branch() {
    let (repo, data) = (repository(), TempDir::new().unwrap());
    let service = service(&data);
    let (root, worktree) = service.create(text(repo.path()), None).await.unwrap();
    service.discard(root, worktree).await.unwrap();
    assert!(is_empty(&data));
    assert_eq!(git(repo.path(), &["branch", "--list"]), "* main");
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
    assert_eq!(git(repo.path(), &["branch", "--list"]), "* main");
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

#[tokio::test]
async fn frees_the_space_of_a_worktree_without_losing_work() {
    let (repo, data) = (repository(), TempDir::new().unwrap());
    let service = service(&data);
    let (root, worktree) = service.create(text(repo.path()), None).await.unwrap();
    let dir = Path::new(&worktree.path);
    let kept = async || {
        let found = service.inspect(vec![worktree.clone()]).await.unwrap();
        found[0].map(|(_, kept)| kept)
    };
    let delete = async || service.delete(root.clone(), worktree.clone()).await;
    let restore = async || service.restore(root.clone(), worktree.clone()).await;

    fs::write(dir.join("work.txt"), "work").unwrap();
    assert_eq!(kept().await, Some(Some(KeepReason::Uncommitted)));
    assert!(matches!(delete().await, Err(AppError::WorktreeHasChanges)));

    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "work"]);
    git(dir, &["switch", "--quiet", "--detach"]);
    assert_eq!(kept().await, Some(Some(KeepReason::OtherBranch)));
    assert!(matches!(
        delete().await,
        Err(AppError::WorktreeOnOtherBranch)
    ));

    git(dir, &["switch", "--quiet", &worktree.branch]);
    assert_eq!(kept().await, Some(None));
    delete().await.unwrap();
    assert!(!dir.exists());
    assert_eq!(kept().await, None);

    restore().await.unwrap();
    assert_eq!(fs::read_to_string(dir.join("work.txt")).unwrap(), "work");
    assert_eq!(git(dir, &["branch", "--show-current"]), worktree.branch);
    // With the folder in place, there is nothing to do.
    restore().await.unwrap();

    delete().await.unwrap();
    git(repo.path(), &["branch", "--quiet", "-D", &worktree.branch]);
    assert!(matches!(restore().await, Err(AppError::FolderMissing(_))));
}

#[tokio::test]
async fn measures_the_space_of_a_worktree() {
    let (repo, data) = (repository(), TempDir::new().unwrap());
    let service = service(&data);
    let (_, worktree) = service.create(text(repo.path()), None).await.unwrap();
    let size = async || {
        service.inspect(vec![worktree.clone()]).await.unwrap()[0]
            .unwrap()
            .0
    };
    let before = size().await;
    let inner = Path::new(&worktree.path).join("inner");
    fs::create_dir(&inner).unwrap();
    fs::write(inner.join("large"), vec![1; 1 << 20]).unwrap();
    assert!(size().await >= before + (1 << 20));
}
