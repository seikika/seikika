use seikika_expr::{
    Expr, ExprValue,
    mutation::{Edit, generate},
};
use serde_json::json;

fn sources(check: &str) -> Vec<String> {
    generate(check)
        .unwrap()
        .into_iter()
        .map(|m| m.source)
        .collect()
}

#[test]
fn each_operand_matters_independently() {
    let input = ExprValue::from_json(&json!({"a":false,"b":true}));
    for (op, outcomes) in [("&&", [true, true, false]), ("||", [false, true, false])] {
        let check = format!("((entity.a {op} entity.b))");
        let actual: Vec<_> = generate(&check)
            .unwrap()
            .into_iter()
            .map(|m| {
                assert!(m.direct);
                Expr::compile(&m.source)
                    .unwrap()
                    .eval(&[("entity", &input)])
                    .unwrap()
                    .as_bool()
                    .unwrap()
            })
            .collect();
        assert_eq!(actual, outcomes);
    }
}

#[test]
fn edits_one_occurrence_and_preserves_unicode_and_quoted_operators() {
    let input = "entity.s == '💡 && > 3' && (entity.a > 3 || entity.a > 3)";
    let mutations = generate(input).unwrap();
    assert_eq!(mutations, generate(input).unwrap());
    assert_eq!(mutations[1].source, "(entity.a > 3 || entity.a > 3)");
    assert_eq!(
        mutations[3].source,
        "entity.s == '💡 && > 3' && (entity.a >= 3 || entity.a > 3)"
    );
    assert_eq!(
        mutations[4].source,
        "entity.s == '💡 && > 3' && (entity.a > 3 || entity.a >= 3)"
    );
    assert_ne!(mutations[3].id, mutations[4].id);
    assert!(!mutations[3].direct);
}

#[test]
fn macro_body_not_synthetic_loop_logic() {
    let input = "entity.items.exists(x, x.total <= 10)";
    assert_eq!(
        sources(input),
        [
            "!(entity.items.exists(x, x.total <= 10))",
            "entity.items.exists(x, x.total < 10)"
        ]
    );
}

#[test]
fn integer_edges_only() {
    for (op, replacement) in [
        (">=", "> 5"),
        (">", ">= 5"),
        ("<", "<= 5"),
        ("<=", "< 5"),
        ("==", "== 6"),
    ] {
        let check = format!("entity.n {op} 5");
        assert_eq!(sources(&check)[1], format!("entity.n {replacement}"));
    }
    for rhs in [
        "-1",
        "2u",
        "1.5",
        "0x0",
        "9223372036854775807",
        "entity.limit",
    ] {
        assert_eq!(sources(&format!("entity.n == {rhs}")).len(), 1);
    }
}

#[test]
fn same_field_disjunction_is_not_a_distinct_field_pair() {
    let edits = generate("entity.s == '' || entity.s == 'unknown'").unwrap();
    assert!(
        edits
            .iter()
            .filter(|m| m.edit != Edit::Invert)
            .all(|m| !m.direct)
    );
    assert_eq!(sources("entity.flag && entity.flag").len(), 2);
    assert!(generate("entity.a &&").is_err());
}

#[test]
fn formatting_and_comments_preserve_paths() {
    let ids = |s| {
        generate(s)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids("entity.x>1 && entity.y"),
        ids("entity.x > 1 && // n < 0\n entity.y")
    );
    assert!(generate("entity.x > 3 // && false").is_ok());
}

#[test]
fn comments_outside_parentheses_do_not_hide_the_operands() {
    let check = "// intro\n(entity.a && entity.b) // close )";
    let values = sources(check);
    assert_eq!(values[1], "(entity.b) // close )");
    assert_eq!(values[2], "entity.a");
}

#[test]
fn only_real_global_score_references_count() {
    let expr = r#"score('real', id).level == "score('fake', id)" && x.score('method', id) && score(name, id).ok"#;
    let names = seikika_expr::analysis::referenced_scorecards(expr).unwrap();
    assert_eq!(names.into_iter().collect::<Vec<_>>(), ["real"]);
}

#[test]
fn nested_map_keys_values_and_struct_fields_are_independent_sites() {
    let map = "{entity.limits.low >= 0: entity.limits.high < 10}[true]";
    assert_eq!(
        sources(map),
        [
            format!("!({map})"),
            "{entity.limits.low > 0: entity.limits.high < 10}[true]".into(),
            "{entity.limits.low >= 0: entity.limits.high <= 10}[true]".into()
        ]
    );
    assert_eq!(
        sources("Status{ok: entity.n >= 1}.ok")[1],
        "Status{ok: entity.n > 1}.ok"
    );
}

#[test]
fn direct_classification_requires_distinct_top_level_operands() {
    for (left, direct) in [
        ("entity.tags.size() > 0", true),
        ("entity.owner.tags.size() > 0", false),
        ("entity.n > entity.limit", false),
        ("!entity.flag", false),
    ] {
        let edits = generate(&format!("{left} && entity.ready")).unwrap();
        assert_eq!(edits[1].direct, direct, "{left}");
        assert_eq!(edits[2].direct, direct, "{left}");
    }
}
