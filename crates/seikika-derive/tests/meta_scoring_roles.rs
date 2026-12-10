//! Every scorecard the meta-scoring package ships rates the portal's standards, so each is a
//! meta-standard (D01M99MSSYG6AVHB0KMES4WRTK9). Its `Waiver` and `Finding` kinds are not reserved;
//! they say so with `role: meta`. Without that, `meta-waiver` and `meta-finding` were listed with an
//! operator's own standards. A card on a kind that holds the work, such as `meta-language` on Language
//! (`role: standard`, D01M9EKW8TNHM234TH7H35BRR3J), declares `role: meta` itself (D01M9G81BV4VF2JAF993WB1PPG1).

use seikika_derive::model_kinds::{is_meta_scorecard, meta_kinds};
use std::path::Path;

#[test]
fn every_meta_scoring_card_is_a_meta_standard() {
    let portal = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/meta-scoring/tests");
    let source = seikika_model::load::load(&portal).expect("the package's test portal loads");
    let (manifest, diagnostics) = seikika_model::validate_source(&source);
    let manifest = manifest.unwrap_or_else(|| panic!("the test portal validates: {diagnostics:?}"));
    let meta = meta_kinds(&manifest);
    let standards: Vec<_> = manifest
        .scorecards
        .iter()
        .filter(|card| card.compare.is_none() && !is_meta_scorecard(&manifest, card, &meta))
        .map(|card| format!("{} rates {}", card.name, card.target_label()))
        .collect();
    assert!(
        standards.is_empty(),
        "these cards would be listed with the operator's standards; give them or their kind `role: meta`: {standards:?}"
    );
    // The two cards this regression was about are still shipped, so the check above saw them.
    for name in ["meta-waiver", "meta-finding"] {
        assert!(
            manifest.scorecards.iter().any(|card| card.name == name),
            "the package ships {name}"
        );
    }
}
