//! The live report's ETag, worked out before the report is, so that a parent polling an
//! unchanged report gets its 304 without the server copying or serializing any child's
//! publication.
//!
//! The tag hashes what the body is made from rather than the body itself:
//! - the snapshot, its store epoch and the policy;
//! - the viewer, their groups and what they may see of each entity;
//! - the federation status;
//! - each visible source's entry, with its digest standing in for its report;
//! - this read's decisions and their rollup.
//!
//! Decisions are worked out in full, from child reports borrowed in place, because they depend
//! on the clock. A child's report enters only through its digest, and a static child through the
//! snapshot and the viewer's access.

use super::{
    Audience, Decided, FederationProblem, children, local_decisions, rebellion_metrics, viewer_of,
};
use crate::access::Caller;
use crate::state::{AppState, Published};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Bump when the report's shape changes in a way the components below do not capture.
const FORMAT: u64 = 2;

static NULL: Value = Value::Null;

/// What a live read works out before deciding between 304 and a body.
pub(super) struct Prepared {
    /// The children this portal publishes from its own entities, for this viewer.
    pub statics: Vec<Value>,
    pub decided: Decided,
    pub etag: String,
}

/// Work out the decisions and the ETag of the report this viewer would get at `now`.
pub(super) fn prepare(
    state: &AppState,
    published: &Published,
    audience: &Audience<'_>,
    caller: Option<&Caller>,
    federation: Option<&FederationProblem>,
    summary: bool,
    now: u64,
) -> Prepared {
    let (m, d) = (&*state.manifest, &*published.derived);
    let publications = &state.report_publications;
    let statics = children(m, d, Some(audience));
    let local = local_decisions(m, d, Some(audience), publications, now);
    let (decided, sources) =
        publications.with_visible(&viewer_of(Some(audience)), now, |visible| {
            // A source owns its key: a static child of the same key is not published beside it.
            let owned = |key: &Value| visible.iter().any(|(entry, _)| entry["key"] == *key);
            let nodes =
                statics
                    .iter()
                    .filter(|child| !owned(&child["key"]))
                    .map(rebellion_metrics::node)
                    .chain(visible.iter().map(|(entry, report)| {
                        (report.unwrap_or(&NULL), !entry["error"].is_null())
                    }));
            let rollup = rebellion_metrics::rollup_nodes(local.as_ref(), nodes, now);
            let sources: Vec<Value> = visible.iter().map(|(entry, _)| entry.clone()).collect();
            ((local, rollup), sources)
        });
    let components = json!({
        "format": FORMAT,
        "snapshot": published.snapshot_id,
        "permissionGeneration": published.permission_generation,
        "epoch": published.epoch,
        "store": published.store,
        "asOf": published.as_of,
        "policy": state.manifest_hash,
        "viewer": caller.map(|c| &c.user),
        "guest": audience.guest,
        "subject": audience.subject,
        "admin": audience.admin,
        "groups": audience.groups,
        "federation": federation.map(|(status, code, detail)| json!([status.as_u16(), code, detail])),
        "summary": summary,
        "decisions": decided,
        "sources": sources,
    });
    let mut hasher = Sha256::new();
    hasher.update(components.to_string().as_bytes());
    for (id, visibility) in &audience.entities {
        hasher.update(id.as_bytes());
        hasher.update([0, u8::from(visibility.view), u8::from(visibility.details)]);
    }
    let etag = format!(
        "\"{}\"",
        hasher
            .finalize()
            .iter()
            .take(16)
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    Prepared {
        statics,
        decided,
        etag,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Audience, live_report};
    use crate::state::{Config, Published};
    use axum::http::{HeaderValue, StatusCode, header};
    use serde_json::{Value, json};
    use std::sync::Arc;

    fn child(version: u64) -> String {
        json!({"portal": "child", "catalog": {}, "scorecards": {}, "scores": {},
            "publication": {"epoch": "e1", "inputVersion": version, "asOf": "2026-01-01T00:00:00Z"}})
        .to_string()
    }

    async fn read(
        state: &crate::state::AppState,
        etag: Option<&str>,
        summary: bool,
    ) -> (StatusCode, String, Value) {
        let published = state.snapshot().unwrap();
        let audience = Audience {
            subject: None,
            admin: false,
            guest: true,
            groups: Default::default(),
            entities: Default::default(),
        };
        let etag = etag.map(|e| HeaderValue::from_str(e).unwrap());
        let response = live_report(
            state,
            &published,
            &audience,
            None,
            None,
            etag.as_ref(),
            summary,
        );
        let status = response.status();
        let tag = response.headers()[header::ETAG]
            .to_str()
            .unwrap()
            .to_owned();
        let body = axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap();
        let report = serde_json::from_slice(&body).unwrap_or(Value::Null);
        (status, tag, report)
    }

    #[tokio::test]
    async fn the_etag_follows_a_child_publication_and_a_summary_leaves_its_report_out() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("child.json"), child(1)).unwrap();
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:operators", "seikika": "0.2"},
            "kinds": [],
            "federation": {"reportSources": {"child": {"title": "Child", "path": "child.json", "public": true}}},
        });
        let manifest = serde_json::from_value(document.clone()).unwrap();
        let store = Arc::new(seikika_store::SharedMem(Default::default()));
        let config = Config {
            report_root: Some(dir.path().to_owned()),
            ..Default::default()
        };
        let state = crate::app_state(manifest, &document, store, None, config);
        state.current.send_replace(Some(Arc::new(Published {
            snapshot_id: "1.fixture".into(),
            permission_generation: 0,
            derived: Default::default(),
            input_version: 1,
            recompute: Default::default(),
            published_at: std::time::SystemTime::now(),
            epoch: "e".into(),
            store: "memory",
            as_of: None,
            decisions: None,
            by_field: Default::default(),
        })));
        let (status, first, report) = read(&state, None, false).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            report["children"][0]["report"]["publication"]["inputVersion"],
            1
        );
        let (status, again, report) = read(&state, Some(&first), false).await;
        assert_eq!(
            (status, &again, report),
            (StatusCode::NOT_MODIFIED, &first, Value::Null)
        );

        std::fs::write(dir.path().join("child.json"), child(2)).unwrap();
        state.report_publications.refresh(true, dir.path()).await;
        let (status, second, report) = read(&state, Some(&first), false).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "a new child publication is a new report"
        );
        assert_ne!(second, first);
        assert_eq!(
            report["children"][0]["report"]["publication"]["inputVersion"],
            2
        );

        let (status, summarized, report) = read(&state, Some(&second), true).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "a summary is another representation"
        );
        assert_ne!(summarized, second);
        let entry = &report["children"][0];
        assert!(entry.get("report").is_none(), "{entry}");
        assert_eq!(entry["summary"]["publication"]["inputVersion"], 2);
        assert!(entry["digest"].is_string());
        assert_eq!(report["publication"]["asOf"], "2026-01-01T00:00:00Z");
        let (status, ..) = read(&state, Some(&summarized), true).await;
        assert_eq!(status, StatusCode::NOT_MODIFIED);
    }
}
