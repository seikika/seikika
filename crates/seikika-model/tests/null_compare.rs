//! `cel.null-compare` (issue #434): a rule or computed field that compares an `entity` field with
//! `null` is unknown on an entity without the field, so the rule scores unknown rather than fail.
//! `seikika validate` warns and suggests `has()`, without failing.

use std::path::PathBuf;

/// A portal whose `Service` scorecard has one rule per `check`, and a computed field `label`.
fn portal(name: &str, checks: &[&str], computed: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "seikika-null-compare-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let rules: String = checks
        .iter()
        .enumerate()
        .map(|(i, c)| format!("      - {{name: r{i}, level: ok, check: {c:?}}}\n"))
        .collect();
    std::fs::write(
        dir.join("seikika.yaml"),
        format!(
            "apiVersion: seikika.com/v1alpha1\n\
             portal: {{name: p, owner: group:a, seikika: '0.1'}}\n\
             kinds:\n  - name: Service\n    identityFrom: [native]\n    sources: {{default: [native]}}\n    fields:\n      system: {{type: string}}\n      x: {{type: string}}\n      label: {{type: string, computed: {computed:?}}}\n\
             scorecards:\n  - name: card\n    kind: Service\n    owner: group:a\n    levels: [ok]\n    rules:\n{rules}"
        ),
    )
    .unwrap();
    dir
}

/// `(code, path, field)` for each warning, the field read from the message.
fn warnings(dir: &std::path::Path) -> Vec<(&'static str, String, String)> {
    let report = seikika_model::validate_portal(dir).unwrap();
    assert!(report.errors.is_empty(), "{:#?}", report.errors);
    report
        .warnings
        .into_iter()
        .map(|w| {
            let field = w
                .message
                .strip_prefix("compares entity.")
                .and_then(|m| m.split_once(' '))
                .map(|(f, _)| f.to_owned())
                .unwrap_or_default();
            (w.code, w.path, field)
        })
        .collect()
}

fn warning(path: &str, field: &str) -> (&'static str, String, String) {
    ("cel.null-compare", path.to_owned(), field.to_owned())
}

#[test]
fn not_null_warns() {
    let dir = portal("ne", &["entity.system != null"], "entity.x");
    assert_eq!(
        warnings(&dir),
        [warning("/scorecards/0/rules/0/check", "system")]
    );
}

#[test]
fn equals_null_warns() {
    let dir = portal("eq", &["entity.system == null"], "entity.x");
    assert_eq!(
        warnings(&dir),
        [warning("/scorecards/0/rules/0/check", "system")]
    );
}

#[test]
fn null_on_the_left_warns() {
    let dir = portal("left", &["null != entity.x"], "entity.x");
    assert_eq!(
        warnings(&dir),
        [warning("/scorecards/0/rules/0/check", "x")]
    );
}

#[test]
fn has_and_other_comparisons_do_not_warn() {
    let dir = portal(
        "quiet",
        &[
            "has(entity.x)",
            "entity.x != ''",
            "has(entity.system) && entity.system != null",
        ],
        "entity.x",
    );
    assert_eq!(warnings(&dir), []);
}

#[test]
fn a_computed_field_warns() {
    let dir = portal(
        "computed",
        &["has(entity.x)"],
        "entity.system == null ? 'none' : entity.system",
    );
    assert_eq!(
        warnings(&dir),
        [warning("/kinds/0/fields/label/computed", "system")]
    );
}

#[test]
fn the_message_suggests_has() {
    let dir = portal("message", &["entity.system != null"], "entity.x");
    let report = seikika_model::validate_portal(&dir).unwrap();
    let message = &report.warnings[0].message;
    assert!(
        message.contains("unknown rather than fail") && message.contains("has(entity.system)"),
        "{message}"
    );
}
