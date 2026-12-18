use super::*;
use seikika_store::Record;
use serde_json::json;

// Cross-implementation test. Python compact JSON and OpenSSL 3 Ed25519,
// with the audience and both ancestors signed in root-to-parent order.
const KEY: &str = "ed25519:238c0adeedb3c5fd53da71021d9f019024595588be5687c33ce2a2aec7bd88c6";
const SIGNATURE: &str = concat!(
    "71615f8f1c8f1eb02e6fbd61b67da75e1116a084277a0e1c7ecdb652c5535d60",
    "ca763606929e51ab3f10fc8dc348544742e3814a0cc22164abdb0d8b2c10e900"
);
const CHILD: &str = "./sales/eu";
const EXPIRY: u64 = 1_900_000_000;

fn grant(name: &str) -> Grant {
    serde_json::from_value(json!({
        "publisher": format!("declared:example.org/{name}"), "key":KEY,
        "issuer": name, "scope":"engineering", "state":"tree:a", "expiresAt":EXPIRY,
        "records": {"api":{"project":{"project:x":{
            "fields":["name","score"], "fixed":{"name":"x"}
        }}}},
        "pins": {}
    }))
    .unwrap()
}

#[test]
fn accepts_openssl_signature_only_for_the_signed_route_digest_and_expiry() {
    let digest = crate::install::hex(b"{\"test\":true}\n");
    let mut p = Policy {
        format: "seikika.dataset-grants/1".into(),
        reader: "declared:example.org/reader".into(),
        revoked_keys: vec![],
        grants: BTreeMap::from([
            (".".into(), grant("root")),
            ("./sales".into(), grant("sales")),
        ]),
        attestations: BTreeMap::from([(
            CHILD.into(),
            Attestation {
                expires_at: EXPIRY,
                signature: SIGNATURE.into(),
            },
        )]),
    };
    let leaf = grant("eu");
    assert!(p.verify(&leaf, CHILD, &digest, EXPIRY - 1).is_ok());
    assert!(p.verify(&leaf, CHILD, &digest, EXPIRY).is_err());
    assert!(p.verify(&leaf, CHILD, &"0".repeat(64), 1).is_err());
    p.grants.insert(".".into(), grant("other"));
    assert!(p.verify(&leaf, CHILD, &digest, 1).is_err());
}

fn policy() -> serde_json::Value {
    json!({
        "format":"seikika.dataset-grants/1", "reader":"declared:example.org/reader",
        "revokedKeys": [], "grants":{".":grant("root")},
        "attestations": {".":{"expiresAt":EXPIRY,"signature":SIGNATURE}}
    })
}

#[test]
fn enrollment_rejects_key_aliases_revocation_and_untrusted_shape() {
    let mut p = policy();
    assert!(Policy::decode(p.to_string().as_bytes()).is_ok());
    p["revokedKeys"] = json!([KEY]);
    assert!(Policy::decode(p.to_string().as_bytes()).is_err());
    p["revokedKeys"] = json!([KEY.to_uppercase()]);
    assert!(Policy::decode(p.to_string().as_bytes()).is_err());
    let mut p = policy();
    p["grants"]["./sales"] = json!(grant("other"));
    p["attestations"]["./sales"] = p["attestations"]["."].clone();
    assert!(Policy::decode(p.to_string().as_bytes()).is_err());
    let mut p = policy();
    p["grants"]["."]["allowEverything"] = json!(true);
    assert!(Policy::decode(p.to_string().as_bytes()).is_err());
    assert!(Policy::decode(br#"{"format":1,"format":2}"#).is_err());
}

#[test]
fn independently_bounds_each_component_clock_and_grant() {
    let g = grant("root");
    let mut id = super::super::wire::Identity {
        id: "test".into(),
        issuer: "root".into(),
        scope: "engineering".into(),
        state: super::super::wire::State::new("tree:a").unwrap(),
        created_at: EXPIRY - 6,
    };
    assert!(g.identity(&id, EXPIRY - 1, 5).is_ok());
    assert!(g.identity(&id, EXPIRY - 1, 4).is_err());
    assert!(g.identity(&id, EXPIRY, 20).is_err());
    assert!(g.identity(&id, EXPIRY - 7, 20).is_err());
    id.scope = "other".into();
    assert!(g.identity(&id, EXPIRY - 1, 20).is_err());
}

#[test]
fn delegated_rows_require_an_exact_roster_and_fixed_mapping_inputs() {
    let g = grant("root");
    let mut s = InputSnapshot::default();
    assert!(g.rows(&s).is_err());
    s.records.push(Record {
        connector: "api".into(),
        kind: "project".into(),
        external_id: "project:x".into(),
        observed_at: None,
        data: json!({"name":"x","score":5}),
    });
    assert!(g.rows(&s).is_ok());
    s.records.push(s.records[0].clone());
    assert!(g.rows(&s).is_err());
    s.records.pop();
    for data in [
        json!({"name":"y","score":5}),
        json!({"name":"x","score":5,"private":true}),
        json!({"name":"x"}),
        json!({"name":"x","different":5}),
    ] {
        s.records[0].data = data;
        assert!(g.rows(&s).is_err());
    }
}
