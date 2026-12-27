//! [`TupleGraph`] answers as OpenFGA does, or not at all, over random models and tuples. OpenFGA is
//! the reference: any check the two answer differently fails here. Needs the `openfga` binary
//! (SEIKIKA_OPENFGA_BIN or PATH); skips with a message when it isn't available.

use seikika_authz::graph::{TupleGraph, Undecided};
use seikika_authz::{Datastore, OpenFga, Tuple, fga_dsl};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

async fn openfga(name: &str, model: &Value) -> Option<OpenFga> {
    let available = std::process::Command::new(seikika_authz::openfga::binary())
        .arg("version")
        .output()
        .is_ok();
    if !available {
        assert!(
            std::env::var_os("SEIKIKA_REQUIRE_OPENFGA").is_none(),
            "openfga binary not found and SEIKIKA_REQUIRE_OPENFGA is set (set SEIKIKA_OPENFGA_BIN)"
        );
        eprintln!("skipping: openfga binary not found (set SEIKIKA_OPENFGA_BIN)");
        return None;
    }
    let started = OpenFga::start(Datastore::Memory, name, model.clone()).await;
    Some(started.unwrap())
}

/// A small deterministic generator (SplitMix64), so a failing seed can be replayed.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }
    fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }
}

/// A model over the shapes portals use: nested groups, a portal, and an object whose relations
/// mix direct types, wildcards, usersets, `or`, computed relations and `from`, and sometimes
/// `and` or `but not`.
fn model(r: &mut Random) -> String {
    let member = r.pick(&[
        "[user, group#member]",
        "[user, user:*, group#member]",
        "[user, group#member, group#lead]",
        "[user, group#member] or lead",
        "[user] but not lead",
        "[user, group#member] but not lead",
        "[user, user:*, group#member] but not barred",
        "([user, group#member] and vetted) or lead",
    ]);
    let admin = r.pick(&[
        "[user, group#member]",
        "[user, bot]",
        "[group#member] or owner",
    ]);
    let viewer = r.pick(&[
        "[user:*]",
        "[user, user:*]",
        "[user:*, bot:*]",
        "[group#lead]",
    ]);
    let parent = r.pick(&["[portal]", "[portal, group]", "[portal, doc]"]);
    let view = r.pick(&[
        "viewer from parent",
        "viewer from parent or owner",
        "(viewer from parent or member from owner) or admin from parent",
        "[user, bot] or member from owner",
        "viewer from parent and member from owner",
        "can_view_details or viewer from parent",
        "(viewer from parent but not blocked) and (member from owner or admin)",
        "can_view_details but not (blocked but not admin)",
        "[user, group#member] and viewer from parent and can_view_details",
    ]);
    let details = r.pick(&[
        "member from owner or admin from parent",
        "[user] or admin from parent",
        "member from owner but not blocked",
        "viewer from parent but not (blocked or member from owner)",
    ]);
    let blocked = r.pick(&["[user]", "[user, user:*, bot]", "[user, group#member]"]);
    let barred = r.pick(&["[user, group#member]", "[user, user:*, group#member]"]);
    format!(
        "model\n  schema 1.1\ntype user\ntype bot\ntype group\n  relations\n    define lead: [user]\n    define barred: {barred}\n    define vetted: [user, group#lead]\n    define member: {member}\n    define viewer: member\ntype portal\n  relations\n    define owner: [user]\n    define admin: {admin}\n    define viewer: {viewer}\ntype doc\n  relations\n    define parent: {parent}\n    define owner: [group]\n    define blocked: {blocked}\n    define admin: [user]\n    define cleared: [user, user:*] and (admin or viewer from parent)\n    define viewer: can_view\n    define can_view: {view}\n    define can_view_details: {details}\n"
    )
}

const USERS: [&str; 4] = ["user:ann", "user:ben", "user:Ann@example.com", "bot:ci"];
const OBJECTS: [&str; 9] = [
    "group:a",
    "group:b",
    "group:c",
    "portal:p",
    "portal:q",
    "doc:1",
    "doc:2",
    "doc:x/y.z",
    "doc:none",
];

fn defined(model: &Value) -> Vec<(String, String)> {
    let types = model["type_definitions"].as_array().unwrap();
    types
        .iter()
        .flat_map(|t| {
            let ty = t["type"].as_str().unwrap().to_owned();
            let names = t["relations"].as_object().into_iter().flatten();
            names
                .map(move |(name, _)| (ty.clone(), name.clone()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Tuples the model admits. OpenFGA's write API refuses any other.
fn tuples(r: &mut Random, model: &Value, n: usize) -> Vec<Tuple> {
    let mut out = BTreeSet::new();
    let types = model["type_definitions"].as_array().unwrap();
    while out.len() < n {
        let object = OBJECTS[r.below(OBJECTS.len() - 1)];
        let ty = object.split(':').next().unwrap();
        let definition = types.iter().find(|t| t["type"] == ty).unwrap();
        let relations = definition["metadata"]["relations"].as_object().unwrap();
        let (relation, meta) = relations.iter().nth(r.below(relations.len())).unwrap();
        let Some(admits) = meta["directly_related_user_types"].as_array() else {
            continue;
        };
        let admitted = &admits[r.below(admits.len())];
        let user_type = admitted["type"].as_str().unwrap();
        let user = if admitted.get("wildcard").is_some() {
            format!("{user_type}:*")
        } else {
            let named: Vec<&str> = USERS
                .iter()
                .chain(&OBJECTS)
                .copied()
                .filter(|u| u.split(':').next() == Some(user_type))
                .collect();
            let user = r.pick(&named);
            match admitted["relation"].as_str() {
                Some(relation) => format!("{user}#{relation}"),
                None => user.to_owned(),
            }
        };
        // OpenFGA refuses to be told that a set contains itself.
        if user != format!("{object}#{relation}") {
            out.insert((user, relation.clone(), object.to_owned()));
        }
    }
    out.into_iter().collect()
}

fn as_json(tuples: &[Tuple]) -> Vec<Value> {
    let object = |(u, r, o): &Tuple| json!({"user": u, "relation": r, "object": o});
    tuples.iter().map(object).collect()
}

/// Every user, one no tuple names included, against every relation of every object.
fn every_check(model: &Value) -> Vec<Tuple> {
    let mut checks = Vec::new();
    for (ty, relation) in defined(model) {
        for object in OBJECTS.iter().filter(|o| o.split(':').next() == Some(&ty)) {
            for user in USERS.iter().chain(&["user:new"]) {
                checks.push((user.to_string(), relation.clone(), object.to_string()));
            }
        }
    }
    checks
}

/// The rule types `relation` on `ty` is defined with.
fn rules(model: &Value, ty: &str, relation: &str) -> BTreeSet<&'static str> {
    fn of(rewrite: &Value, out: &mut BTreeSet<&'static str>) {
        for (key, rule) in [
            ("computedUserset", "computed"),
            ("tupleToUserset", "from"),
            ("union", "or"),
            ("intersection", "and"),
            ("difference", "but not"),
        ] {
            if rewrite.get(key).is_some() {
                out.insert(rule);
            }
        }
        for key in ["union", "intersection"] {
            for child in rewrite[key]["child"].as_array().into_iter().flatten() {
                of(child, out);
            }
        }
        for (_, side) in rewrite["difference"].as_object().into_iter().flatten() {
            of(side, out);
        }
    }
    let mut out = BTreeSet::new();
    let types = model["type_definitions"].as_array().unwrap();
    let definition = types.iter().find(|t| t["type"] == ty).unwrap();
    of(&definition["relations"][relation], &mut out);
    let direct = &definition["metadata"]["relations"][relation]["directly_related_user_types"];
    for admitted in direct.as_array().into_iter().flatten() {
        out.insert(if admitted.get("wildcard").is_some() {
            "wildcard"
        } else if admitted["relation"].as_str().is_some_and(|r| !r.is_empty()) {
            "userset"
        } else {
            "direct"
        });
    }
    out
}

/// How many checks were allowed, denied and left to OpenFGA.
#[derive(Debug, Default)]
struct Tally {
    allowed: usize,
    denied: usize,
    left: usize,
    /// How many were allowed and denied on a relation defined with each rule type.
    by_rule: BTreeMap<&'static str, (usize, usize)>,
    /// How many were left on a relation defined with `but not`, by reason.
    left_under_but_not: BTreeMap<&'static str, usize>,
    /// How many were allowed and denied on such a relation of an object with a wildcard on the
    /// relation it subtracts.
    subtracted_wildcard: (usize, usize),
}

impl Tally {
    /// Ask both every check, and fail where the graph answers differently.
    async fn compare(&mut self, fga: &OpenFga, model: &Value, tuples: &[Tuple], context: &str) {
        let graph = TupleGraph::new(model, &as_json(tuples));
        let checks = every_check(model);
        let answers = fga.batch_check(&checks).await.unwrap();
        for ((user, relation, object), reference) in checks.iter().zip(answers) {
            match graph.check(user, relation, object) {
                Ok(answer) => {
                    assert_eq!(
                        answer, reference,
                        "{context}: {user} {relation} {object}\n{tuples:#?}"
                    );
                    self.allowed += usize::from(answer);
                    self.denied += usize::from(!answer);
                    let ty = object.split(':').next().unwrap();
                    let rules = rules(model, ty, relation);
                    let wildcard = |(user, relation, on): &Tuple| {
                        user.ends_with(":*")
                            && ["blocked", "barred"].contains(&relation.as_str())
                            && on == object
                    };
                    if rules.contains("but not") && tuples.iter().any(wildcard) {
                        self.subtracted_wildcard.0 += usize::from(answer);
                        self.subtracted_wildcard.1 += usize::from(!answer);
                    }
                    for rule in rules {
                        let (allowed, denied) = self.by_rule.entry(rule).or_default();
                        *allowed += usize::from(answer);
                        *denied += usize::from(!answer);
                    }
                }
                Err(why @ (Undecided::Cycle | Undecided::Name)) => {
                    self.left += 1;
                    let ty = object.split(':').next().unwrap();
                    if rules(model, ty, relation).contains("but not") {
                        let reason = if why == Undecided::Cycle {
                            "loop"
                        } else {
                            "name"
                        };
                        *self.left_under_but_not.entry(reason).or_default() += 1;
                    }
                }
                Err(e) => panic!("{context}: {user} {relation} {object}: {e}"),
            }
        }
    }

    /// The comparison means nothing if one outcome dominates, nearly everything is left out, or a
    /// rule type the graph answers was hardly tried.
    fn is_telling(&self) -> bool {
        eprintln!("{self:#?}");
        let tried = |rule| {
            let (allowed, denied) = self.by_rule.get(rule).copied().unwrap_or_default();
            allowed > 100 && denied > 100
        };
        self.left_under_but_not.get("loop") > Some(&50)
            && self.subtracted_wildcard.0 > 0
            && self.subtracted_wildcard.1 > 100
            && self.allowed > 1_000
            && self.denied > 5_000
            && self.left > 100
            && [
                "direct", "userset", "wildcard", "or", "and", "but not", "computed", "from",
            ]
            .into_iter()
            .all(tried)
    }
}

#[tokio::test]
async fn random_portals_are_answered_as_openfga_answers_them() {
    let first = fga_dsl::to_json(&model(&mut Random(0))).unwrap();
    let Some(mut fga) = openfga("graph", &first).await else {
        return;
    };
    let mut tally = Tally::default();
    for seed in 0..600 {
        let mut r = Random(seed);
        let dsl = model(&mut r);
        fga.model = fga_dsl::to_json(&dsl).unwrap();
        fga.fresh_store(&format!("seed-{seed}")).await.unwrap();
        let count = 4 + r.below(16);
        let tuples = tuples(&mut r, &fga.model, count);
        fga.write_tuples(&tuples, &[]).await.unwrap();
        let context = format!("seed {seed}\n{dsl}");
        tally.compare(&fga, &fga.model, &tuples, &context).await;
    }
    assert!(tally.is_telling());
}

/// Users OpenFGA's write API would refuse in most places, but a portal's own derivations can put
/// in the tuple view.
const ODD_USERS: [&str; 14] = [
    "",
    "nobody",
    "*",
    "user:*",
    "bot:*",
    "ghost:*",
    "ghost:1",
    "user:a b",
    "user:a:b",
    "group:a",
    "group:b#lead",
    "group:b#nothing",
    "ghost:1#member",
    "group:a b#member",
];

#[tokio::test]
#[ignore = "scripts/m3-acceptance.sh runs this against disposable PostgreSQL"]
async fn tuples_openfga_would_not_admit_are_read_as_it_reads_them() {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").expect("M3 supplies its PostgreSQL URL");
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    sqlx::raw_sql(
        "CREATE SCHEMA IF NOT EXISTS seikika;
         CREATE TABLE IF NOT EXISTS seikika.derived_tuples (object TEXT NOT NULL,
           relation TEXT NOT NULL, subject TEXT NOT NULL, PRIMARY KEY (object, relation, subject))",
    )
    .execute(&pool)
    .await
    .unwrap();
    let first = fga_dsl::to_json(&model(&mut Random(0))).unwrap();
    let datastore = Datastore::Postgres(url);
    let mut fga = OpenFga::start(datastore, "graph-view", first)
        .await
        .unwrap();
    seikika_authz::openfga::install_tuple_view(&pool, &fga.place().unwrap().store)
        .await
        .unwrap();
    let mut tally = Tally::default();
    for seed in 1_000..1_300 {
        let mut r = Random(seed);
        let dsl = model(&mut r);
        fga.model = fga_dsl::to_json(&dsl).unwrap();
        let model_id = fga.write_model(&fga.model).await.unwrap();
        fga.move_to(|place| place.model_id = model_id);
        let count = 4 + r.below(16);
        let mut tuples = tuples(&mut r, &fga.model, count);
        let relations = defined(&fga.model);
        for _ in 0..r.below(8) {
            let object = r.pick(&OBJECTS);
            let ty = object.split(':').next().unwrap();
            let named: Vec<&str> = relations
                .iter()
                .filter(|(of, _)| of == ty)
                .map(|(_, name)| name.as_str())
                .collect();
            let odd = (r.pick(&ODD_USERS), r.pick(&named), object);
            tuples.push((odd.0.into(), odd.1.into(), odd.2.into()));
        }
        tuples.sort();
        tuples.dedup();
        sqlx::query("TRUNCATE seikika.derived_tuples")
            .execute(&pool)
            .await
            .unwrap();
        for (user, relation, object) in &tuples {
            sqlx::query("INSERT INTO seikika.derived_tuples VALUES ($1, $2, $3)")
                .bind(object)
                .bind(relation)
                .bind(user)
                .execute(&pool)
                .await
                .unwrap();
        }
        let context = format!("seed {seed}\n{dsl}");
        tally.compare(&fga, &fga.model, &tuples, &context).await;
    }
    assert!(tally.is_telling());
    assert!(tally.left_under_but_not.get("name") > Some(&50));
}

const NESTED: &str = "model\n  schema 1.1\ntype user\ntype group\n  relations\n    define member: [user, group#member]\n";

/// `group:0` contains `group:1` and so on, with `user:deep` in the last.
fn chain(length: usize) -> Vec<Tuple> {
    let nested = (1..=length).map(|i| {
        let (inner, outer) = (format!("group:{i}#member"), format!("group:{}", i - 1));
        (inner, "member".to_owned(), outer)
    });
    let deepest = (
        "user:deep".into(),
        "member".into(),
        format!("group:{length}"),
    );
    nested.chain([deepest]).collect()
}

#[tokio::test]
async fn deep_nesting_is_answered_alike_or_left_to_openfga() {
    let model = fga_dsl::to_json(NESTED).unwrap();
    let Some(mut fga) = openfga("depth", &model).await else {
        return;
    };
    for length in [1, 19, 20, 21, 24, 40] {
        fga.fresh_store("depth").await.unwrap();
        let tuples = chain(length);
        fga.write_tuples(&tuples, &[]).await.unwrap();
        let graph = TupleGraph::new(&model, &as_json(&tuples));
        for user in ["user:deep", "user:other"] {
            let answer = graph.check(user, "member", "group:0");
            if length > 20 {
                assert_eq!(answer, Err(Undecided::Depth), "{length}");
            } else {
                let reference = fga.check(user, "member", "group:0").await.unwrap();
                assert_eq!(answer, Ok(reference), "{user} at {length}");
            }
        }
    }
}

#[test]
fn a_group_met_near_the_top_is_followed_again_from_deeper_down() {
    // `near` is a member of the first group and also of the twelfth in a chain. What it holds is
    // shallow by the first path and too deep by the second.
    let nested = |inner: String, outer: String| (format!("group:{inner}#member"), outer);
    let mut pairs = vec![nested("near".into(), "group:0".into())];
    pairs.extend((1..=12).map(|i| nested(i.to_string(), format!("group:{}", i - 1))));
    pairs.push(nested("near".into(), "group:12".into()));
    pairs.push(nested("n1".into(), "group:near".into()));
    pairs.extend((2..=12).map(|i| nested(format!("n{i}"), format!("group:n{}", i - 1))));
    let tuples: Vec<Value> = pairs
        .iter()
        .map(|(user, object)| json!({"user": user, "relation": "member", "object": object}))
        .chain([json!({"user": "user:ann", "relation": "member", "object": "group:0"})])
        .chain([json!({"user": "user:ann", "relation": "viewer", "object": "doc:1"})])
        .chain([json!({"user": "user:ben", "relation": "viewer", "object": "doc:1"})])
        .chain([json!({"user": "group:0#member", "relation": "blocked", "object": "doc:1"})])
        .collect();
    for member in [
        "[user, group#member]",
        "[user, group#member] but not barred",
    ] {
        let model = fga_dsl::to_json(&format!(
            "model\n  schema 1.1\ntype user\ntype group\n  relations\n    define barred: [user]\n    define member: {member}\ntype doc\n  relations\n    define blocked: [user, group#member]\n    define viewer: [user] but not blocked\n"
        ))
        .unwrap();
        let graph = TupleGraph::new(&model, &tuples);
        let of_ben = graph.check("user:ben", "member", "group:0");
        assert_eq!(of_ben, Err(Undecided::Depth), "{member}");
        let of_ben = graph.check("user:ben", "viewer", "doc:1");
        assert_eq!(of_ben, Err(Undecided::Depth), "{member}");
    }
}

#[test]
fn names_openfga_might_read_another_way_are_left_to_it() {
    let model = fga_dsl::to_json(NESTED).unwrap();
    let tuple = |user: &str| vec![json!({"user": user, "relation": "member", "object": "group:a"})];
    let graph = TupleGraph::new(&model, &tuple("user:ann"));
    let long = format!("user:{}", "x".repeat(300));
    for user in [
        "ann",
        "user:",
        "user:*",
        "group:a#member",
        "user:a b",
        "user:a:b",
        &long,
    ] {
        let asked = graph.check(user, "member", "group:a");
        assert_eq!(asked, Err(Undecided::Name), "{user}");
    }
    for object in ["group:", "group:a:b", "group:a#b"] {
        let asked = graph.check("user:ann", "member", object);
        assert_eq!(asked, Err(Undecided::Name), "{object}");
    }
    // The same names in a tuple: someone the other tuples admit is still admitted, and anyone
    // else is left to OpenFGA.
    for user in ["user:a b", "group:a b#member", "nobody", &long] {
        let mut tuples = tuple(user);
        tuples.extend(tuple("user:ann"));
        let graph = TupleGraph::new(&model, &tuples);
        let asked = |who| graph.check(who, "member", "group:a");
        assert_eq!(asked("user:ann"), Ok(true), "{user}");
        assert_eq!(asked("user:ben"), Err(Undecided::Name), "{user}");
    }
}

#[test]
fn a_group_reached_by_many_paths_is_followed_once() {
    // Each level names the next through two groups: 2^18 paths to the last, 37 groups in all.
    let model = fga_dsl::to_json(NESTED).unwrap();
    let mut tuples = Vec::new();
    for level in 0..18 {
        for (outer, inner) in [("l", "l"), ("l", "r"), ("r", "l"), ("r", "r")] {
            tuples.push(json!({"user": format!("group:{inner}{}#member", level + 1),
                "relation": "member", "object": format!("group:{outer}{level}")}));
        }
    }
    tuples.push(json!({"user": "user:ann", "relation": "member", "object": "group:r18"}));
    let graph = TupleGraph::new(&model, &tuples);
    let started = std::time::Instant::now();
    assert_eq!(graph.check("user:ben", "member", "group:l0"), Ok(false));
    assert_eq!(graph.check("user:ann", "member", "group:l0"), Ok(true));
    assert!(started.elapsed() < std::time::Duration::from_millis(500));
}

const EXCLUDING: &str = "model
  schema 1.1
type user
type bot
type group
  relations
    define barred: [user, user:*, group#member]
    define member: [user, user:*, group#member] but not barred
type doc
  relations
    define owner: [group]
    define blocked: [user, user:*, bot, bot:*]
    define viewer: [user, user:*, bot] but not blocked
    define reader: viewer but not member from owner
    define unless_reader: [user] but not reader
";

fn asked(tuples: &[(&str, &str, &str)], check: (&str, &str, &str)) -> Result<bool, Undecided> {
    let model = fga_dsl::to_json(EXCLUDING).unwrap();
    let tuples: Vec<Value> = tuples
        .iter()
        .map(|(u, r, o)| json!({"user": u, "relation": r, "object": o}))
        .collect();
    TupleGraph::new(&model, &tuples).check(check.0, check.1, check.2)
}

#[test]
fn a_subtracted_wildcard_removes_every_user_of_its_type() {
    let tuples = [
        ("user:ann", "viewer", "doc:1"),
        ("bot:ci", "viewer", "doc:1"),
        ("user:*", "blocked", "doc:1"),
    ];
    assert_eq!(asked(&tuples, ("user:ann", "viewer", "doc:1")), Ok(false));
    assert_eq!(asked(&tuples, ("bot:ci", "viewer", "doc:1")), Ok(true));
}

#[test]
fn nothing_undecided_under_but_not_is_taken_for_an_answer() {
    // Whether ann is blocked is unknown, so neither the rule nor the one that subtracts it answers.
    let odd = [
        ("user:ann", "viewer", "doc:1"),
        ("user:ann", "unless_reader", "doc:1"),
        ("user:a b", "blocked", "doc:1"),
    ];
    for relation in ["viewer", "reader", "unless_reader"] {
        let answer = asked(&odd, ("user:ann", relation, "doc:1"));
        assert_eq!(answer, Err(Undecided::Name), "{relation}");
    }
    // Groups that contain each other, on the side that is subtracted.
    let looped = [
        ("user:ann", "viewer", "doc:1"),
        ("group:a", "owner", "doc:1"),
        ("group:b#member", "member", "group:a"),
        ("group:a#member", "member", "group:b"),
    ];
    let answer = asked(&looped, ("user:ann", "reader", "doc:1"));
    assert_eq!(answer, Err(Undecided::Cycle));
    // A group that bars its own members, where the base alone would settle it.
    let barred = [("group:a#member", "barred", "group:a")];
    let answer = asked(&barred, ("user:ann", "member", "group:a"));
    assert_eq!(answer, Err(Undecided::Cycle));
}

#[test]
fn a_relation_with_a_condition_is_left_to_openfga() {
    let direct = json!([{"type": "user", "condition": "in_hours"}, {"type": "user"}]);
    let model = json!({"schema_version": "1.1", "type_definitions": [
        {"type": "user"},
        {"type": "doc", "relations": {"viewer": {"this": {}}},
         "metadata": {"relations": {"viewer": {"directly_related_user_types": direct}}}},
    ]});
    let tuples = [json!({"user": "user:ann", "relation": "viewer", "object": "doc:1"})];
    let answer = TupleGraph::new(&model, &tuples).check("user:ann", "viewer", "doc:1");
    let (ty, relation) = ("doc".into(), "viewer".into());
    assert_eq!(answer, Err(Undecided::Unsupported { ty, relation }));
}

/// Whether `graph` gives OpenFGA's answer or leaves the check to it. An answer where OpenFGA fails
/// the check counts as different.
async fn agrees(fga: &OpenFga, graph: &TupleGraph, (user, relation, object): (&str, &str, &str)) {
    let reference = fga.check(user, relation, object).await;
    let answer = graph.check(user, relation, object);
    if let Ok(answer) = answer {
        assert_eq!(Ok(answer), reference, "{user} {relation} {object}");
    }
}

const SHARED: &str = "model
  schema 1.1
type user
type group
  relations
    define member: [user, group#member]
type doc
  relations
    define owner: [group]
    define viewer: member from owner
";

fn member(user: &str, group: &str) -> Tuple {
    (user.into(), "member".into(), format!("group:{group}"))
}

#[tokio::test]
async fn groups_that_contain_each_other_are_answered_as_openfga_answers_them() {
    let model = fga_dsl::to_json(SHARED).unwrap();
    let Some(fga) = openfga("loops", &model).await else {
        return;
    };
    // a, b and c in a ring, with ann in b, ben in a group outside that holds c, and cat nowhere.
    let mut tuples = vec![
        member("group:b#member", "a"),
        member("group:c#member", "b"),
        member("group:a#member", "c"),
        member("group:c#member", "out"),
        member("user:ann", "b"),
        member("user:ben", "out"),
    ];
    for group in ["a", "b", "c", "out"] {
        let doc = format!("doc:{group}");
        tuples.push((format!("group:{group}"), "owner".into(), doc));
    }
    fga.write_tuples(&tuples, &[]).await.unwrap();
    let graph = TupleGraph::new(&model, &as_json(&tuples));
    for user in ["user:ann", "user:ben", "user:cat"] {
        for group in ["a", "b", "c", "out"] {
            let (doc, group) = (format!("doc:{group}"), format!("group:{group}"));
            let seen = user == "user:ann" || (user == "user:ben" && group == "group:out");
            assert_eq!(graph.check(user, "viewer", &doc), Ok(seen), "{user} {doc}");
            agrees(&fga, &graph, (user, "viewer", &doc)).await;
            agrees(&fga, &graph, (user, "member", &group)).await;
        }
    }
}

#[tokio::test]
async fn a_group_met_again_deeper_down_is_answered_alike_or_left_to_openfga() {
    let nested = fga_dsl::to_json(SHARED).unwrap();
    // OpenFGA follows a relation that only nests in itself without counting depth. Nesting through
    // a second relation makes it count.
    let through = SHARED.replace("group#member]", "group#all]\n    define all: member");
    let through = fga_dsl::to_json(&through).unwrap();
    for (model, set) in [(nested, "member"), (through, "all")] {
        let Some(mut fga) = openfga("twice", &model).await else {
            return;
        };
        for length in [3, 5, 8, 11, 14, 20] {
            fga.fresh_store("twice").await.unwrap();
            // `near` is in the first group directly and again at the end of a chain, and holds a
            // second chain with ann at its end.
            let holds = |inner: &str, outer: &str| member(&format!("group:{inner}#{set}"), outer);
            let mut tuples = vec![holds("near", "0"), holds("near", &length.to_string())];
            tuples.push(holds("n1", "near"));
            tuples.push(member("user:ann", &format!("n{length}")));
            for i in 1..=length {
                tuples.push(holds(&i.to_string(), &(i - 1).to_string()));
            }
            for i in 2..=length {
                tuples.push(holds(&format!("n{i}"), &format!("n{}", i - 1)));
            }
            fga.write_tuples(&tuples, &[]).await.unwrap();
            let graph = TupleGraph::new(&model, &as_json(&tuples));
            for user in ["user:ann", "user:cat"] {
                agrees(&fga, &graph, (user, "member", "group:0")).await;
            }
        }
    }
}
