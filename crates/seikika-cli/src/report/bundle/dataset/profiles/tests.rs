use super::*;
use crate::install::hex;
use serde_json::json;

fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

#[test]
fn connector_rows_use_the_descriptors_source_and_keep_the_original_clock() {
    let row = json!({"type":"record","kind":"service","externalId":"service:api",
        "data":{"ratio":0.25,"owner":null,"needs":["service:db"]},
        "observed_at":"2026-02-28T01:02:03.250Z"});
    let second = json!({"type":"record","kind":"service","externalId":"service:db","data":{}});
    let input = format!("{row}\r\n{second}");
    let rows = read_records("inventory", input.as_bytes()).unwrap();
    assert_eq!(rows[0].connector, "inventory");
    assert_eq!(rows[0].data, row["data"]);
    assert_eq!(rows[0].observed_at.as_deref(), row["observed_at"].as_str());
    assert!(rows[1].observed_at.is_none());
    let output = records(&[&rows[0], &rows[1]]).unwrap();
    assert_eq!(
        String::from_utf8(output).unwrap(),
        format!("{row}\n{second}\n")
    );
    assert!(read_records("inventory", b"").unwrap().is_empty());
}

#[test]
fn cannot_import_a_command_or_sneak_in_a_second_source() {
    let row = json!({"type":"record","kind":"service","externalId":"service:api","data":{}});
    for (field, value) in [
        ("type", json!("delete")),
        ("kind", json!("?")),
        ("externalId", json!("api")),
        ("data", json!([])),
        ("observed_at", Value::Null),
        ("observed_at", json!("2026-02-30T01:02:03Z")),
        ("observed_at", json!("2026-02-28T01:02:03+05:00")),
        ("command_id", json!("cmd_1")),
        ("x_command", json!("run")),
        ("connector", json!("admin")),
    ] {
        let mut bad = row.clone();
        bad[field] = value;
        assert!(read_records("inventory", &bytes(&bad)).is_err(), "{field}");
    }
    let duplicate = row.to_string().replace("{}", r#"{"x":1,"\u0078":2}"#);
    for bad in [
        duplicate,
        format!("{row}\n\n"),
        format!("{row}\n[]"),
        format!("{row}\n{{"),
    ] {
        assert!(read_records("inventory", bad.as_bytes()).is_err());
    }
}

#[test]
fn native_profile_keeps_nulls_and_requires_every_metadata_key() {
    let value = json!({"entity":"service:api","field":"tier","value":null,
        "revision":7,"author":"user:one","reason":null,"at":"2026-02-28T01:02:03Z"});
    let rows = read_native(&bytes(&value)).unwrap();
    assert_eq!(rows[0].revision, 7);
    assert_eq!(rows[0].author.as_deref(), Some("user:one"));
    assert_eq!(strict(&native(&rows).unwrap()).unwrap(), value);
    for field in value.as_object().unwrap().keys() {
        let mut missing = value.clone();
        missing.as_object_mut().unwrap().remove(field);
        assert!(read_native(&bytes(&missing)).is_err(), "{field}");
    }
    assert!(read_native(b"").unwrap().is_empty());
    assert!(read_native(b"[]").is_err());
}

#[test]
fn reviews_round_trip_without_positional_public_fields() {
    let input = json!({"files":[["local.yaml",{"entity":"service:api"}]],
        "quotes":{"local.yaml":["quote changed"]},"qualified":{"quality":["human"]}});
    let encoded = assessments(&input).unwrap();
    let mut wire = strict(&encoded).unwrap();
    assert_eq!(
        wire,
        json!({"documents":[{"path":"local.yaml","document":{"entity":"service:api"}}],
        "quoteProblems":{"local.yaml":["quote changed"]},"qualifiedAssessors":{"quality":["human"]}})
    );
    assert_eq!(read_assessments(&encoded).unwrap(), input);
    wire["documents"][0] = input["files"][0].clone();
    assert!(read_assessments(&bytes(&wire)).is_err());
}

#[test]
fn do_not_collapse_duplicate_assessor_ids_or_paths() {
    let mut wire = json!({"documents":[],"quoteProblems":{},"qualifiedAssessors":{"r":["a","a"]}});
    assert!(read_assessments(&bytes(&wire)).is_err());
    wire["qualifiedAssessors"] = json!({});
    wire["documents"] = json!([{"path":"a","document":{}},{"path":"a","document":{}}]);
    assert!(read_assessments(&bytes(&wire)).is_err());
}

fn frozen() -> Value {
    let report = r#"{ "portal":"Child", "catalog":{}, "scorecards":{}, "scores":{} }"#;
    json!({"child":{"binding":"a".repeat(64),"digest":"b".repeat(64),"report":report,
        "reportSha256":hex(report.as_bytes()),"acceptedAt":10,"confirmedAt":15,
        "commit":null,"resets":2,"tokenExpires":null}})
}

#[test]
fn receipts_preserve_distinct_transport_and_report_digests() {
    let source = frozen();
    let encoded = publications(&source).unwrap();
    let wire = strict(&encoded).unwrap();
    let row = &wire["reports"][0];
    assert_eq!(row["source"], "child");
    assert_eq!(row["transportSha256"], source["child"]["digest"]);
    assert!(row.get("digest").is_none());
    assert_eq!(row["report"], source["child"]["report"]);
    assert_eq!(read_publications(&encoded).unwrap(), source);
}

#[test]
fn reject_duplicate_source_keys_bad_embedded_json_and_missing_receipt_fields() {
    let wire = strict(&publications(&frozen()).unwrap()).unwrap();
    let row = &wire["reports"][0];
    let duplicate = json!({"reports":[row,row]});
    assert!(read_publications(&bytes(&duplicate)).is_err());
    for key in row.as_object().unwrap().keys() {
        let mut missing = wire.clone();
        missing["reports"][0].as_object_mut().unwrap().remove(key);
        assert!(read_publications(&bytes(&missing)).is_err(), "{key}");
    }
    for bad in [r#"{"x":1,"x":2}"#, "[1]", "{"] {
        let mut changed = wire.clone();
        changed["reports"][0]["report"] = json!(bad);
        changed["reports"][0]["reportSha256"] = json!(hex(bad.as_bytes()));
        assert!(read_publications(&bytes(&changed)).is_err());
    }
}

#[test]
fn a_structured_payload_cannot_become_a_scalar_during_decoding() {
    let payload = json!({"$serde_json::private::RawValue":"false"});
    let row = json!({"entity":"service:api","field":"input","value":payload,
        "revision":1,"author":null,"reason":null,"at":null});
    let values = read_native(&bytes(&row)).unwrap();
    assert_eq!(values[0].value, payload);
    let wire = json!({"documents":[{"path":"r","document":{"nested":payload}}],
        "quoteProblems":{"r":[]},"qualifiedAssessors":{}});
    assert!(read_assessments(&bytes(&wire)).is_err());
    let mut published = strict(&publications(&frozen()).unwrap()).unwrap();
    let report = json!({"portal":"Child","nested":payload}).to_string();
    published["reports"][0]["report"] = json!(report);
    published["reports"][0]["reportSha256"] = json!(hex(report.as_bytes()));
    assert!(read_publications(&bytes(&published)).is_err());
}

#[test]
fn a_package_path_can_cover_distinct_rubrics_for_one_definition() {
    let files = json!({"files":[
        ["package:sha/reviews.json#Rule:quality", {"rubric":"code"}],
        ["package:sha/reviews.json#Rule:quality", {"rubric":"writing"}]],
        "quotes":{},"qualified":{}});
    assert_eq!(
        read_assessments(&assessments(&files).unwrap()).unwrap(),
        files
    );
}

#[test]
fn cannot_publish_a_row_beyond_the_reader_depth_limit() {
    let mut value = Value::Null;
    for _ in 0..64 {
        value = json!([value]);
    }
    let row = NativeValue {
        entity: "service:api".to_owned(),
        field: "metadata".to_owned(),
        value,
        revision: 5,
        author: None,
        at: None,
        reason: None,
    };
    assert!(native(&[row]).is_err());
}

#[test]
fn refuse_lossy_review_and_receipt_conversions() {
    let reviews = json!({"files":[],"quotes":{},"qualified":{},"requiredMeaning":true});
    assert!(assessments(&reviews).is_err());
    let mut receipts = frozen();
    receipts["child"]["requiredMeaning"] = json!(true);
    assert!(publications(&receipts).is_err());
}

#[test]
fn refuse_nonportable_records_before_publication() {
    let row = Record {
        connector: "inventory".into(),
        kind: "service".into(),
        external_id: "service:api".into(),
        data: json!({}),
        observed_at: Some("2026-03-21T03:00:00+03:00".into()),
    };
    assert!(records(&[&row]).is_err());
}
