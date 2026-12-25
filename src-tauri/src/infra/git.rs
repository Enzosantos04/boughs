//! Runs the installed `git`. Every function here blocks.

use std::{
    ffi::OsString,
    path::PathBuf,
    process::{Command, Output, Stdio},
};

use crate::{
    domain::worktree::Worktree,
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

    /// Creates the branch and the folder, including missing parents.
    pub fn add_worktree(&self, repo: &str, worktree: &Worktree) -> Result<(), AppError> {
        let base = format!("refs/heads/{}", worktree.base_branch);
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

    /// Deletes the folder even if it has changes.
    pub fn remove_worktree(&self, repo: &str, worktree: &Worktree) -> Result<(), AppError> {
        self.run(repo, &["worktree", "remove", "--force", &worktree.path])
    }

    /// Git refuses if the branch has commits that are not merged.
    pub fn delete_merged_branch(&self, repo: &str, branch: &str) -> Result<(), AppError> {
        self.run(repo, &["branch", "--quiet", "-d", branch])
    }

    fn run(&self, dir: &str, args: &[&str]) -> Result<(), AppError> {
        let output = self.output(dir, args)?;
        if output.status.success() {
            Ok(())
        } else {
            Err(AppError::Git(message(&output)))
        }
    }

    fn output(&self, dir: &str, args: &[&str]) -> Result<Output, AppError> {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .current_dir(dir)
            .env("PATH", &self.search_path)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null());
        for name in REPOSITORY_VARS {
            command.env_remove(name);
        }
        hide_console(&mut command);
        command
            .output()
            .map_err(|error| AppError::Git(error.to_string()))
    }
}

fn stdout(output: Output) -> Result<String, AppError> {
    let text =
        String::from_utf8(output.stdout).map_err(|error| AppError::Git(error.to_string()))?;
    Ok(text.trim_end_matches(['\r', '\n']).to_string())
}

fn message(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_string()
}
