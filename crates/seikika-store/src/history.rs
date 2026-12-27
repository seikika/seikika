//! What each entity scored, by day (docs/design/dashboards.md §5), in Postgres.
//!
//! A row says from which day a result holds. A result that stays is one row, and a day has one row
//! at most, so a source that flaps cannot fill the table.

use crate::pg::err;
use crate::{PgStore, StoreError};
use sqlx::Row;
use std::collections::BTreeMap;

/// Rows sent to the database at a time.
const BATCH: usize = 2000;

/// One entity's result on one scorecard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    pub scorecard: String,
    pub entity: String,
    pub level: String,
    /// Who owned the entity then; empty when nobody did.
    pub owner: String,
    /// rule → outcome.
    pub outcomes: BTreeMap<String, String>,
}

/// A result and the day it holds from, as `YYYY-MM-DD` in UTC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub day: String,
    pub standing: Standing,
}

/// Which results to read.
#[derive(Debug, Clone, Default)]
pub struct Select<'a> {
    /// These scorecards; every one when empty.
    pub scorecards: &'a [String],
    pub entity: Option<&'a str>,
}

impl PgStore {
    /// Record results as of `day`. One that equals what holds on that day already writes nothing, so
    /// every instance may record the same.
    ///
    /// # Errors
    ///
    /// When the database cannot be asked. The batches before the failure are kept.
    pub async fn record_scores(
        &self,
        portal: &str,
        day: &str,
        results: &[Standing],
    ) -> Result<u64, StoreError> {
        let mut written = 0;
        for batch in results.chunks(BATCH) {
            let column = |of: fn(&Standing) -> &str| -> Vec<String> {
                batch.iter().map(|r| of(r).to_owned()).collect()
            };
            let outcomes: Result<Vec<String>, _> = batch
                .iter()
                .map(|r| serde_json::to_string(&r.outcomes))
                .collect();
            let outcomes = outcomes.map_err(|e| StoreError::Io(e.to_string()))?;
            written += sqlx::query(
                "INSERT INTO seikika.score_history AS h
                     (portal, scorecard, entity, day, level, owner, outcomes)
                 SELECT $1, v.scorecard, v.entity, $2::text::date, v.level, v.owner,
                        v.outcomes::jsonb
                 FROM unnest($3::text[], $4::text[], $5::text[], $6::text[], $7::text[])
                      AS v (scorecard, entity, level, owner, outcomes)
                 LEFT JOIN LATERAL (
                     SELECT p.level, p.owner, p.outcomes FROM seikika.score_history p
                     WHERE p.portal = $1 AND p.scorecard = v.scorecard AND p.entity = v.entity
                       AND p.day <= $2::text::date
                     ORDER BY p.day DESC LIMIT 1) held ON true
                 WHERE (held.level, held.owner, held.outcomes)
                       IS DISTINCT FROM (v.level, v.owner, v.outcomes::jsonb)
                 ON CONFLICT (portal, scorecard, entity, day) DO UPDATE SET
                     level = EXCLUDED.level, owner = EXCLUDED.owner, outcomes = EXCLUDED.outcomes",
            )
            .bind(portal)
            .bind(day)
            .bind(column(|r| &r.scorecard))
            .bind(column(|r| &r.entity))
            .bind(column(|r| &r.level))
            .bind(column(|r| &r.owner))
            .bind(outcomes)
            .execute(&self.pool)
            .await
            .map_err(err)?
            .rows_affected();
        }
        Ok(written)
    }

    /// The results that hold on `since` or later, by scorecard, entity and day: for each entity the
    /// row that holds on `since`, and every one after it.
    pub async fn recorded_scores(
        &self,
        portal: &str,
        since: &str,
        select: &Select<'_>,
    ) -> Result<Vec<Recorded>, StoreError> {
        let rows = sqlx::query(
            "WITH chosen AS (
                 SELECT scorecard, entity, day, level, owner, outcomes FROM seikika.score_history
                 WHERE portal = $1 AND (cardinality($3::text[]) = 0 OR scorecard = ANY($3))
                   AND ($4::text IS NULL OR entity = $4))
             SELECT scorecard, entity, day::text, level, owner, outcomes FROM (
                 (SELECT DISTINCT ON (scorecard, entity) * FROM chosen WHERE day <= $2::text::date
                  ORDER BY scorecard, entity, day DESC)
                 UNION ALL
                 SELECT * FROM chosen WHERE day > $2::text::date) held
             ORDER BY scorecard, entity, held.day",
        )
        .bind(portal)
        .bind(since)
        .bind(select.scorecards)
        .bind(select.entity)
        .fetch_all(&self.pool)
        .await
        .map_err(err)?;
        rows.into_iter()
            .map(|r| {
                let outcomes = serde_json::from_value(r.get(5))
                    .map_err(|e| StoreError::Io(format!("score history: {e}")))?;
                Ok(Recorded {
                    day: r.get(2),
                    standing: Standing {
                        scorecard: r.get(0),
                        entity: r.get(1),
                        level: r.get(3),
                        owner: r.get(4),
                        outcomes,
                    },
                })
            })
            .collect()
    }

    /// Drop what ended before `day`, and what entities or scorecards that are gone had before it. The
    /// result that holds on `day` stays, whenever it began. `scorecards` and `entities` are those that
    /// exist.
    pub async fn expire_scores(
        &self,
        portal: &str,
        day: &str,
        scorecards: &[String],
        entities: &[String],
    ) -> Result<u64, StoreError> {
        sqlx::query(
            "DELETE FROM seikika.score_history h
             WHERE h.portal = $1 AND h.day < $2::text::date AND (
                 NOT (h.scorecard = ANY($3) AND h.entity = ANY($4))
                 OR EXISTS (
                     SELECT 1 FROM seikika.score_history later
                     WHERE later.portal = h.portal AND later.scorecard = h.scorecard
                       AND later.entity = h.entity AND later.day > h.day
                       AND later.day <= $2::text::date))",
        )
        .bind(portal)
        .bind(day)
        .bind(scorecards)
        .bind(entities)
        .execute(&self.pool)
        .await
        .map(|r| r.rows_affected())
        .map_err(err)
    }
}
