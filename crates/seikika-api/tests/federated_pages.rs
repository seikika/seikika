//! Federated entity pages (entity-pages.md §8) for every scenario in
//! `examples/enterprise-federation/orgs/`: each portal that composes others gives every entity it
//! lists a page whose view facts match the published schema, and no viewer's page names a portal
//! hidden from it. The report UI's fixture `npm/report-ui/fixtures/federation-pages.json` holds
//! these reports; rewrite it with `SEIKIKA_PAGES_WRITE=1 cargo test -p seikika-api --test
//! federated_pages` and review the diff.

use seikika_api::view::federated::federated_report;
use seikika_org::scenario::{Alias, Scenario};
use seikika_org::{evaluate, evaluate_visible};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every scenario, parsed, by file stem.
fn parsed() -> Vec<(String, Scenario)> {
    let mut paths: Vec<PathBuf> =
        std::fs::read_dir(root().join("examples/enterprise-federation/orgs"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "yaml"))
            .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            let s = Scenario::parse(&std::fs::read_to_string(&p).unwrap()).unwrap();
            (p.file_stem().unwrap().to_string_lossy().into_owned(), s)
        })
        .collect()
}

/// Every scenario, evaluated by the federation engine, by file stem.
fn scenarios() -> Vec<(String, Value)> {
    parsed()
        .into_iter()
        .map(|(name, s)| (name, evaluate(&s)))
        .collect()
}

fn scenario(name: &str) -> Scenario {
    parsed().into_iter().find(|(n, _)| n == name).unwrap().1
}

/// One viewer's report: the scenario evaluated without its hidden portals, then built.
fn viewed(s: &Scenario, portal: &str, hidden: &[&str]) -> Value {
    let hidden: BTreeSet<String> = hidden.iter().map(|h| (*h).to_owned()).collect();
    federated_report(&evaluate_visible(s, &hidden), portal)
}

/// The portals that compose others.
fn parents(result: &Value) -> Vec<String> {
    result["views"]
        .as_object()
        .map(|v| v.keys().cloned().collect())
        .unwrap_or_default()
}

/// The portals a parent's view draws on, apart from itself.
fn children(result: &Value, parent: &str) -> BTreeSet<String> {
    result["views"][parent]["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| *s != "self")
        .map(|s| s.rsplit('/').next().unwrap().to_owned())
        .collect()
}

#[test]
fn every_parent_view_gives_each_entity_a_valid_page() {
    let facts = seikika_model::schema::entity_view_facts();
    let mut pages = 0;
    for (name, result) in scenarios() {
        for parent in parents(&result) {
            let report = federated_report(&result, &parent);
            let listed: usize = result["views"][&parent]["catalog"]
                .as_object()
                .unwrap()
                .values()
                .map(|e| e.as_object().unwrap().len())
                .sum();
            let views = report["views"].as_object().unwrap();
            assert_eq!(
                views.len(),
                listed,
                "{name}/{parent}: a page per listed entity"
            );
            for (id, view) in views {
                read_by_its_own_definition(&report, id, &format!("{name}/{parent}"));
                let errors: Vec<String> = facts
                    .iter_errors(view)
                    .map(|e| format!("{} {e}", e.instance_path()))
                    .collect();
                assert!(
                    errors.is_empty(),
                    "{name}/{parent} {id}: {errors:?}\n{view:#}"
                );
                assert!(
                    view["sources"].as_array().is_some_and(|s| !s.is_empty()),
                    "{name}/{parent} {id}"
                );
                pages += 1;
            }
        }
    }
    assert!(pages > 100, "{pages} pages");
}

/// Each of the entity's levels and rule outcomes is one its scorecard entry defines, even where
/// sources run different versions of the scorecard.
fn read_by_its_own_definition(report: &Value, id: &str, at: &str) {
    for (card, scores) in report["scores"].as_object().unwrap() {
        let Some(score) = scores.get(id) else {
            continue;
        };
        let definition = &report["scorecards"][card];
        let level = score["level"].as_str().unwrap();
        let levels = definition["levels"].as_array().unwrap();
        assert!(
            level == "none" || levels.iter().any(|l| l == level),
            "{at} {id}: {card} level {level} is not in {levels:?}"
        );
        for rule in score["rules"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(r, _)| r)
        {
            assert!(
                definition["rules"].get(rule).is_some(),
                "{at} {id}: {card} has no rule {rule}"
            );
        }
    }
}

/// Every place a view names a source portal, by the shape of the v2 keys.
fn named_portals(view: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut add = |v: &Value| {
        if let Some(s) = v.as_str() {
            out.insert(s.to_owned());
        }
    };
    let each = |v: &Value| v.as_array().cloned().unwrap_or_default();
    for s in each(&view["sources"]) {
        add(&s["portal"]);
    }
    for u in each(&view["term"]["uses"]) {
        add(&u["portal"]);
    }
    add(&view["term"]["qualifier"]);
    for f in each(&view["findings"]) {
        each(&f["sources"]).iter().for_each(&mut add);
    }
    for f in each(&view["foreign"]) {
        add(&f["portal"]);
    }
    for ns in each(&view["namespaces"]) {
        ns["versions"]
            .as_object()
            .into_iter()
            .flatten()
            .for_each(|(k, _)| add(&json!(k)));
        each(&ns["facts"]).iter().for_each(|f| add(&f["from"]));
    }
    for r in view["results"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(_, r)| r)
    {
        each(&r["sources"]).iter().for_each(|s| add(&s["portal"]));
    }
    for r in view["reported"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(_, r)| r)
    {
        r["values"]
            .as_object()
            .into_iter()
            .flatten()
            .for_each(|(k, _)| add(&json!(k)));
    }
    out
}

/// Whether a finding's text names a source path through the hidden portal. A bare name can also be
/// a team's (`group:design-system`) or a scorecard's, so only the paths the unrestricted view
/// uses for it, and the paths below it, count.
fn names_a_hidden_path(message: &str, paths: &BTreeSet<String>) -> bool {
    paths.iter().any(|p| message.contains(p.as_str()))
}

/// A restricted viewer: hide each child of each parent in turn, evaluating without it. No source,
/// result, version, finding, page id or finding text names the hidden portal or a portal composed
/// through it. The check is structural, because a hidden portal's name can also be a scorecard's
/// or a team's (entity-pages.md §8.3).
#[test]
fn no_page_names_a_portal_hidden_from_its_viewer() {
    let mut checked = 0;
    for (name, s) in parsed() {
        let whole = evaluate(&s);
        for parent in parents(&whole) {
            let all_paths: Vec<String> = whole["views"][&parent]["sources"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            for hidden in children(&whole, &parent) {
                let through: BTreeSet<String> = all_paths
                    .iter()
                    .filter(|p| p.split('/').any(|seg| seg == hidden))
                    .cloned()
                    .collect();
                let below: BTreeSet<String> = through
                    .iter()
                    .filter_map(|p| p.rsplit('/').next())
                    .map(str::to_owned)
                    .collect();
                let paths: BTreeSet<String> = through
                    .iter()
                    .filter(|p| p.contains('/'))
                    .cloned()
                    .collect();
                let report = viewed(&s, &parent, &[hidden.as_str()]);
                for (id, view) in report["views"].as_object().unwrap() {
                    let at = format!("{name}/{parent} hiding {hidden}: {id}");
                    let named = named_portals(view);
                    assert!(named.is_disjoint(&below), "{at} names {below:?}\n{view:#}");
                    let qualified = id.strip_prefix('@').unwrap_or_default();
                    assert!(
                        !through
                            .iter()
                            .any(|p| qualified.starts_with(&format!("{p}/"))),
                        "{at}: the page id names a hidden portal"
                    );
                    for f in view["findings"].as_array().into_iter().flatten() {
                        let message = f["message"].as_str().unwrap();
                        assert!(!names_a_hidden_path(message, &paths), "{at}: {message}");
                    }
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 100, "{checked} views checked");
}

/// The builder takes the hidden portals from the result, so a result computed with them cannot
/// be paired with a viewer who may not see them.
#[test]
fn the_result_records_what_it_leaves_out() {
    let s = scenario("acquisition");
    let hidden = BTreeSet::from(["design-system".to_owned()]);
    assert_eq!(
        evaluate_visible(&s, &hidden)["hidden"],
        json!(["design-system"])
    );
    assert!(evaluate(&s).get("hidden").is_none());
}

/// What a viewer reads is computed without the portals hidden from them: a count of sources or a
/// term's meaning that included a hidden portal would reveal it.
#[test]
fn counts_and_meanings_leave_hidden_portals_out() {
    let skew = viewed(&scenario("version-skew"), "company", &["search"]);
    let messages: Vec<&str> = skew["views"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|v| v["findings"].as_array().into_iter().flatten())
        .filter_map(|f| f["message"].as_str())
        .collect();
    assert!(
        messages.iter().all(|m| !m.contains("of 3 sources")),
        "{messages:?}"
    );
    let divisional = viewed(&scenario("divisional"), "group", &["consumer"]);
    for (id, view) in divisional["views"].as_object().unwrap() {
        if view["term"]["name"] == "Account" {
            assert_ne!(view["term"]["meaning"], "distinct", "{id}: {view:#}");
        }
    }
}

/// Sources can run different versions of an extension and its scorecard: each card shows the
/// version each source runs, from within the viewer's own tree.
#[test]
fn each_source_shows_the_version_it_runs() {
    let company = viewed(&scenario("version-skew"), "company", &[]);
    let storefront = company["views"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, v)| {
            v["sources"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["portal"] == "storefront")
        })
        .map(|(_, v)| v)
        .unwrap();
    // Storefront runs ci 2.0.0, whose CI baseline adds gold: its result is read against that
    // definition, under one key for its level, its next step and its sources' agreement.
    let card = storefront["results"]
        .as_object()
        .unwrap()
        .keys()
        .find(|k| k.starts_with("ci-baseline"))
        .unwrap();
    let definition = &company["scorecards"][card];
    assert_eq!(
        definition["title"], "ci-baseline (bronze, silver, gold)",
        "{definition:#}"
    );
    let ci = &storefront["namespaces"][0];
    assert_eq!(ci["namespace"], "ci");
    assert_eq!(ci["definedBy"], "storefront", "{ci:#}");
    assert_eq!(ci["versions"]["storefront"], "2.0.0", "{ci:#}");
    let preview = viewed(&scenario("version-skew"), "preview", &[]);
    for (id, view) in preview["views"].as_object().unwrap() {
        for card in view["namespaces"].as_array().into_iter().flatten() {
            for portal in card["versions"].as_object().unwrap().keys() {
                assert!(portal.starts_with("preview"), "{id}: {card:#}");
            }
        }
    }
}

/// A catalog alias files a child's record under the parent's id; the page still reads the child's
/// own fields and results, by the child's id.
#[test]
fn an_aliased_record_keeps_its_own_fields_and_results() {
    let mut s = scenario("acquisition");
    s.portals
        .get_mut("enterprise")
        .unwrap()
        .aliases
        .push(Alias {
            source: "commerce".into(),
            kind: "Service".into(),
            from: "service:acme/commerce/storefront".into(),
            to: "service:acme/shop".into(),
        });
    let report = federated_report(&evaluate(&s), "enterprise");
    let page = "service:acme/shop";
    assert_eq!(
        report["entities"][page]["fields"]["path"], "acme/commerce/storefront",
        "{:#}",
        report["entities"][page]
    );
    assert!(
        report["views"][page]["results"]
            .as_object()
            .is_some_and(|r| !r.is_empty()),
        "{:#}",
        report["views"][page]
    );
}

/// A conflict about one entity is shown on that entity's page only.
#[test]
fn a_conflict_shows_on_its_own_entity_only() {
    let report = viewed(&scenario("namespace-clash"), "proposal", &[]);
    for (id, view) in report["views"].as_object().unwrap() {
        for f in view["findings"].as_array().into_iter().flatten() {
            if f["code"] == "entity.conflict" {
                let message = f["message"].as_str().unwrap();
                assert!(message.starts_with(&format!("{id} ")), "{id}: {message}");
            }
        }
    }
}

/// The reports the Storybook stories render: each parent's view of every scenario, plus the
/// acquisition scenario's leaf portals (levels 1 and 2) and a viewer who may not see
/// design-system (entity-pages.md §8.1).
fn fixture() -> Value {
    let mut out = serde_json::Map::new();
    for (name, result) in scenarios() {
        let mut reports = serde_json::Map::new();
        let s = scenario(&name);
        let mut add = |key: String, portal: &str, hidden: &[&str]| {
            reports.insert(key, viewed(&s, portal, hidden));
        };
        for parent in parents(&result) {
            add(parent.clone(), &parent, &[]);
        }
        if name == "acquisition" {
            add("commerce".into(), "commerce", &[]);
            add("ci-platform".into(), "ci-platform", &[]);
            add(
                "enterprise-without-design-system".into(),
                "enterprise",
                &["design-system"],
            );
        }
        out.insert(name, Value::Object(reports));
    }
    Value::Object(out)
}

#[test]
fn the_report_ui_fixture_matches_the_builder() {
    let path = root().join("npm/report-ui/fixtures/federation-pages.json");
    let text = format!("{}\n", serde_json::to_string(&fixture()).unwrap());
    if std::env::var_os("SEIKIKA_PAGES_WRITE").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == text,
        "{} is stale: rerun with SEIKIKA_PAGES_WRITE=1 and review the diff",
        path.display()
    );
}

/// A federated page as an agent reads it: the guide page over the enterprise view of Kumo's
/// `dashboard`, which Kumo calls a Workload. The text names the steward, the alias, the facet and
/// the finding, as the page does.
#[test]
fn a_federated_page_reads_as_text() {
    let (_, result) = scenarios()
        .into_iter()
        .find(|(name, _)| name == "acquisition")
        .unwrap();
    let report = federated_report(&result, "enterprise");
    let id = "workload:dashboard";
    let mut view = report["views"][id].clone();
    view["id"] = json!(id);
    view["name"] = json!("dashboard");
    view["kind"] = json!({"title": "Service"});
    view["page"] = report["pageTemplates"]["guide"].clone();
    let text = seikika_api::view::markdown(&view);
    for expected in [
        "Owner: group:cto (from steward; reported by team kumo)",
        "Service is a shared term, stewarded by group:cto. kumo calls it a Workload.",
        "- As kumo's Workload: build.cached: false; build.provider: github-actions; deploysPerWeek: 9",
        "- **build** (`build`, owned by group:kumo): cached: false; provider: github-actions",
        "- info `term.steward`: Service is stewarded by group:cto",
        "- Kumo (primary), team kumo: reports it as a Workload",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in\n{text}");
    }
    // The parent view's standings say whether the sources that measured it agree.
    let id = "service:acme/commerce/checkout-web";
    let mut view = report["views"][id].clone();
    view["id"] = json!(id);
    view["page"] = report["pageTemplates"]["guide"].clone();
    view["standings"] = json!([]);
    let text = seikika_api::view::markdown(&view);
    for expected in [
        "- ci-baseline: sources agree (ci-platform says silver; commerce says silver)",
        "- Enterprise (CTO office) (primary), team cto: reports it as a Service",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in\n{text}");
    }
}
