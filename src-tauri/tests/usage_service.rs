use boughs_lib::{
    domain::{session::SessionId, usage::UsageWindow},
    infra::database,
    repositories::usage_repository::UsageRepository,
    services::usage_service::UsageService,
};
use chrono::{Duration, Utc};
use tempfile::TempDir;

async fn open(data: &TempDir) -> UsageService {
    let pool = database::open(&data.path().join("boughs.db"))
        .await
        .unwrap();
    UsageService::new(UsageRepository::new(pool))
}

fn window(minutes: u32, used_percent: f64, hours_left: i64) -> UsageWindow {
    UsageWindow {
        minutes,
        used_percent,
        resets_at: Utc::now() + Duration::hours(hours_left),
    }
}

async fn percents(service: &UsageService) -> Vec<(u32, f64)> {
    let usage = service.claude().await.unwrap();
    let fields = |window: UsageWindow| (window.minutes, window.used_percent);
    usage
        .into_iter()
        .map(|usage| fields(usage.window))
        .collect()
}

#[tokio::test]
async fn an_idle_session_does_not_bring_back_old_usage() {
    let data = TempDir::new().unwrap();
    let service = open(&data).await;
    let (idle, active) = (SessionId::generate(), SessionId::generate());
    let old = window(300, 10.0, 2);
    let week = window(10_080, 4.0, 90);
    let mut changes = service.changes();
    changes.mark_unchanged();

    service.record(idle, vec![week, old]).await.unwrap();
    assert!(changes.has_changed().unwrap());
    assert_eq!(percents(&service).await, [(300, 10.0), (10_080, 4.0)]);
    let new = UsageWindow {
        used_percent: 25.0,
        ..old
    };
    service.record(active, vec![new]).await.unwrap();

    // Claude Code runs the status line again even when nothing happened.
    changes.mark_unchanged();
    service.record(idle, vec![old, week]).await.unwrap();
    assert!(!changes.has_changed().unwrap());
    assert_eq!(percents(&service).await, [(300, 25.0), (10_080, 4.0)]);

    // A new response in that session counts, even with a lower number.
    let reset = window(300, 1.0, 5);
    service.record(idle, vec![reset]).await.unwrap();
    assert_eq!(percents(&service).await, [(300, 1.0), (10_080, 4.0)]);
}

#[tokio::test]
async fn remembers_the_usage_until_it_resets() {
    let data = TempDir::new().unwrap();
    let windows = vec![window(300, 90.0, -1), window(10_080, 12.0, 50)];
    let session = SessionId::generate();
    open(&data).await.record(session, windows).await.unwrap();
    assert_eq!(percents(&open(&data).await).await, [(10_080, 12.0)]);
}
