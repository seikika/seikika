//! Organization scenarios, full stack (docs/design/enterprise-federation.md §5). Each case writes a
//! scenario's tree out as a checkout (component portals, package directories, GitLab-style record
//! fixtures) and runs the real `seikika validate --tree` and `seikika report --tree --fixtures`.
//! Every portal's scores and the root's vocabulary findings must equal what the in-memory harness
//! computed. The harness is fast to iterate on; this keeps it honest.

use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

fn scenario(name: &str) -> (seikika_org::scenario::Scenario, Value) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/enterprise-federation/orgs")
        .join(format!("{name}.yaml"));
    let text = std::fs::read_to_string(path).unwrap();
    let s = seikika_org::scenario::Scenario::parse(&text).unwrap();
    let result = seikika_org::evaluate(&s);
    (s, result)
}

fn write(
    dir: &Path,
    s: &seikika_org::scenario::Scenario,
    root: &str,
) -> Vec<seikika_org::export::Placed> {
    let (files, placed) = seikika_org::export::files(s, root).unwrap();
    for (rel, contents) in files {
        let target = dir.join(rel);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, contents).unwrap();
    }
    placed
}

fn seikika(args: &[&str]) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_seikika"))
        .args(args)
        .output()
        .unwrap();
    (
        o.status.success(),
        String::from_utf8_lossy(&o.stdout).into_owned(),
    )
}

/// `{scorecard: {entity: level}}` from a publication's `scores`.
fn levels(scores: &Value) -> Value {
    let mut out = serde_json::Map::new();
    for (card, by) in scores.as_object().into_iter().flatten() {
        let m: serde_json::Map<String, Value> = by
            .as_object()
            .into_iter()
            .flatten()
            .map(|(id, s)| (id.clone(), s["level"].clone()))
            .collect();
        out.insert(card.clone(), m.into());
    }
    out.into()
}

/// The publication of the portal at `source` (`""` is the root).
fn find<'a>(report: &'a Value, source: &str) -> Option<&'a Value> {
    let mut at = report;
    for key in source.split('/').filter(|k| !k.is_empty()) {
        at = at["children"]
            .as_array()?
            .iter()
            .find(|c| c["key"] == key)
            .map(|c| &c["report"])?;
    }
    Some(at)
}

fn findings(list: &Value) -> BTreeSet<(String, String, String)> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            (
                f["severity"].as_str().unwrap_or_default().to_owned(),
                f["code"].as_str().unwrap_or_default().to_owned(),
                f["term"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

/// What a federated page says about each entity, by source path and own id, without portal keys
/// (the CLI keys a component by its directory, the harness by its scenario key): what the kind's
/// word means here, which kinds report it, the namespaces' versions, whether each scorecard's
/// sources agree, and the findings.
fn pages(overlay: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (path, ids) in overlay["views"].as_object().into_iter().flatten() {
        for (id, entry) in ids.as_object().into_iter().flatten() {
            let page = &overlay["pages"][entry["page"].as_u64().unwrap() as usize];
            let mut kinds: Vec<&str> = page["sources"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s["kind"].as_str())
                .collect();
            kinds.sort_unstable();
            let namespaces: Vec<String> = page["namespaces"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|n| {
                    let mut versions: Vec<&str> = n["versions"]
                        .as_object()
                        .into_iter()
                        .flatten()
                        .filter_map(|(_, v)| v.as_str())
                        .collect();
                    versions.sort_unstable();
                    format!("{}={versions:?}", n["namespace"])
                })
                .collect();
            let results: Vec<String> = entry["results"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(card, r)| format!("{card}:{}", r["agreement"]))
                .collect();
            let codes: BTreeSet<&str> = page["findings"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|f| f["code"].as_str())
                .collect();
            out.insert(format!(
                "{path}/{id}: term {} {} · kinds {kinds:?} · namespaces {namespaces:?} · \
                 results {results:?} · findings {codes:?} · fields {}",
                page["term"]["name"],
                page["term"]["meaning"],
                page["reported"].as_object().map_or(0, serde_json::Map::len),
            ));
        }
    }
    out
}

fn full_stack(name: &str, root: &str) {
    full_stack_with(name, root, 1);
}

/// `squads` copies of the scenario's full-stack squad, through the CLI.
fn full_stack_with(name: &str, root: &str, squads: usize) {
    let (s, _) = scenario(name);
    let s = seikika_org::squads::scale(&s, squads);
    let result = seikika_org::evaluate(&s);
    let dir = tempfile::tempdir().unwrap();
    let placed = write(dir.path(), &s, root);
    let manifest = dir.path().join(".seikika");
    let manifest = manifest.to_str().unwrap();

    let (ok, out) = seikika(&["validate", manifest, "--tree", "--format", "json"]);
    let validation: Value =
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{name}: {e}: {out}"));
    let expected_ok = !result["views"][root]["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|f| f["severity"] == "error");
    assert_eq!(ok, expected_ok, "{name}: validate --tree: {out}");
    let cli_root = validation["vocabulary"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| v["source"] == ".")
        .map_or(Value::Null, |v| v["findings"].clone());
    assert_eq!(
        findings(&cli_root),
        findings(&result["views"][root]["findings"]),
        "{name}: vocabulary findings differ between the CLI and the harness"
    );
    if !ok {
        return; // report --tree refuses a tree that doesn't validate
    }

    let out_file = dir.path().join("report.json");
    let (ok, _) = seikika(&[
        "report",
        manifest,
        "--tree",
        "--fixtures",
        "--out",
        out_file.to_str().unwrap(),
    ]);
    assert!(ok, "{name}: report --tree --fixtures failed");
    let report: Value = serde_json::from_str(&std::fs::read_to_string(out_file).unwrap()).unwrap();
    let harness = seikika_api::view::federated::federated_overlay(&result, root);
    let expected = pages(&harness);
    assert!(
        !expected.is_empty(),
        "{name}: the root's view pages no entity"
    );
    assert_eq!(
        pages(&report["federated"]),
        expected,
        "{name}: the root's federated pages differ between the CLI and the harness"
    );
    for p in &placed {
        let publication = find(&report, &p.source)
            .unwrap_or_else(|| panic!("{name}: no publication for {}", p.source));
        assert_eq!(
            levels(&publication["scores"]),
            result["portals"][&p.key]["scores"],
            "{name}: portal {} scores differ between the CLI and the harness",
            p.key
        );
    }
}

#[test]
fn acquisition_matches_the_cli() {
    full_stack("acquisition", "enterprise");
}

#[test]
fn deep_hierarchy_matches_the_cli() {
    full_stack("deep-hierarchy", "company");
}

#[test]
fn monorepo_components_matches_the_cli() {
    full_stack("monorepo-components", "company");
}

#[test]
fn version_skew_and_its_breaking_preview_match_the_cli() {
    full_stack("version-skew", "company");
    full_stack("version-skew", "preview");
}

#[test]
fn namespace_clash_is_blocked_by_validate_tree() {
    full_stack("namespace-clash", "company");
    let (s, _) = scenario("namespace-clash");
    let dir = tempfile::tempdir().unwrap();
    // Leave out the portal that also fails on its own, so the clash is the only error.
    let mut s = s;
    s.portals.remove("proposal-kumo-with-ci");
    write(dir.path(), &s, "proposal");
    let (ok, out) = seikika(&[
        "validate",
        dir.path().join(".seikika").to_str().unwrap(),
        "--tree",
    ]);
    assert!(
        !ok && out.contains("namespace.clash") && out.contains("group:kumo-build"),
        "{out}"
    );
}

#[test]
fn geographic_and_holding_company_match_the_cli() {
    full_stack("geographic", "global");
    full_stack("holding-company", "group");
}

#[test]
fn many_full_stack_squads_match_the_cli() {
    // Copies appear in every horizontal portal and the CTO's view.
    full_stack_with("acquisition", "enterprise", 12);
    // Copies run portals of their own, in the live tree and in the preview of ci 3.0.
    full_stack_with("version-skew", "company", 6);
    full_stack_with("spotify", "rnd", 6);
}

/// A failing configuration from the internal corpus, applied to its baseline.
fn failing(case: &str) -> seikika_org::scenario::Scenario {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../seikika-org/tests/failing");
    let read = |name: &str| -> Value {
        serde_norway::from_str(&std::fs::read_to_string(dir.join(name)).unwrap()).unwrap()
    };
    let mut doc = read("_base.yaml");
    seikika_org::corpus::apply(
        &mut doc,
        read(&format!("{case}.yaml"))["patch"].as_object().unwrap(),
    );
    serde_json::from_value(doc).unwrap_or_else(|e| panic!("{case}: {e}"))
}

/// The vocabulary findings `validate --tree` can compute, as `severity code term`.
fn vocabulary(list: &Value) -> BTreeSet<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter(|f| {
            let code = f["code"].as_str().unwrap_or_default();
            code.starts_with("term") || code.starts_with("namespace")
        })
        .map(|f| {
            format!(
                "{} {} {}",
                f["severity"].as_str().unwrap_or_default(),
                f["code"].as_str().unwrap_or_default(),
                f["term"].as_str().unwrap_or_default()
            )
        })
        .collect()
}

/// A misconfiguration the harness reports must fail in the real CLI too, with the same vocabulary
/// findings: the harness is only worth trusting if the CLI agrees about what is wrong.
#[test]
fn failing_configurations_fail_in_the_cli_too() {
    for case in [
        "terms-conflict-siblings",
        "terms-child-overridden-by-parent",
        "terms-two-stewards",
        "terms-alias-ambiguous",
        "terms-alias-shadows-a-kind",
        "terms-alias-on-a-distinct-word",
        "terms-alias-declared-twice-differently",
        "terms-alias-to-an-unknown-kind",
        "terms-collision-warned",
        "terms-collision-strict",
        "terms-near-names",
        "terms-incompatible-field-types",
        "terms-declared-but-unused",
        "namespace-two-owners-in-a-merged-word",
        "namespace-field-changes-type",
        "namespace-version-skew",
        "package-two-owners-one-namespace",
        "package-extends-a-closed-kind",
        "package-scorecard-typo",
        "portal-includes-a-package-twice",
        "strict-terms-on-a-leaf",
    ] {
        let s = failing(case);
        let result = seikika_org::evaluate(&s);
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), &s, "root");
        let manifest = dir.path().join(".seikika");
        let (ok, out) = seikika(&[
            "validate",
            manifest.to_str().unwrap(),
            "--tree",
            "--format",
            "json",
        ]);
        let cli: Value =
            serde_json::from_str(&out).unwrap_or_else(|e| panic!("{case}: {e}: {out}"));
        let root = cli["vocabulary"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|v| v["source"] == ".")
            .map_or(Value::Null, |v| v["findings"].clone());
        let want = vocabulary(&result["views"]["root"]["findings"]);
        let got = vocabulary(&root);
        let portal_errors = result["portals"]
            .as_object()
            .unwrap()
            .values()
            .any(|p| p["valid"] == false);
        let view_errors = want.iter().any(|f| f.starts_with("error"));
        assert_eq!(
            got, want,
            "{case}: vocabulary findings differ between the CLI and the harness"
        );
        assert_eq!(
            ok,
            !(portal_errors || view_errors),
            "{case}: validate --tree exit {out}"
        );
    }
}
