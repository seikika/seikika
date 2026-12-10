//! Explain one subject's membership independently of its rule outcomes.

use super::{AppState, Caller, Published, problem};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use seikika_model::manifest::Scorecard;
use serde_json::json;

pub(super) async fn explain(
    state: &AppState,
    snapshot: &Published,
    caller: &Caller,
    card: &Scorecard,
    id: &str,
) -> Response {
    let visibility = match state.visibility(caller, &[id]).await {
        Ok(result) => result[0],
        Err(error) => return error,
    };
    let Some(entity) = snapshot
        .derived
        .entities
        .get(id)
        .filter(|_| visibility.view)
    else {
        return problem(StatusCode::NOT_FOUND, "not-found", "no such entity");
    };
    let matches = state
        .manifest
        .kinds
        .iter()
        .any(|k| k.name == entity.kind && card.targets_kind(k));
    let score = snapshot
        .derived
        .scores
        .get(&card.name)
        .and_then(|rows| rows.get(id));
    let (status, reason) = if !matches {
        ("excluded", "kind is outside the scorecard target")
    } else if !visibility.allows_facet(
        caller.admin,
        Some(crate::access::score_facet(card, "summary")),
    ) {
        ("restricted", "scorecard scope is restricted")
    } else {
        match score {
            None => ("unknown", "no evaluation for this subject in this snapshot"),
            Some(score) if score.level == "skipped" => ("excluded", "appliesTo evaluated to false"),
            Some(score) if score.scope_unknown => ("unknown", "appliesTo could not be evaluated"),
            Some(_) if card.applies_to.is_some() => {
                ("eligible", "subject matches the target and appliesTo")
            }
            Some(_) => ("eligible", "subject matches the scorecard target"),
        }
    };
    let mut result = crate::report::with_scorecard_target(
        &state.manifest,
        card,
        json!({
            "snapshot":snapshot.snapshot_id, "scorecard":card.name, "kind":card.kind, "entity":id,
            "subjectKind":entity.kind, "eligibility":status, "reason":reason, "appliesTo":card.applies_to,
        }),
    );
    if matches
        && let Some(score) = state
            .shape_scores(snapshot, caller, id, visibility)
            .remove(&card.name)
    {
        result["score"] = score;
    }
    Json(result).into_response()
}
