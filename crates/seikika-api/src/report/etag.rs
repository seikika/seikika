//! The live report's ETag, worked out before the report is, so that a parent polling an
//! unchanged report gets its 304 without the server copying or serializing any child's
//! publication.
//!
//! The tag hashes what the body is made from rather than the body itself:
//! - the snapshot, its store epoch, the policy and resolved logo bytes;
//! - the viewer, their groups and what they may see of each entity;
//! - the federation status;
//! - each visible source's entry, with its digest standing in for its report;
//! - this read's decisions and their rollup.
//!
//! Decisions depend on the clock, so they are worked out by the minute, and only once for each
//! distinct set of inputs (`ReportPublications::rollup`): a child's report enters through its
//! digest, and a static child through its entity and the snapshot, so a large child is walked
//! when it changes, not on every read (threat model F1).

use super::{
    Audience, Decided, FederationProblem, StaticChild, local_decisions, rebellion_metrics,
    static_children, viewer_of,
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
    let statics = static_children(m, d, Some(audience));
    let local = local_decisions(m, d, Some(audience), publications, now);
    let (decided, sources) =
        publications.with_visible(&viewer_of(Some(audience)), now, |visible| {
            // A source owns its key: a static child of the same key is not published beside it.
            let owned = |key: &str| visible.iter().any(|(entry, _)| entry["key"] == key);
            let nodes =
                statics
                    .iter()
                    .filter(|child| !owned(child.key))
                    .map(|child| (child.report.unwrap_or(&NULL), child.error.is_some()))
                    .chain(visible.iter().map(|(entry, report)| {
                        (report.unwrap_or(&NULL), !entry["error"].is_null())
                    }));
            // The rollup's clock moves by the minute, so reads within one share it. Rounded up,
            // so a decision published seconds ago is not taken for one from the future.
            let minute = now.div_ceil(60) * 60;
            let key = rollup_key(
                published,
                audience.guest,
                &statics,
                local.as_ref(),
                visible,
                minute,
            );
            let rollup = publications.rollup(key, || {
                rebellion_metrics::rollup_nodes(local.as_ref(), nodes, minute)
            });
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
        "admin": audience.reader.admin,
        "readerOf": audience.reader.groups,
        "groups": audience.groups,
        "federation": federation.map(|(status, code, detail)| json!([status.as_u16(), code, detail])),
        "summary": summary,
        "decisions": decided,
        "sources": sources,
    });
    let logo_digest = m
        .portal
        .branding
        .as_ref()
        .and_then(|branding| branding.logo_digest());
    let etag = fingerprint(&components, audience, logo_digest);
    Prepared { decided, etag }
}

fn fingerprint(
    components: &Value,
    audience: &Audience<'_>,
    logo_digest: Option<&[u8; 32]>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(components.to_string().as_bytes());
    if let Some(digest) = logo_digest {
        hasher.update(digest);
    }
    for (id, visibility) in &audience.entities {
        hasher.update(id.as_bytes());
        hasher.update([0, u8::from(visibility.view), u8::from(visibility.details)]);
    }
    format!(
        "\"{}\"",
        hasher
            .finalize()
            .iter()
            .take(16)
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}

/// What a decision rollup is worked out from, without the reports themselves: a source's report
/// is its digest, and a static child's is the snapshot it was derived in.
fn rollup_key(
    published: &Published,
    guest: bool,
    statics: &[StaticChild<'_>],
    local: Option<&Value>,
    visible: &[(Value, Option<&Value>)],
    minute: u64,
) -> String {
    let statics: Vec<_> = statics
        .iter()
        .map(|c| json!([c.id, c.key, c.commit, c.error]))
        .collect();
    let sources: Vec<_> = visible
        .iter()
        .map(|(entry, report)| {
            json!([
                entry["key"],
                entry["digest"],
                report.is_some(),
                entry["error"]
            ])
        })
        .collect();
    // The parent's own decisions say the second they were read, which the rollup doesn't use.
    let local = local.map(|l| {
        let mut l = l.clone();
        if let Some(l) = l.as_object_mut() {
            l.remove("asOf");
        }
        l
    });
    let key = json!([
        minute,
        published.snapshot_id,
        published.epoch,
        guest,
        statics,
        local,
        sources
    ]);
    let digest = Sha256::digest(key.to_string().as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::super::{Audience, LiveRead, live_report};
    use crate::state::{Config, Published};
    use axum::http::{HeaderValue, StatusCode, header};
    use serde_json::{Value, json};
    use std::sync::Arc;

    fn child(version: u64) -> String {
        json!({"portal": "child", "catalog": {}, "scorecards": {}, "scores": {},
            "publication": {"epoch": "e1", "inputVersion": version, "asOf": "2026-01-01T00:00:00Z"}})
        .to_string()
    }

    // Exact end of a rollup minute, including the timestamp of the fixture itself.
    const NOW: u64 = 1_800_000_000;

    async fn read(
        state: &crate::state::AppState,
        etag: Option<&str>,
        summary: bool,
    ) -> (StatusCode, String, Value) {
        read_at(state, etag, summary, NOW).await
    }

    async fn read_at(
        state: &crate::state::AppState,
        etag: Option<&str>,
        summary: bool,
        now: u64,
    ) -> (StatusCode, String, Value) {
        let published = state.snapshot().unwrap();
        let audience = Audience {
            subject: None,
            reader: Default::default(),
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
            LiveRead {
                if_none_match: etag.as_ref(),
                summary,
                now,
            },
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

    /// A child's publication with standard decisions: the parent rolls them up for each viewer.
    fn deciding_child(assignments: usize) -> String {
        let as_of = NOW - 60;
        let rows: Vec<Value> = (0..assignments)
            .map(
                |i| json!({"id": format!("a{i}"), "revision": "r", "issuer": "i", "standard": "s"}),
            )
            .collect();
        json!({"portal": "child", "catalog": {}, "scorecards": {}, "scores": {},
            "publication": {"epoch": "e1", "inputVersion": 1, "asOf": "2026-01-01T00:00:00Z"},
            "rebellion": {"format": "seikika-rebellion/v1", "adopter": "child", "asOf": as_of,
                "assignments": rows}})
        .to_string()
    }

    fn served(child: String) -> (tempfile::TempDir, Arc<crate::state::AppState>) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("child.json"), child).unwrap();
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:operators", "seikika": "0.2"},
            "kinds": [],
            "federation": {"reportSources": {"child": {"title": "Child", "path": "child.json", "public": true}}},
        });
        let manifest = serde_json::from_value(document.clone()).unwrap();
        let state = state_for(manifest, &document, dir.path());
        (dir, state)
    }

    fn state_for(
        manifest: seikika_model::Manifest,
        document: &Value,
        root: &std::path::Path,
    ) -> Arc<crate::state::AppState> {
        let store = Arc::new(seikika_store::SharedMem(Default::default()));
        let config = Config {
            report_root: Some(root.to_owned()),
            ..Default::default()
        };
        let state = crate::app_state(manifest, document, store, None, config);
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
            documents: Default::default(),
            workloads: Default::default(),
            panels: Default::default(),
        })));
        state
    }

    #[tokio::test]
    async fn a_new_logo_at_the_same_path_invalidates_the_etag() {
        let dir = tempfile::tempdir().unwrap();
        let manifest_path = dir.path().join("seikika.json");
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:operators", "seikika": "0.9", "branding": {"logo": "logo.png"}},
            "kinds": [{"name": "Service", "identityFrom": ["native"], "sources": {"default": ["native"]}, "fields": {}}],
        });
        std::fs::write(&manifest_path, document.to_string()).unwrap();
        let load = |pixel: &[u8]| {
            // A 1×1 PNG with either of two RGB pixels in its IDAT chunk.
            let header =
                b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x01\0\0\0\x01\x08\x02\0\0\0\x90wS\xde";
            let end = b"\0\0\0\0IEND\xaeB`\x82";
            std::fs::write(
                dir.path().join("logo.png"),
                [header.as_slice(), pixel, end].concat(),
            )
            .unwrap();
            let source = seikika_model::load::load(&manifest_path).unwrap();
            let (manifest, errors) = seikika_model::validate_source(&source);
            assert!(errors.is_empty(), "{errors:?}");
            state_for(manifest.unwrap(), &source.document, dir.path())
        };
        let first = load(b"\0\0\0\x0cIDATx\x9cc`db\x06\0\0\x0e\0\x07\xd7o\xe4x");
        let (status, tag, report) = read(&first, None, true).await;
        assert_eq!(status, StatusCode::OK);
        assert!(report["branding"].get("color").is_none());
        assert_eq!(
            read(&first, Some(&tag), true).await.0,
            StatusCode::NOT_MODIFIED
        );
        let second = load(b"\0\0\0\x0cIDATx\x9cc`ae\x03\0\0 \0\x10\xbb\xe5\xab\x0c");
        assert_eq!(first.manifest_hash, second.manifest_hash);
        let (status, new_tag, new_report) = read(&second, Some(&tag), true).await;
        assert_eq!(status, StatusCode::OK);
        assert_ne!(tag, new_tag);
        assert_ne!(report["branding"]["logo"], new_report["branding"]["logo"]);
    }

    #[tokio::test]
    async fn the_next_rollup_minute_invalidates_a_conditional_read_once() {
        let (dir, state) = served(deciding_child(3));
        state.report_publications.refresh(true, dir.path()).await;
        let (_, first, before) = read_at(&state, None, false, NOW - 1).await;
        assert_eq!(
            read(&state, Some(&first), false).await.0,
            StatusCode::NOT_MODIFIED
        );
        let (status, next, after) = read_at(&state, Some(&first), false, NOW + 1).await;
        assert_eq!(status, StatusCode::OK);
        assert_ne!(next, first);
        assert_ne!(
            before["rebellionSummary"]["asOf"],
            after["rebellionSummary"]["asOf"]
        );
        assert_eq!(
            read_at(&state, Some(&next), false, NOW + 60).await.0,
            StatusCode::NOT_MODIFIED
        );
    }

    /// Threat model F1: a child controls how large its publication is (up to 16 MiB), and the
    /// parent rolled up the child's decisions again for every read, conditional reads included.
    /// One 14 MB child took the parent's 304s from 0.13 ms to 411 ms. An unchanged federation
    /// must not be walked again.
    #[tokio::test]
    async fn a_conditional_read_does_not_walk_an_unchanged_child_again() {
        use super::super::rebellion_metrics::WALKED;
        let (dir, state) = served(deciding_child(2_000));
        state.report_publications.refresh(true, dir.path()).await;
        let (status, first, report) = read(&state, None, false).await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            report["rebellionSummary"].is_object(),
            "{}",
            report["rebellionSummary"]
        );
        WALKED.with(|walked| walked.set(0));
        for _ in 0..3 {
            let (status, again, _) = read(&state, Some(&first), false).await;
            assert_eq!((status, &again), (StatusCode::NOT_MODIFIED, &first));
        }
        assert_eq!(
            WALKED.with(std::cell::Cell::get),
            0,
            "each conditional read walked the child's decisions again"
        );

        // A new publication is walked once, and its first read is a new report.
        std::fs::write(dir.path().join("child.json"), deciding_child(3)).unwrap();
        state.report_publications.refresh(true, dir.path()).await;
        let (status, ..) = read(&state, Some(&first), false).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(WALKED.with(std::cell::Cell::get), 1);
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
            documents: Default::default(),
            workloads: Default::default(),
            panels: Default::default(),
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

#[cfg(test)]
mod key_tests {
    use super::super::StaticChild;
    use super::rollup_key;
    use crate::state::Published;
    use serde_json::json;

    fn published(epoch: &str) -> Published {
        Published {
            snapshot_id: "1.fixture".into(),
            permission_generation: 0,
            derived: Default::default(),
            input_version: 1,
            recompute: Default::default(),
            published_at: std::time::SystemTime::now(),
            epoch: epoch.into(),
            store: "memory",
            as_of: None,
            decisions: None,
            by_field: Default::default(),
            documents: Default::default(),
            workloads: Default::default(),
            panels: Default::default(),
        }
    }

    fn child<'a>(id: &'a str, key: &'a str) -> StaticChild<'a> {
        StaticChild {
            id,
            key,
            title: key,
            commit: None,
            report: None,
            error: None,
            guest: false,
        }
    }

    /// The parent's own decisions name the second they were read; a rollup does not depend on
    /// it, and a key that did would miss on every read of a portal with its own decisions.
    #[test]
    fn the_key_ignores_when_the_parents_own_decisions_were_read() {
        let p = published("e");
        let at = |as_of: u64| json!({"format": "seikika-rebellion/v1", "asOf": as_of, "assignments": []});
        assert_eq!(
            rollup_key(&p, false, &[], Some(&at(100)), &[], 60),
            rollup_key(&p, false, &[], Some(&at(101)), &[], 60)
        );
    }

    /// Two static children may share a key (a Portal `payments` and a Repository `payments`)
    /// while different viewers see one or the other; and a store reset can reuse a snapshot id.
    #[test]
    fn the_key_names_each_static_child_by_its_entity_and_the_store_by_its_epoch() {
        let p = published("e");
        assert_ne!(
            rollup_key(
                &p,
                false,
                &[child("portal:payments", "payments")],
                None,
                &[],
                60
            ),
            rollup_key(
                &p,
                false,
                &[child("repository:payments", "payments")],
                None,
                &[],
                60
            )
        );
        assert_ne!(
            rollup_key(&published("e1"), false, &[], None, &[], 60),
            rollup_key(&published("e2"), false, &[], None, &[], 60)
        );
    }
}
