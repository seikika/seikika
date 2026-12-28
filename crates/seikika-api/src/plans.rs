//! What a changed manifest would do to the data that this portal holds (docs/v1-spec.md §6.4).
//!
//! The candidate comes from outside and the data stays here: only the difference leaves. That
//! difference is not reduced to what a reader may see (D16), so only administrators may ask.

use crate::AppState;
use crate::routes::problem;
use axum::extract::{DefaultBodyLimit, FromRequest, Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use seikika_derive::{DerivedState, FullRecompute};
use seikika_model::Manifest;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

/// Enough for a manifest with many packages.
const MAX_BODY: usize = 8 << 20;
/// How many errors of an invalid candidate the answer names.
const SHOWN: usize = 20;

/// A candidate manifest, with its includes resolved.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Candidate {
    manifest: Value,
    /// The positions of waivers that no longer hold. That depends on files, which stay behind.
    #[serde(default)]
    lapsed_waivers: Vec<usize>,
}

pub(crate) fn routes() -> axum::Router<Arc<AppState>> {
    axum::Router::new().route(
        "/v1/plans",
        post(create).layer(DefaultBodyLimit::max(MAX_BODY)),
    )
}

fn parse(candidate: &Candidate) -> Result<Manifest, String> {
    let (manifest, errors) = seikika_model::validate_manifest(&candidate.manifest, "seikika.yaml");
    let Some(mut manifest) = manifest.filter(|_| errors.is_empty()) else {
        let shown: Vec<String> = errors.iter().take(SHOWN).map(ToString::to_string).collect();
        return Err(format!(
            "this portal ({}) finds {} error(s) in the manifest: {}",
            crate::connectors::SEIKIKA_VERSION,
            errors.len(),
            shown.join("; ")
        ));
    };
    for at in &candidate.lapsed_waivers {
        let waiver = manifest.waivers.get_mut(*at);
        waiver.ok_or("lapsed_waivers names no waiver")?.lapsed = Some("no longer holds".into());
    }
    Ok(manifest)
}

/// `POST /v1/plans` — compare the running manifest with a candidate over the stored records
/// (administrators). Nothing is stored or published.
async fn create(State(s): State<Arc<AppState>>, request: Request) -> Response {
    // Before the body is read, which only an administrator may make the portal do.
    let caller = match s.caller(request.headers()).await {
        Ok(c) if c.reader.admin => c,
        Ok(c) => {
            let detail = format!("{} is not a portal admin", c.user);
            return problem(StatusCode::FORBIDDEN, "forbidden", detail);
        }
        Err(r) => return r,
    };
    let candidate = match axum::Json::<Candidate>::from_request(request, &s).await {
        Ok(axum::Json(candidate)) => candidate,
        Err(e) => return problem(e.status(), "invalid-request", e.body_text()),
    };
    // Each plan holds the catalog in memory twice more, so there is one at a time.
    let Ok(place) = s.planning.clone().try_lock_owned() else {
        let detail = "another plan is being computed; try again when it is done";
        return problem(StatusCode::TOO_MANY_REQUESTS, "plan-running", detail);
    };
    let Some((inputs, _)) = s.read_inputs().await else {
        let detail = "the portal's records cannot be read now";
        return problem(StatusCode::SERVICE_UNAVAILABLE, "store-unavailable", detail);
    };
    tracing::info!(by = %caller.user, version = inputs.version, "planning a changed manifest");
    let running = s.manifest.clone();
    let planned = tokio::task::spawn_blocking(move || {
        // Kept until the work ends, also when the caller has left.
        let _place = place;
        let candidate = parse(&candidate)?;
        let before = FullRecompute.recompute(&running, &inputs);
        let after = FullRecompute.recompute(&candidate, &inputs);
        let diff = seikika_derive::plan::diff(&running, &before, &candidate, &after);
        Ok::<_, String>(json!({"input_version": inputs.version, "plan": diff}))
    });
    match planned.await {
        Ok(Ok(plan)) => axum::Json(plan).into_response(),
        Ok(Err(why)) => problem(StatusCode::UNPROCESSABLE_ENTITY, "invalid-manifest", why),
        Err(error) => {
            tracing::error!(%error, "a plan failed");
            let detail = "the plan failed; the portal's log says why";
            problem(StatusCode::INTERNAL_SERVER_ERROR, "plan-failed", detail)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower::ServiceExt;

    #[tokio::test]
    async fn a_second_plan_is_told_to_wait() {
        let portal = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/reference-portal"
        );
        let document = seikika_model::load::load(portal.as_ref()).unwrap().document;
        let state = crate::app_state(
            seikika_model::validate_manifest(&document, "seikika.yaml")
                .0
                .unwrap(),
            &document,
            Arc::new(seikika_store::SharedMem(Default::default())),
            None,
            Default::default(),
        );
        let publisher = tokio::spawn(state.clone().run_snapshot_loop());
        let ask = async |body: Value| {
            let request = axum::http::Request::post("/v1/plans")
                .header("x-seikika-user", "dave")
                .header("content-type", "application/json")
                .body(axum::body::Body::from(body.to_string()))
                .unwrap();
            let router = crate::routes::router(state.clone());
            router.oneshot(request).await.unwrap().status().as_u16()
        };
        let body = json!({"manifest": document});
        let first = state.planning.clone().try_lock_owned().unwrap();
        assert_eq!(ask(body.clone()).await, 429);
        drop(first);
        assert_eq!(ask(body).await, 200);
        let unknown_waiver = json!({"manifest": document, "lapsed_waivers": [0]});
        assert_eq!(ask(unknown_waiver).await, 422);
        // A refused plan gives its place back.
        assert_eq!(ask(json!({"manifest": document})).await, 200);
        publisher.abort();
    }
}
