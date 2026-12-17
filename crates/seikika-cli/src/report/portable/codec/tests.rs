use super::*;
use serde_json::json;

fn packet() -> Value {
    json!({
        "format": "seikika.observations/1", "requires": [], "extensions": {},
        "scope":"team-a", "portal":"example", "connector":"tests", "issuer":"ci",
        "id":"capture-1", "attempt":"run-15",
        "state":{"scheme":"sql", "value":"db:tx#4"},
        "task":"a".repeat(64), "artifact":"b".repeat(64),
        "procedure":"coverage.v1", "observed":1800000000,
        "records":[{"kind":"crate","externalId":"core","observed":1800000000,"data":{"hits":2}}]
    })
}

fn check(value: &Value) -> Result<Packet, String> {
    decode(value.to_string().as_bytes())
}

#[test]
fn optional_metadata_survives_roundtrip_without_relying_on_the_git_scheme() {
    let mut v = packet();
    v["extensions"]["vendor.more"] =
        json!({"a":[true, false, null, -9007199254740991i64, 9007199254740991u64]});
    for scheme in ["git", "tree", "image", "window", "sql", "publication"] {
        v["state"]["scheme"] = json!(scheme);
        let p = check(&v).unwrap();
        assert_eq!(serde_json::to_value(p).unwrap(), v);
    }
}

#[test]
fn json_keys_that_look_like_serde_markers_are_literal() {
    let raw = packet().to_string().replace(
        r#""hits":2"#,
        r#""$serde_json::private::RawValue":"{\"hits\":9}""#,
    );
    let p = decode(raw.as_bytes()).unwrap();
    assert_eq!(
        p.records[0].data["$serde_json::private::RawValue"],
        r#"{"hits":9}"#
    );
    assert!(p.records[0].data.get("hits").is_none());
}

#[test]
fn only_supported_semantics_can_be_consumed() {
    let mut v = packet();
    v["state"]["scheme"] = json!("stream");
    assert!(check(&v).unwrap_err().contains("unsupported"));
    v["state"]["scheme"] = json!("tree");
    v["requires"] = json!(["clock"]);
    assert!(!check(&v).unwrap_err().contains("unsupported"));
    v["extensions"]["clock"] = json!(true);
    assert!(check(&v).unwrap_err().contains("unsupported"));
    v["requires"] = json!(["clock", "clock"]);
    assert!(!check(&v).unwrap_err().contains("unsupported"));
    assert!(
        decode(br#"{"format":"seikika.observations/7"}"#)
            .unwrap_err()
            .contains("unsupported")
    );
}

#[test]
fn malformed_observations_cannot_claim_completeness() {
    let mut v = packet();
    let copy = v["records"][0].clone();
    v["records"].as_array_mut().unwrap().push(copy);
    assert!(check(&v).is_err());
    v["records"][1]["kind"] = json!("library");
    assert!(check(&v).is_ok());
    for (pointer, bad) in [
        ("/state", json!(["git", "revision"])),
        ("/records/0", json!(["crate", "core", 1, {}])),
        ("/records/0/data", json!([])),
        ("/records/0/externalId", json!("core\u{7f}")),
        ("/records/0/observed", json!(1800000001)),
        ("/records/0/observed", json!(0)),
        ("/state/value", json!("🦀".repeat(257))),
        ("/issuer", json!("x".repeat(129))),
        ("/connector", json!(".tests")),
        ("/state/scheme", json!("")),
        ("/procedure", json!("two words")),
        ("/requires", json!({})),
        ("/extensions", json!({"!":0})),
        ("/task", json!("A".repeat(64))),
        ("/artifact", json!("a".repeat(63))),
        ("/records", json!([])),
    ] {
        let mut bad_packet = v.clone();
        *bad_packet.pointer_mut(pointer).unwrap() = bad;
        assert!(check(&bad_packet).is_err(), "{pointer}");
    }
    v["records"][0]["decision"] = json!(true);
    assert!(check(&v).is_err());
}

#[test]
fn reject_invalid_numeric_spellings_unicode_and_duplicate_keys_before_mapping() {
    let raw = packet().to_string();
    for invalid in [
        r#"2,"hits":3"#,
        r#"{"n":0,"\u006e":1}"#,
        "-0",
        "2e0",
        "2.0",
        "9007199254740992",
        "-9007199254740992",
        r#""\ud801""#,
    ] {
        let text = raw.replace(r#""hits":2"#, &format!(r#""hits":{invalid}"#));
        assert!(decode(text.as_bytes()).is_err(), "{invalid}");
    }
    assert!(decode(format!("\u{feff}{raw}").as_bytes()).is_err());
    assert!(decode(format!("{raw}{{}}").as_bytes()).is_err());
    assert!(decode(&[0xff]).is_err());
}

#[test]
fn reject_deep_inputs_even_inside_optional_extensions() {
    let mut v = packet();
    let mut nested = Value::Null;
    for _ in 0..46 {
        nested = Value::Array(vec![nested]);
    }
    v["extensions"]["unknown"] = nested.clone();
    assert!(check(&v).is_ok());
    v["extensions"]["unknown"] = Value::Array(vec![nested]);
    assert!(check(&v).is_err());
}

#[test]
fn check_encoding_before_format_and_format_before_requirements() {
    for invalid in [
        r#"{}"#,
        r#"{"format":""}"#,
        r#"{"format":42}"#,
        r#"{"format":"other","x":1.1}"#,
    ] {
        assert!(
            !decode(invalid.as_bytes())
                .unwrap_err()
                .contains("unsupported")
        );
    }
    let mut v = packet();
    v["requires"] = json!(["unknown"]);
    v["extensions"]["unknown"] = Value::Null;
    v["issuer"] = Value::Null;
    assert!(!check(&v).unwrap_err().contains("unsupported"));
}

#[test]
fn bounded_frame_includes_json_whitespace() {
    let mut frame = packet().to_string().into_bytes();
    frame.resize(32 * 1024 * 1024, b' ');
    assert!(decode(&frame).is_ok());
    frame.push(b' ');
    assert!(decode(&frame).is_err());
}

#[test]
fn control_files_use_the_same_json_rules_without_a_packet_header() {
    assert_eq!(strict(br#"{"ttl":9}"#).unwrap(), json!({"ttl":9}));
    for bad in [
        r#"{"n":1,"n":2}"#,
        r#"[{"n":2.0}]"#,
        "9007199254740992",
        "{}{}",
    ] {
        assert!(strict(bad.as_bytes()).is_err());
    }
}
