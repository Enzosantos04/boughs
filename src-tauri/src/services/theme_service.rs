use std::{fs, path::PathBuf};

use crate::{
    domain::theme::Theme, error::AppError, infra::disk,
    repositories::theme_repository::ThemeRepository, services::blocking,
};

/// In bytes. A theme takes less than 1 KB.
const MAX_FILE: u64 = 64 * 1024;

/// The themes the user made.
pub struct ThemeService {
    repository: ThemeRepository,
}

impl ThemeService {
    pub fn new(repository: ThemeRepository) -> Self {
        Self { repository }
    }

    /// By name.
    pub async fn list(&self) -> Result<Vec<Theme>, AppError> {
        let mut themes = self.repository.list().await?;
        themes.sort_by_cached_key(|theme| theme.name.as_ref().map(|name| name.to_lowercase()));
        Ok(themes)
    }

    /// Creates it, or replaces the one with the same ID.
    pub async fn save(&self, theme: Theme) -> Result<(), AppError> {
        let theme = theme.checked().map_err(AppError::ThemeFile)?;
        self.repository.save(&theme).await
    }

    pub async fn delete(&self, id: &str) -> Result<(), AppError> {
        self.repository.delete(id).await
    }

    /// Also for the ones that come with the app.
    pub async fn export(&self, theme: Theme, path: PathBuf) -> Result<(), AppError> {
        blocking(move || {
            let mut content = serde_json::to_string_pretty(&theme)
                .map_err(|error| AppError::ThemeFile(error.to_string()))?;
            content.push('\n');
            fs::write(path, content).map_err(|error| AppError::ThemeFile(error.to_string()))
        })
        .await
    }

    /// Saves the theme of the file with a new ID and returns it.
    pub async fn import(&self, path: PathBuf) -> Result<Theme, AppError> {
        let theme = blocking(move || {
            let content = disk::read_text(&path, MAX_FILE)
                .map_err(|error| AppError::ThemeFile(error.to_string()))?;
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            Theme::from_file(&content, &name).map_err(AppError::ThemeFile)
        })
        .await?;
        self.repository.save(&theme).await?;
        Ok(theme)
    }
}
