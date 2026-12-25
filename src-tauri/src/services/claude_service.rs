use std::{
    process::Child,
    sync::{Mutex, PoisonError},
};

use tokio::sync::OnceCell;

use crate::{
    error::AppError,
    infra::{
        claude,
        executables::{self, ClaudeExecutable},
    },
    services::blocking,
};

/// The installed Claude Code and the account it uses.
#[derive(Default)]
pub struct ClaudeService {
    executable: OnceCell<ClaudeExecutable>,
    /// Waits for the user to finish in the browser.
    signing_in: Mutex<Option<Child>>,
}

impl ClaudeService {
    /// Fails if it is not installed or is too old.
    pub async fn executable(&self) -> Result<&ClaudeExecutable, AppError> {
        // Only success is cached: after an error, the user can install it and try again.
        self.executable
            .get_or_try_init(|| blocking(executables::find_claude))
            .await
    }

    pub async fn is_signed_in(&self) -> Result<bool, AppError> {
        let executable = self.executable().await?.clone();
        blocking(move || claude::is_signed_in(&executable)).await
    }

    /// Opens the browser. Claude Code does the rest and keeps the token.
    pub async fn sign_in(&self) -> Result<(), AppError> {
        let executable = self.executable().await?.clone();
        // The user may have closed the browser and be trying again.
        self.cancel_sign_in();
        let child = blocking(move || claude::sign_in(&executable)).await?;
        *self.signing_in() = Some(child);
        Ok(())
    }

    pub fn cancel_sign_in(&self) {
        if let Some(mut child) = self.signing_in().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn signing_in(&self) -> std::sync::MutexGuard<'_, Option<Child>> {
        self.signing_in
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
