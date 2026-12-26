//! Reserved kinds (docs/design/reserved-kinds.md §6 step 1): a portal without any package has the
//! model kinds, and one that declares a reserved kind fails `validate`.

use std::path::PathBuf;

fn portal(name: &str, kinds: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("seikika-reserved-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("seikika.yaml"),
        format!(
            "apiVersion: seikika.com/v1alpha1\nportal: {{name: p, owner: group:a, seikika: '0.1'}}\n{kinds}"
        ),
    )
    .unwrap();
    dir
}

#[test]
fn a_bare_portal_has_the_model_kinds_and_their_connectors() {
    let dir = portal("bare", "");
    let src = seikika_model::load::load(&dir).unwrap();
    let (m, errors) = seikika_model::validate_source(&src);
    assert!(errors.is_empty(), "{errors:#?}");
    let m = m.unwrap();
    for name in seikika_model::reserved::names() {
        let k = m.kinds.iter().find(|k| k.name == name).unwrap();
        assert!(k.reserved, "{name}");
    }
    let core: Vec<_> = m
        .connectors
        .iter()
        .filter(|c| c.reserved)
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(core, ["seikika", "seikika-assessments"]);
}

#[test]
fn enforcing_a_minimum_for_new_languages_requires_a_languages_section() {
    let cards = r#"
scorecards:
  - name: language-coverage
    kind: Language
    owner: group:a
    levels: [bronze]
    ratchet: {advisory: false, newEntitiesAtLeast: bronze}
    rules:
      - {name: covered, level: bronze, check: "entity.filesWithoutStandards == 0"}
"#;
    let enforced = portal("language-minimum", cards);
    let report = seikika_model::validate_portal(&enforced).unwrap();
    let errors: Vec<_> = report.errors.iter().map(|d| d.code).collect();
    assert_eq!(errors, ["languages.inventory"], "{report:#?}");

    let advisory = portal("language-advisory", &cards.replace("false", "true"));
    let report = seikika_model::validate_portal(&advisory).unwrap();
    assert!(report.ok(), "{report:#?}");

    let configured = portal("language-inventory", &format!("{cards}languages: {{}}\n"));
    let report = seikika_model::validate_portal(&configured).unwrap();
    assert!(report.ok(), "{report:#?}");
}

#[test]
fn declaring_a_reserved_kind_is_refused() {
    let dir = portal(
        "redeclared",
        "kinds:\n  - {name: Scorecard, identityFrom: [native], sources: {default: [native]}, fields: {}}\n",
    );
    let report = seikika_model::validate_portal(&dir).unwrap();
    // Checks that read the kind by name may also find the portal's copy first; the
    // redeclaration is what to fix.
    let redeclared = report
        .errors
        .iter()
        .find(|d| d.code == "reserved.redeclared")
        .unwrap_or_else(|| panic!("{report:#?}"));
    assert_eq!(
        (redeclared.file.as_str(), redeclared.path.as_str()),
        ("seikika.yaml", "/kinds/0")
    );
}

#[test]
fn only_the_core_marks_a_kind_reserved() {
    let dir = portal(
        "unknown",
        "kinds:\n  - {name: Service, reserved: true, identityFrom: [native], sources: {default: [native]}, fields: {}}\n",
    );
    let report = seikika_model::validate_portal(&dir).unwrap();
    let codes: Vec<_> = report.errors.iter().map(|d| d.code).collect();
    assert_eq!(codes, ["reserved.unknown"], "{report:#?}");
}

#[test]
fn reading_a_deprecated_reserved_field_warns_without_failing() {
    let dir = portal(
        "deprecated",
        "scorecards:\n  - name: rubric-hygiene\n    kind: Rubric\n    owner: group:a\n    levels: [ok]\n    rules:\n      - {name: hashed, level: ok, check: \"entity.hash != ''\", evidence: \"[entity.name, entity.subject]\"}\n",
    );
    let src = seikika_model::load::load(&dir).unwrap();
    let (m, errors) = seikika_model::validate_source(&src);
    assert!(errors.is_empty(), "{errors:#?}");
    let mut m = m.unwrap();
    assert!(seikika_model::validate::deprecated_reads(&m, "seikika.yaml").is_empty());
    let rubric = m
        .kinds
        .iter_mut()
        .find(|k| k.reserved && k.name == "Rubric")
        .unwrap();
    rubric.fields.get_mut("hash").unwrap().deprecated = Some("use version".into());
    rubric.fields.get_mut("name").unwrap().deprecated = Some("use title".into());
    let warnings = seikika_model::validate::deprecated_reads(&m, "seikika.yaml");
    let found: Vec<_> = warnings
        .iter()
        .map(|w| {
            (
                w.code,
                w.path.as_str(),
                w.message.split(',').next().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (
                "reserved.deprecated",
                "/scorecards/0/rules/0",
                "reads Rubric.hash"
            ),
            (
                "reserved.deprecated",
                "/scorecards/0/rules/0",
                "reads Rubric.name"
            ),
        ]
    );
}

/// The sha256 of the kinds that the released 0.19.0 loads for `BINDING`. It is what the policy
/// digest in a database written by 0.19 covered, so it never changes.
const KINDS_IN_0_19: &str = "94ff18bd005f971c2bf62a1760802c72e256e6cba005a4d1455180963ecb6c53";
const BINDING: &str = r#"
kinds:
  - {name: Group, identityFrom: [native], sources: {default: [native]}}
  - {name: Service, identityFrom: [native], sources: {default: [native]}, fields: {tier: {type: string}}}
"#;

#[test]
fn the_kinds_are_still_known_as_0_19_loaded_them() {
    use sha2::{Digest, Sha256};
    let source = seikika_model::load::load(&portal("as-in-0-19", BINDING)).unwrap();
    let kinds = source.as_loaded_by_0_19()["kinds"].to_string();
    let digest: String = Sha256::digest(&kinds)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(digest, KINDS_IN_0_19, "{kinds}");
}

#[test]
fn what_a_portal_declares_leaves_out_what_the_core_adds() {
    let titled = BINDING.replace("name: Group,", "name: Group, title: Team,");
    let source = seikika_model::load::load(&portal("declared", &titled)).unwrap();
    let declared = source.declared();
    let kinds = declared["kinds"].as_array().unwrap();
    let names: Vec<_> = kinds.iter().map(|k| k["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Group", "Service"]);
    // The core filled in the fields of the kind that the portal binds. They are the core's.
    assert_eq!(kinds[0]["title"], "Team");
    assert!(kinds[0].get("fields").is_none(), "{}", kinds[0]);
    assert!(kinds[1]["fields"].get("tier").is_some(), "{}", kinds[1]);
}
