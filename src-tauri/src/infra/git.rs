//! Runs the installed `git`. Every function here blocks.

use std::{
    env,
    ffi::OsString,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

use uuid::Uuid;

use crate::{
    domain::{
        diff::{ChangedFile, FileDiff},
        worktree::Worktree,
    },
    error::AppError,
    infra::executables::{self, hide_console},
};

/// Set by git when it runs a hook. If Boughs is started from one, these would
/// point every command at that repository instead of the given folder.
const REPOSITORY_VARS: [&str; 6] = [
    "GIT_COMMON_DIR",
    "GIT_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_WORK_TREE",
];

/// What the first commit of a repository that Boughs starts leaves out, besides
/// what the `.gitignore` of the project does: dependencies and secrets.
const LEFT_OUT: &str = "\
node_modules/
.venv/
venv/
__pycache__/
.DS_Store
.env
.env.*
!.env.example
*.pem
*.key
";
/// Git keeps a copy of everything in the first commit.
const MAX_FIRST_COMMIT: u64 = 1024 * 1024 * 1024;
const PERSONAL_FOLDERS: [&str; 9] = [
    "Desktop",
    "Documents",
    "Downloads",
    "Library",
    "Movies",
    "Music",
    "OneDrive",
    "Pictures",
    "Videos",
];

#[derive(Debug, Clone)]
pub struct Git {
    program: PathBuf,
    /// Git hooks and filters, such as LFS, need the user's PATH.
    search_path: OsString,
}

impl Git {
    pub fn find() -> Result<Self, AppError> {
        let (program, search_path) = executables::locate("git")?;
        Ok(Self {
            program,
            search_path,
        })
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    /// Root of the repository that contains `dir`.
    pub fn root(&self, dir: &str) -> Result<String, AppError> {
        let output = self.output(dir, &["rev-parse", "--show-toplevel"])?;
        if !output.status.success() {
            return Err(AppError::NotARepository(message(&output)));
        }
        stdout(output)
    }

    /// `None` when HEAD is detached. The branch may not have commits yet.
    pub fn current_branch(&self, repo: &str) -> Result<Option<String>, AppError> {
        let output = self.output(repo, &["symbolic-ref", "--quiet", "--short", "HEAD"])?;
        match output.status.code() {
            Some(0) => stdout(output).map(Some),
            Some(1) => Ok(None),
            _ => Err(AppError::Git(message(&output))),
        }
    }

    pub fn has_commits(&self, repo: &str) -> Result<bool, AppError> {
        let output = self.output(repo, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])?;
        Ok(output.status.success())
    }

    /// Names of the local branches and of the remote ones that git already
    /// knows, without the name of the remote.
    pub fn branches(&self, repo: &str) -> Result<Vec<String>, AppError> {
        let args = [
            "for-each-ref",
            "--format=%(refname)",
            "refs/heads",
            "refs/remotes",
        ];
        let output = checked(&mut self.command(repo, &args))?;
        // The names may not be in UTF-8.
        let refs = String::from_utf8_lossy(&output.stdout);
        let name = |line: &str| match line.strip_prefix("refs/remotes/") {
            Some(remote) => remote.split_once('/').map(|(_, name)| name.to_string()),
            None => line.strip_prefix("refs/heads/").map(str::to_string),
        };
        Ok(refs.lines().filter_map(name).collect())
    }

    /// Creates the branch and the folder, including missing parents.
    pub fn add_worktree(&self, repo: &str, worktree: &Worktree) -> Result<(), AppError> {
        let base = branch_ref(&worktree.base_branch);
        self.run(
            repo,
            &[
                "worktree",
                "add",
                "--quiet",
                "--no-track",
                "-b",
                &worktree.branch,
                &worktree.path,
                &base,
            ],
        )
    }

    /// Creates the folder of a branch that already exists.
    pub fn restore_worktree(&self, repo: &str, worktree: &Worktree) -> Result<(), AppError> {
        let (path, branch) = (&worktree.path, &worktree.branch);
        self.run(repo, &["worktree", "add", "--quiet", path, branch])
    }

    /// Git refuses if the folder has changes or new files.
    pub fn remove_clean_worktree(&self, repo: &str, worktree: &Worktree) -> Result<(), AppError> {
        self.run(repo, &["worktree", "remove", &worktree.path])
    }

    /// Deletes the folder even if it has changes.
    pub fn remove_worktree(&self, repo: &str, worktree: &Worktree) -> Result<(), AppError> {
        self.run(repo, &["worktree", "remove", "--force", &worktree.path])
    }

    /// Git refuses if the branch has commits that are not merged.
    pub fn delete_merged_branch(&self, repo: &str, branch: &str) -> Result<(), AppError> {
        self.run(repo, &["branch", "--quiet", "-d", branch])
    }

    /// Last commit that the branch of the worktree has in common with its base.
    pub fn merge_base(&self, worktree: &Worktree) -> Result<String, AppError> {
        self.read(
            &worktree.path,
            &["merge-base", &branch_ref(&worktree.base_branch), "HEAD"],
        )
    }

    /// Everything that changed since `commit`, even what is not in a commit yet.
    pub fn changed_files(
        &self,
        worktree: &str,
        commit: &str,
    ) -> Result<Vec<ChangedFile>, AppError> {
        let index = self.index_with_new_files(worktree)?;
        let output = self.diff(worktree, &index, &["--numstat", "-z", commit])?;
        ChangedFile::parse_list(&output).ok_or_else(|| unexpected("diff --numstat"))
    }

    /// `paths` has the old name too, if the file was renamed.
    pub fn file_diff(
        &self,
        worktree: &str,
        commit: &str,
        paths: &[&str],
    ) -> Result<FileDiff, AppError> {
        let index = self.index_with_new_files(worktree)?;
        let args = [&["--unified=3", commit, "--"], paths].concat();
        let output = self.diff(worktree, &index, &args)?;
        FileDiff::parse(&output).ok_or_else(|| unexpected("diff"))
    }

    /// Whether there is something to commit. New files only count with `include_new`.
    pub fn has_changes(&self, dir: &str, include_new: bool) -> Result<bool, AppError> {
        let untracked = if include_new {
            "--untracked-files=normal"
        } else {
            "--untracked-files=no"
        };
        let output = checked(&mut self.command(dir, &["status", "--porcelain", untracked]))?;
        Ok(!output.stdout.is_empty())
    }

    /// Files that a merge left with conflicts.
    pub fn conflicts(&self, dir: &str) -> Result<Vec<String>, AppError> {
        let files = self.read(dir, &["diff", "--name-only", "--diff-filter=U", "-z"])?;
        Ok(files.split_terminator('\0').map(str::to_string).collect())
    }

    /// Commits everything in the folder, including new files.
    pub fn commit_all(&self, dir: &str, message: &str) -> Result<(), AppError> {
        self.run(dir, &["add", "--all"])?;
        self.run(dir, &["commit", "--quiet", "--message", message])
    }

    /// Starts a repository in a folder without git, with a first commit of what
    /// is in it. If it cannot, the folder stays as it was. Returns whether it did.
    pub fn start_repository(&self, dir: &str) -> bool {
        let folder = Path::new(dir);
        if !can_start_repository(folder) {
            return false;
        }
        let started = self.first_commit(dir);
        if started.is_err() {
            // It did not exist before.
            let _ = fs::remove_dir_all(folder.join(".git"));
        }
        started.is_ok()
    }

    fn first_commit(&self, dir: &str) -> Result<(), AppError> {
        let failed = |error: io::Error| AppError::Git(error.to_string());
        self.run(dir, &["init", "--quiet"])?;
        // Not in a `.gitignore`, which would be one more file in the project.
        let info = Path::new(dir).join(".git").join("info");
        fs::create_dir_all(&info).map_err(failed)?;
        fs::write(info.join("exclude"), LEFT_OUT).map_err(failed)?;

        let files = self.read(dir, &["ls-files", "--others", "--exclude-standard", "-z"])?;
        let size: u64 = files
            .split_terminator('\0')
            .filter_map(|file| fs::symlink_metadata(Path::new(dir).join(file)).ok())
            .map(|file| file.len())
            .sum();
        if size > MAX_FIRST_COMMIT {
            return Err(AppError::Git("the folder is too large".to_string()));
        }

        self.run(dir, &["add", "--all"])?;
        let mut args = Vec::new();
        let email = self.output(dir, &["config", "user.email"])?;
        if email.stdout.trim_ascii().is_empty() {
            // Git refuses a commit without an author. Only for this one.
            args.extend([
                "-c",
                "user.name=Boughs",
                "-c",
                "user.email=boughs@localhost",
            ]);
        }
        args.extend([
            "commit",
            "--quiet",
            "--allow-empty",
            "--message",
            "First commit",
        ]);
        self.run(dir, &args)
    }

    /// Whether `branch` has commits that `base` does not.
    pub fn is_ahead(&self, repo: &str, branch: &str, base: &str) -> Result<bool, AppError> {
        let range = format!("{}..{}", branch_ref(base), branch_ref(branch));
        let commits = self.read(repo, &["rev-list", "--count", &range])?;
        Ok(commits != "0")
    }

    pub fn is_merging(&self, repo: &str) -> Result<bool, AppError> {
        let output = self.output(repo, &["rev-parse", "--verify", "--quiet", "MERGE_HEAD"])?;
        Ok(output.status.success())
    }

    /// Merges into the current branch, always with a merge commit. After an
    /// error, `is_merging` tells if there is a merge to abort.
    pub fn merge(&self, repo: &str, branch: &str) -> Result<(), AppError> {
        self.run(
            repo,
            &[
                "merge",
                "--quiet",
                "--commit",
                "--no-ff",
                "--no-squash",
                "--message",
                &format!("Merge branch '{branch}'"),
                &branch_ref(branch),
            ],
        )
    }

    pub fn abort_merge(&self, repo: &str) -> Result<(), AppError> {
        self.run(repo, &["merge", "--abort"])
    }

    /// `git diff` leaves out files that git does not track yet. A copy of the
    /// index has them, so that the real one, which the agent uses, is not touched.
    fn index_with_new_files(&self, worktree: &str) -> Result<TemporaryIndex, AppError> {
        let index = self.read(worktree, &["rev-parse", "--git-path", "index"])?;
        let index = Path::new(worktree).join(index);
        // Next to the original, since it may point to other files in that folder.
        let copy = TemporaryIndex(index.with_file_name(format!("boughs-index-{}", Uuid::new_v4())));
        copy_with_time(&index, &copy.0).map_err(|error| AppError::Git(error.to_string()))?;
        let mut command = self.command(worktree, &["add", "--intent-to-add", "."]);
        checked(command.env("GIT_INDEX_FILE", &copy.0))?;
        Ok(copy)
    }

    /// The options undo user settings that would change the output.
    fn diff(
        &self,
        worktree: &str,
        index: &TemporaryIndex,
        args: &[&str],
    ) -> Result<String, AppError> {
        let options = [
            // A path is a file name, even if it has a `*`.
            "--literal-pathspecs",
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--find-renames",
            "--submodule=short",
        ];
        let mut command = self.command(worktree, &[&options, args].concat());
        let output = checked(command.env("GIT_INDEX_FILE", &index.0))?;
        // The files may not be in UTF-8.
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn run(&self, dir: &str, args: &[&str]) -> Result<(), AppError> {
        checked(&mut self.command(dir, args)).map(drop)
    }

    fn read(&self, dir: &str, args: &[&str]) -> Result<String, AppError> {
        stdout(checked(&mut self.command(dir, args))?)
    }

    fn output(&self, dir: &str, args: &[&str]) -> Result<Output, AppError> {
        output(&mut self.command(dir, args))
    }

    fn command(&self, dir: &str, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .current_dir(dir)
            .env("PATH", &self.search_path)
            .env("GIT_TERMINAL_PROMPT", "0")
            // Reading must not get in the way of the git commands of the agent.
            .env("GIT_OPTIONAL_LOCKS", "0")
            .stdin(Stdio::null());
        for name in REPOSITORY_VARS {
            command.env_remove(name);
        }
        hide_console(&mut command);
        command
    }
}

/// Whether it is a folder outside git. Does not run git, which may not be
/// installed or may refuse a repository for another reason.
pub fn is_plain_folder(folder: &Path) -> bool {
    folder.is_dir() && !folder.ancestors().any(|dir| dir.join(".git").exists())
}

/// Whether it is a folder without git that looks like one project. The folder of
/// the user, or one with other repositories, has much more than that.
pub fn can_start_repository(folder: &Path) -> bool {
    is_plain_folder(folder)
        && !env::home_dir().is_some_and(|home| is_personal(folder, &home))
        && !has_repositories(folder)
}

/// The folder of the user, one above it, or one that the system creates in it.
fn is_personal(folder: &Path, home: &Path) -> bool {
    home.starts_with(folder)
        || folder.strip_prefix(home).is_ok_and(|inside| {
            PERSONAL_FOLDERS
                .iter()
                .any(|name| inside.as_os_str().eq_ignore_ascii_case(name))
        })
}

fn has_repositories(folder: &Path) -> bool {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| entry.path().join(".git").exists())
}

/// Root of the repository that contains `folder`. `None` if there is none, or
/// if it is a worktree or a submodule of another. Does not run git nor read
/// files, since macOS asks the user before an app reads some folders.
pub fn main_repository(folder: &Path) -> Option<&Path> {
    let root = folder.ancestors().find(|dir| dir.join(".git").exists())?;
    // In worktrees and submodules, it is a file.
    root.join(".git").is_dir().then_some(root)
}

/// Deleted when it goes out of scope.
struct TemporaryIndex(PathBuf);

impl Drop for TemporaryIndex {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Git compares the time of the index with the time of each file to know which
/// ones it has to read again.
fn copy_with_time(from: &Path, to: &Path) -> io::Result<()> {
    let modified = fs::metadata(from)?.modified()?;
    fs::copy(from, to)?;
    let copy = File::options().write(true).open(to)?;
    copy.set_modified(modified)
}

fn branch_ref(branch: &str) -> String {
    format!("refs/heads/{branch}")
}

fn output(command: &mut Command) -> Result<Output, AppError> {
    command
        .output()
        .map_err(|error| AppError::Git(error.to_string()))
}

fn checked(command: &mut Command) -> Result<Output, AppError> {
    let output = output(command)?;
    if output.status.success() {
        Ok(output)
    } else {
        Err(AppError::Git(message(&output)))
    }
}

fn unexpected(command: &str) -> AppError {
    AppError::Git(format!("unexpected output from `git {command}`"))
}

fn stdout(output: Output) -> Result<String, AppError> {
    let text =
        String::from_utf8(output.stdout).map_err(|error| AppError::Git(error.to_string()))?;
    Ok(text.trim_end_matches(['\r', '\n']).to_string())
}

fn message(output: &Output) -> String {
    // Some failures, such as "nothing to commit", are only in the regular output.
    let text = if output.stderr.trim_ascii().is_empty() {
        &output.stdout
    } else {
        &output.stderr
    };
    String::from_utf8_lossy(text).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_a_project_from_a_personal_folder() {
        let home = Path::new("/home/ana");
        let personal = |folder: &str| is_personal(Path::new(folder), home);
        for folder in ["/", "/home", "/home/ana", "/home/ana/downloads"] {
            assert!(personal(folder), "{folder}");
        }
        for folder in ["/home/ana/site", "/home/ana/Documents/site", "/srv/site"] {
            assert!(!personal(folder), "{folder}");
        }
    }
}
