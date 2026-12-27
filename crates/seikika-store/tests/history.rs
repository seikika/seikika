//! The history of scorecard results on a disposable PostgreSQL (`scripts/m2-acceptance.sh`).
#![cfg(feature = "postgres")]
use seikika_store::PgStore;
use seikika_store::history::{Select, Standing};

fn standing(entity: &str, level: &str, outcome: &str) -> Standing {
    Standing {
        scorecard: "ready".into(),
        entity: entity.into(),
        level: level.into(),
        owner: "group:pay".into(),
        outcomes: [("runbook".to_owned(), outcome.to_owned())].into(),
    }
}

/// `entity day level`, in the order the store gives.
async fn read(pg: &PgStore, portal: &str, since: &str, select: &Select<'_>) -> Vec<String> {
    let rows = pg.recorded_scores(portal, since, select).await.unwrap();
    let line = |r: seikika_store::history::Recorded| {
        format!("{} {} {}", r.standing.entity, r.day, r.standing.level)
    };
    rows.into_iter().map(line).collect()
}

#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this against disposable PostgreSQL"]
async fn a_result_is_recorded_once_until_it_changes() {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("a disposable Postgres");
    let pg = PgStore::connect(&url).await.unwrap();
    let portal = format!("history-{}", std::process::id());
    let record = async |day: &str, results: &[Standing]| {
        pg.record_scores(&portal, day, results).await.unwrap()
    };
    let bronze = [
        standing("service:a", "bronze", "fail"),
        standing("service:b", "none", "fail"),
    ];
    assert_eq!(record("2026-01-01", &bronze).await, 2);
    assert_eq!(record("2026-01-01", &bronze).await, 0, "a second instance");
    assert_eq!(record("2026-01-05", &bronze).await, 0, "it still holds");

    let silver = [standing("service:a", "silver", "pass")];
    assert_eq!(record("2026-01-09", &bronze[..1]).await, 0);
    assert_eq!(record("2026-01-09", &silver).await, 1);
    // A source that flaps leaves the last result of the day.
    record("2026-01-10", &bronze[..1]).await;
    record("2026-01-10", &silver).await;
    let gold = [standing("service:a", "gold", "pass")];
    assert_eq!(record("2026-01-20", &gold).await, 1);

    let all = Select::default();
    assert_eq!(
        read(&pg, &portal, "2026-01-09", &all).await,
        [
            "service:a 2026-01-09 silver",
            "service:a 2026-01-10 silver",
            "service:a 2026-01-20 gold",
            "service:b 2026-01-01 none",
        ],
        "what holds on the first day, and what follows"
    );
    let one = Select {
        entity: Some("service:b"),
        ..Select::default()
    };
    assert_eq!(read(&pg, &portal, "2026-01-01", &one).await.len(), 1);
    let other = ["other".to_owned()];
    let other = Select {
        scorecards: &other,
        entity: None,
    };
    assert_eq!(read(&pg, &portal, "2026-01-01", &other).await.len(), 0);

    // Later, `service:b` has left the catalog.
    let (cards, entities) = (["ready".to_owned()], ["service:a".to_owned()]);
    pg.expire_scores(&portal, "2026-01-15", &cards, &entities)
        .await
        .unwrap();
    assert_eq!(
        read(&pg, &portal, "2026-01-15", &all).await,
        ["service:a 2026-01-10 silver", "service:a 2026-01-20 gold"]
    );
    pg.expire_scores(&portal, "9999-01-01", &[], &[])
        .await
        .unwrap();
    assert_eq!(read(&pg, &portal, "2026-01-01", &all).await.len(), 0);
}
