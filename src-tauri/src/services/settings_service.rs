use tokio::sync::RwLock;

use crate::{
    domain::settings::Settings, error::AppError,
    repositories::settings_repository::SettingsRepository,
};

pub struct SettingsService {
    repository: SettingsRepository,
    current: RwLock<Settings>,
}

impl SettingsService {
    pub async fn load(repository: SettingsRepository) -> Result<Self, AppError> {
        let current = RwLock::new(repository.find().await?.unwrap_or_default());
        Ok(Self {
            repository,
            current,
        })
    }

    pub async fn current(&self) -> Settings {
        self.current.read().await.clone()
    }

    pub async fn save(&self, settings: Settings) -> Result<(), AppError> {
        // Held during the write, so that the last change is also the last one saved.
        let mut current = self.current.write().await;
        self.repository.save(&settings).await?;
        *current = settings;
        Ok(())
    }
}
