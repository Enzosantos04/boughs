use std::fs;

use boughs_lib::{
    domain::theme::Theme, error::AppError, infra::database,
    repositories::theme_repository::ThemeRepository, services::theme_service::ThemeService,
};
use serde_json::{Value, json};
use tempfile::TempDir;

async fn load(data: &TempDir) -> ThemeService {
    let pool = database::open(&data.path().join("boughs.db"))
        .await
        .unwrap();
    ThemeService::new(ThemeRepository::new(pool))
}

fn theme(id: &str, name: Value) -> Theme {
    let colors: serde_json::Map<String, Value> = [
        "background",
        "surface",
        "surfaceHover",
        "terminal",
        "border",
        "text",
        "textMuted",
        "line",
        "lineEnded",
        "added",
        "addedBackground",
        "removed",
        "removedBackground",
        "pink",
        "blue",
        "green",
        "purple",
        "orange",
    ]
    .into_iter()
    .map(|name| (name.to_string(), json!("#1b1b1a")))
    .collect();
    serde_json::from_value(json!({
        "id": id,
        "name": name,
        "basedOn": "ice",
        "kind": "dark",
        "lineColors": "single",
        "colors": colors,
    }))
    .unwrap()
}

#[tokio::test]
async fn remembers_the_themes() {
    let data = TempDir::new().unwrap();
    let service = load(&data).await;
    assert_eq!(service.list().await.unwrap(), []);

    let (zebra, mut apple) = (theme("1", json!("Zebra")), theme("2", json!("apple")));
    service.save(zebra.clone()).await.unwrap();
    service.save(apple.clone()).await.unwrap();
    apple.colors.line = "#ffffff".to_string();
    service.save(apple.clone()).await.unwrap();
    assert_eq!(
        load(&data).await.list().await.unwrap(),
        [apple.clone(), zebra.clone()]
    );

    service.delete(&zebra.id).await.unwrap();
    assert_eq!(service.list().await.unwrap(), [apple]);
}

#[tokio::test]
async fn refuses_to_replace_a_built_in_theme() {
    let data = TempDir::new().unwrap();
    let service = load(&data).await;
    let result = service.save(theme("ice", json!("Mine"))).await;
    assert!(matches!(result, Err(AppError::ThemeFile(_))));
    assert_eq!(service.list().await.unwrap(), []);
}

#[tokio::test]
async fn exports_and_imports_a_theme() {
    let data = TempDir::new().unwrap();
    let service = load(&data).await;
    let original = theme("1", json!("Mine"));
    service.save(original.clone()).await.unwrap();

    let file = data.path().join("mine.json");
    service
        .export(original.clone(), file.clone())
        .await
        .unwrap();
    assert!(fs::read_to_string(&file).unwrap().lines().count() > 20);
    let imported = service.import(file).await.unwrap();
    assert_ne!(imported.id, original.id);
    assert_eq!(service.list().await.unwrap().len(), 2);
    let expected = Theme {
        id: imported.id.clone(),
        ..original
    };
    assert_eq!(imported, expected);

    // One that comes with the app has no name of its own.
    let file = data.path().join("Ice.json");
    service
        .export(theme("ice", Value::Null), file.clone())
        .await
        .unwrap();
    let imported = service.import(file).await.unwrap();
    assert_eq!(imported.name.as_deref(), Some("Ice"));
}

#[tokio::test]
async fn refuses_a_file_that_is_not_a_theme() {
    let data = TempDir::new().unwrap();
    let service = load(&data).await;
    let file = data.path().join("file.json");
    for content in ["{}".to_string(), " ".repeat(65 * 1024)] {
        fs::write(&file, content).unwrap();
        let result = service.import(file.clone()).await;
        assert!(matches!(result, Err(AppError::ThemeFile(_))));
    }
    assert!(service.import(data.path().join("gone.json")).await.is_err());
    assert_eq!(service.list().await.unwrap(), []);
}
