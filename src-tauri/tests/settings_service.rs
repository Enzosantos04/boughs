use boughs_lib::{
    domain::settings::{Language, Settings},
    infra::database,
    repositories::settings_repository::SettingsRepository,
    services::settings_service::SettingsService,
};
use tempfile::TempDir;

async fn load(data: &TempDir) -> SettingsService {
    let pool = database::open(&data.path().join("boughs.db"))
        .await
        .unwrap();
    SettingsService::load(SettingsRepository::new(pool))
        .await
        .unwrap()
}

#[tokio::test]
async fn remembers_the_settings() {
    let data = TempDir::new().unwrap();
    let service = load(&data).await;
    assert_eq!(service.current().await, Settings::default());
    let mut settings = Settings {
        language: Language::Portuguese,
        ..Settings::default()
    };
    service.save(settings.clone()).await.unwrap();
    settings.show_usage = false;
    service.save(settings.clone()).await.unwrap();
    assert_eq!(service.current().await, settings);
    assert_eq!(load(&data).await.current().await, settings);
}
