//! CEL from a manifest or a request: compile, check at a site, analyse, then evaluate against
//! a small entity. Must not panic, whatever the text.
#![no_main]

use libfuzzer_sys::fuzz_target;
use seikika_expr::{Expr, ExprValue, Site, analysis};

// One site per branch of `check`: a variable list, any identifier, and extra functions. Each
// call compiles again, so checking all eleven sites would only slow the fuzzer down.
const SITES: [Site; 3] = [Site::Scorecard, Site::RefreshScope, Site::Display];

fuzz_target!(|data: &[u8]| {
    let Ok(source) = std::str::from_utf8(data) else {
        return;
    };
    for site in SITES {
        let _ = seikika_expr::check(source, site);
    }
    let _ = analysis::analyse(source);
    let _ = analysis::required_equalities(source);
    let _ = analysis::unguarded_null_comparisons(source);
    let Ok(expr) = Expr::compile(source) else {
        return;
    };
    let _ = expr.score_assertions();
    let entity = ExprValue::from_json(&serde_json::json!({
        "name": "checkout",
        "kind": "service",
        "tags": ["tier-1", "payments"],
        "score": 3,
        "spec": {"owner": "group:payments", "lifecycle": null},
    }));
    let empty = ExprValue::from_json(&serde_json::json!({}));
    if let Ok(value) = expr.eval(&[("entity", &entity), ("policy", &empty), ("inputs", &empty)]) {
        let _ = value.to_json();
    }
});
