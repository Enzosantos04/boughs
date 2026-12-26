mod common;

use std::{fs, path::Path, time::Duration};

use boughs_lib::{
    domain::{
        diff::{ChangedFile, LineCount},
        worktree::Worktree,
    },
    error::AppError,
    services::worktree_service::WorktreeService,
};
use common::{git, repository};
use tempfile::TempDir;

/// A session that has just started from `main`.
struct Fixture {
    repo: TempDir,
    _data: TempDir,
    service: WorktreeService,
    root: String,
    worktree: Worktree,
}

impl Fixture {
    async fn new() -> Self {
        let (repo, data) = (repository(), TempDir::new().unwrap());
        // Wins over the configuration of who runs the tests.
        for (name, value) in [
            ("user.name", "Test"),
            ("user.email", "test@example.com"),
            ("commit.gpgsign", "false"),
            ("core.autocrlf", "false"),
            ("core.hooksPath", "no-hooks"),
        ] {
            git(repo.path(), &["config", name, value]);
        }
        fs::write(repo.path().join("file.txt"), "one\ntwo\nthree\n").unwrap();
        fs::write(repo.path().join("old.txt"), "a\nb\nc\nd\n").unwrap();
        git(repo.path(), &["add", "."]);
        git(repo.path(), &["commit", "--quiet", "-m", "second"]);

        let service = WorktreeService::new(data.path().join("work trees"));
        let folder = repo.path().to_str().unwrap().to_string();
        let (root, worktree) = service.create(folder, None).await.unwrap();
        Self {
            repo,
            _data: data,
            service,
            root,
            worktree,
        }
    }

    fn session(&self) -> &Path {
        Path::new(&self.worktree.path)
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.session().join(name), text).unwrap();
    }

    /// Of the folder of the user.
    async fn files_in_place(&self) -> Vec<String> {
        let folder = self.service.in_place(self.root.clone()).await.unwrap();
        let diff = self.service.diff(folder).await.unwrap();
        diff.files.into_iter().map(|file| file.path).collect()
    }

    async fn files(&self) -> Vec<ChangedFile> {
        let diff = self.service.diff(self.worktree.clone()).await.unwrap();
        diff.files
    }

    async fn merge(&self, message: Option<&str>) -> Result<(), AppError> {
        let message = message.map(str::to_string);
        self.service
            .merge(self.root.clone(), self.worktree.clone(), message)
            .await
    }

    /// Last commit and pending changes of the user's folder.
    fn state(&self) -> (String, String) {
        (
            git(self.repo.path(), &["rev-parse", "HEAD"]),
            git(self.repo.path(), &["status", "--short"]),
        )
    }
}

fn changed(path: &str, old_path: Option<&str>, lines: Option<(u32, u32)>) -> ChangedFile {
    ChangedFile {
        path: path.to_string(),
        old_path: old_path.map(str::to_string),
        lines: lines.map(|(added, removed)| LineCount { added, removed }),
    }
}

#[tokio::test]
async fn compares_with_the_commit_the_session_started_from() {
    let fixture = Fixture::new().await;
    let empty = fixture.service.diff(fixture.worktree.clone()).await;
    let empty = empty.unwrap();
    assert!(empty.files.is_empty() && !empty.uncommitted);

    // Newer commits on the base branch are not changes of the session.
    fs::write(fixture.repo.path().join("later.txt"), "later\n").unwrap();
    git(fixture.repo.path(), &["add", "."]);
    git(fixture.repo.path(), &["commit", "--quiet", "-m", "later"]);

    fixture.write("file.txt", "one\n2\nthree\n");
    git(fixture.session(), &["commit", "--quiet", "-am", "edit"]);
    fs::rename(
        fixture.session().join("old.txt"),
        fixture.session().join("ação [1].txt"),
    )
    .unwrap();
    fixture.write("binary", "\0\u{1}");
    fixture.write("new.txt", "new\n");
    let before = git(fixture.session(), &["status", "--short"]);

    let diff = fixture.service.diff(fixture.worktree.clone()).await;
    let diff = diff.unwrap();
    assert!(diff.uncommitted);
    let mut files = diff.files;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(
        files,
        [
            changed("ação [1].txt", Some("old.txt"), Some((0, 0))),
            changed("binary", None, None),
            changed("file.txt", None, Some((1, 1))),
            changed("new.txt", None, Some((1, 0))),
        ]
    );

    // The index of the agent stays the same, with nothing left next to it.
    assert_eq!(git(fixture.session(), &["status", "--short"]), before);
    let git_dir = git(fixture.session(), &["rev-parse", "--absolute-git-dir"]);
    let left = fs::read_dir(git_dir).unwrap().filter(|entry| {
        let name = entry.as_ref().unwrap().file_name();
        name.to_string_lossy().starts_with("boughs-index")
    });
    assert_eq!(left.count(), 0);
}

/// Git trusts the size and the time of a file, except if the index is as recent
/// as the file.
#[tokio::test]
async fn notices_an_edit_right_after_the_checkout() {
    let fixture = Fixture::new().await;
    // Same size, and most likely the same second.
    fixture.write("file.txt", "one\nTWO\nthree\n");
    tokio::time::sleep(Duration::from_millis(1_100)).await;
    assert_eq!(
        fixture.files().await,
        [changed("file.txt", None, Some((1, 1)))]
    );
}

#[tokio::test]
async fn shows_the_lines_of_each_file() {
    let fixture = Fixture::new().await;
    // Settings that would change the output.
    for (name, value) in [
        ("color.ui", "always"),
        ("diff.external", "false"),
        ("diff.noprefix", "true"),
        ("diff.suppressBlankEmpty", "true"),
    ] {
        git(fixture.repo.path(), &["config", name, value]);
    }
    fixture.write("file.txt", "one\n2\nthree\n");
    fixture.write("[f]ile.txt", "\nstar");
    fs::rename(
        fixture.session().join("old.txt"),
        fixture.session().join("moved.txt"),
    )
    .unwrap();

    let lines = async |path: &str, old_path: Option<&str>| {
        let (path, old_path) = (path.to_string(), old_path.map(str::to_string));
        let diff = fixture
            .service
            .file_diff(fixture.worktree.clone(), path, old_path)
            .await
            .unwrap();
        let lines = diff.hunks.into_iter().flat_map(|hunk| hunk.lines);
        lines
            .map(|line| (line.old, line.new, line.text))
            .collect::<Vec<_>>()
    };
    let line = |old, new, text: &str| (old, new, text.to_string());
    assert_eq!(
        lines("file.txt", None).await,
        [
            line(Some(1), Some(1), "one"),
            line(Some(2), None, "two"),
            line(None, Some(2), "2"),
            line(Some(3), Some(3), "three"),
        ]
    );
    // Not `file.txt`, which the name would match as a pattern.
    assert_eq!(
        lines("[f]ile.txt", None).await,
        [line(None, Some(1), ""), line(None, Some(2), "star")]
    );
    assert_eq!(lines("moved.txt", Some("old.txt")).await, []);
}

#[tokio::test]
async fn commits_and_merges() {
    let fixture = Fixture::new().await;
    fixture.write("new.txt", "new\n");
    let result = fixture.merge(None).await;
    assert!(matches!(result, Err(AppError::CommitMessageMissing)));

    // New files of the user do not get in the way.
    fs::write(fixture.repo.path().join("notes.txt"), "").unwrap();
    fixture.merge(Some("-Add \"new\"")).await.unwrap();

    let repo = fixture.repo.path();
    assert_eq!(fs::read_to_string(repo.join("new.txt")).unwrap(), "new\n");
    assert_eq!(git(repo, &["status", "--short"]), "?? notes.txt");
    let subject = |commit| git(repo, &["log", "-1", "--format=%s", commit]);
    let expected = format!("Merge branch '{}'", fixture.worktree.branch);
    assert_eq!(subject("HEAD"), expected);
    assert_eq!(subject("HEAD^2"), "-Add \"new\"");

    // The session can go on and be merged again.
    assert_eq!(fixture.files().await, []);
    assert!(matches!(
        fixture.merge(None).await,
        Err(AppError::NothingToMerge)
    ));
    fixture.write("new.txt", "newer\n");
    assert_eq!(
        fixture.files().await,
        [changed("new.txt", None, Some((1, 1)))]
    );
    fixture.merge(Some("Edit")).await.unwrap();
    assert_eq!(fs::read_to_string(repo.join("new.txt")).unwrap(), "newer\n");
}

#[tokio::test]
async fn merges_the_branch_the_agent_switched_to() {
    let fixture = Fixture::new().await;
    git(fixture.session(), &["switch", "--quiet", "-c", "renamed"]);
    fixture.write("new.txt", "new\n");
    fixture.merge(Some("Add")).await.unwrap();
    assert!(fixture.repo.path().join("new.txt").exists());

    git(fixture.session(), &["switch", "--quiet", "--detach"]);
    let result = fixture.merge(Some("Add")).await;
    assert!(matches!(result, Err(AppError::SessionDetached)));
}

#[tokio::test]
async fn undoes_a_merge_with_conflicts() {
    let fixture = Fixture::new().await;
    fs::write(fixture.repo.path().join("file.txt"), "mine\n").unwrap();
    git(fixture.repo.path(), &["commit", "--quiet", "-am", "mine"]);
    let before = fixture.state();

    fixture.write("file.txt", "theirs\n");
    fixture.write("new.txt", "new\n");
    let result = fixture.merge(Some("Edit")).await;
    assert!(matches!(
        result,
        Err(AppError::MergeConflict { base, files }) if base == "main" && files == ["file.txt"]
    ));
    assert_eq!(fixture.state(), before);
    let text = fs::read_to_string(fixture.repo.path().join("file.txt"));
    assert_eq!(text.unwrap(), "mine\n");
    assert!(!fixture.repo.path().join("new.txt").exists());

    // The agent starts to resolve it. A file with conflict marks must not be merged.
    let output = std::process::Command::new("git")
        .args(["merge", "--quiet", "main"])
        .current_dir(fixture.session())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let result = fixture.merge(Some("Edit")).await;
    assert!(matches!(result, Err(AppError::SessionConflict(files)) if files == ["file.txt"]));

    fixture.write("file.txt", "both\n");
    git(fixture.session(), &["commit", "--quiet", "-am", "resolve"]);
    fixture.merge(None).await.unwrap();
    let text = fs::read_to_string(fixture.repo.path().join("file.txt"));
    assert_eq!(text.unwrap(), "both\n");
}

#[tokio::test]
async fn does_nothing_when_the_users_folder_is_not_ready() {
    let fixture = Fixture::new().await;
    let repo = fixture.repo.path();
    fixture.write("new.txt", "new\n");
    let refused = async |expected: fn(&AppError) -> bool| {
        let before = fixture.state();
        let error = fixture.merge(Some("Add")).await.unwrap_err();
        assert!(expected(&error), "{error:?}");
        assert_eq!(fixture.state(), before);
    };

    git(repo, &["switch", "--quiet", "-c", "other"]);
    refused(|error| {
        matches!(error, AppError::WrongBranch { current, base } if current == "other" && base == "main")
    })
    .await;
    git(repo, &["switch", "--quiet", "--detach"]);
    refused(|error| matches!(error, AppError::DetachedHead)).await;
    git(repo, &["switch", "--quiet", "main"]);

    fs::write(repo.join("file.txt"), "pending\n").unwrap();
    refused(|error| matches!(error, AppError::UncommittedChanges)).await;
    git(repo, &["restore", "file.txt"]);

    // A merge of the user that is ready to be committed must not be undone.
    let head = git(repo, &["rev-parse", "HEAD"]);
    fs::write(repo.join(".git").join("MERGE_HEAD"), format!("{head}\n")).unwrap();
    refused(|error| matches!(error, AppError::MergeInProgress)).await;
    fs::remove_file(repo.join(".git").join("MERGE_HEAD")).unwrap();

    // Until here, not even the commit in the session was made.
    assert_eq!(git(fixture.session(), &["status", "--short"]), "?? new.txt");

    fs::write(repo.join("new.txt"), "of the user\n").unwrap();
    refused(|error| matches!(error, AppError::Git(message) if message.contains("new.txt"))).await;
    let text = fs::read_to_string(repo.join("new.txt")).unwrap();
    assert_eq!(text, "of the user\n");
}

#[tokio::test]
async fn the_diff_of_the_folder_is_what_is_not_in_a_commit() {
    let test = Fixture::new().await;
    // What a session with its own copy does is not there.
    test.write("elsewhere.txt", "x\n");
    assert!(test.files_in_place().await.is_empty());

    let root = Path::new(&test.root);
    fs::write(root.join("file.txt"), "one\n2\nthree\n").unwrap();
    fs::write(root.join("new.txt"), "new\n").unwrap();
    assert_eq!(test.files_in_place().await, ["file.txt", "new.txt"]);

    git(root, &["add", "."]);
    git(root, &["commit", "--quiet", "-m", "third"]);
    assert!(test.files_in_place().await.is_empty());
}
