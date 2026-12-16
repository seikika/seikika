//! Transport-independent admission, including connector-opened work and native reports.
use seikika_connect::evidence::{Source, digest};
use serde_json::{Value, json};

const NOW: u64 = 100;
const AT: &str = "1970-01-01T00:01:30Z";

fn receipt(id: &str) -> Value {
    json!({"format":"seikika-evidence/v1","subject":"store/window","task":"inventory/v2",
        "producer":"integration","attempt":id,"observedAt":AT,"status":"completed",
        "records":[{"type":"record","kind":"item","externalId":id,"data":{"n":42}}]})
}

fn source(parts: &[Value], expected: &[&str]) -> Source {
    let parts = parts
        .iter()
        .enumerate()
        .map(|(i, r)| {
            json!({"path":i.to_string(),
        "producer":"integration","attempt":r["attempt"],"sha256":digest(r.to_string().as_bytes())})
        })
        .collect::<Vec<_>>();
    serde_json::from_value(
        json!({"component":".","connector":"warehouse","subject":"store/window",
        "task":"inventory/v2","maxAgeSeconds":60,"expected":{"item":expected},"parts":parts}),
    )
    .unwrap()
}

fn admit(parts: &[Value], ids: &[&str]) -> Result<Vec<Value>, String> {
    source(parts, ids).admit(&["item".into()], NOW, |key| {
        Ok(parts[key.parse::<usize>().unwrap()]
            .to_string()
            .into_bytes())
    })
}

#[test]
fn late_or_lost_pages_never_expose_partial_results() {
    let mut b = receipt("item:b");
    b["records"][0]["observed_at"] = json!("1970-01-01T00:01:10Z");
    let parts = [b, receipt("item:a")];
    let rows = admit(&parts, &["item:a", "item:b"]).unwrap();
    assert_eq!(rows[0]["externalId"], "item:a");
    assert_eq!(rows[0]["observed_at"], AT);
    assert_eq!(rows[1]["observed_at"], "1970-01-01T00:01:10Z");
    assert_eq!(
        rows,
        admit(&[parts[1].clone(), parts[0].clone()], &["item:b", "item:a"]).unwrap()
    );
    assert!(admit(&parts[..1], &["item:a", "item:b"]).is_err());
    assert!(admit(&parts, &["item:a", "item:b", "item:b"]).is_err());
    let s = source(&parts, &["item:a", "item:b"]);
    assert!(
        s.admit(&["item".into()], NOW, |k| if k == "0" {
            Ok(parts[0].to_string().into_bytes())
        } else {
            Err("missing page".into())
        })
        .is_err()
    );
    assert!(
        s.admit(&["other".into()], NOW, |_| panic!("reject before fetching"))
            .is_err()
    );
    let mut second = receipt("item:a");
    second["attempt"] = json!("next");
    assert!(admit(&[receipt("item:a"), second], &["item:a"]).is_err());
    assert!(admit(&[receipt("item:a"), receipt("item:a")], &["item:a"]).is_err());
}

#[test]
fn only_successful_reads_can_supply_fresh_records() {
    for (pointer, value) in [
        ("/status", json!("cancelled")),
        ("/subject", json!("different")),
        ("/producer", json!("wrong")),
        ("/task", json!("other")),
        ("/observedAt", json!("1970-01-01T00:01:41Z")),
        ("/records/0/type", json!("delete")),
        ("/records/0/kind", json!("other")),
        ("/records/0/data", json!(null)),
    ] {
        let mut r = receipt("item:a");
        *r.pointer_mut(pointer).unwrap() = value;
        assert!(admit(&[r], &["item:a"]).is_err(), "{pointer}");
    }
    for (field, value) in [
        ("command_id", "c1"),
        ("observed_at", "invalid"),
        ("observed_at", "1970-01-01T00:00:01Z"),
        ("observed_at", "1970-01-01T00:01:31Z"),
    ] {
        let mut r = receipt("item:a");
        r["records"][0][field] = json!(value);
        assert!(admit(&[r], &["item:a"]).is_err(), "{field}: {value}");
    }
}

#[test]
fn native_sarif_requires_explicit_evaluated_files_and_completed_runs() {
    let mut r = receipt("tool");
    r.as_object_mut().unwrap().remove("records");
    r["sarif"] = json!({"kind":"item","evaluated":["a.py","b.py"],
        "report":{"version":"2.1.0","runs":[{"results":[{"ruleId":"ruff/F401","message":{"text":"unused"},
        "locations":[{"physicalLocation":{"artifactLocation":{"uri":"b.py"},"region":{"startLine":3}}}]}]}]}});
    let ids = ["item:a.py", "item:b.py"];
    let rows = admit(std::slice::from_ref(&r), &ids).unwrap();
    assert_eq!(rows[0]["data"]["total"], 0);
    assert_eq!(rows[1]["data"]["active"], 1);
    assert_eq!(rows[1]["data"]["findings"][0]["rule"], "F401");
    for (field, value) in [
        ("results", json!(null)),
        ("results", json!([{}])),
        ("invocations", json!([{"executionSuccessful":false}])),
        ("invocations", json!([{}])),
    ] {
        let mut bad = r.clone();
        bad["sarif"]["report"]["runs"][0][field] = value;
        assert!(admit(&[bad], &ids).is_err(), "{field}");
    }
    for value in [
        json!([null]),
        json!([{}]),
        json!([{"kind":"external","status":"bad"}]),
    ] {
        let mut bad = r.clone();
        bad["sarif"]["report"]["runs"][0]["results"][0]["suppressions"] = value;
        assert!(admit(&[bad], &ids).is_err());
    }
    let mut multi = r.clone();
    let locations = &mut multi["sarif"]["report"]["runs"][0]["results"][0]["locations"];
    let other = json!({"physicalLocation":{"artifactLocation":{"uri":"a.py"}}});
    locations
        .as_array_mut()
        .unwrap()
        .extend([other.clone(), other]);
    for row in admit(std::slice::from_ref(&multi), &ids).unwrap() {
        assert_eq!(row["data"]["active"], 1);
    }
    multi["sarif"]["evaluated"] = json!(["b.py"]);
    assert!(admit(&[multi], &["item:b.py"]).is_err());
    r["sarif"]["evaluated"] = json!(["a.py"]);
    assert!(admit(&[r], &["item:a.py"]).is_err());
}

#[test]
fn a_remote_batch_requires_negotiation_and_validates_before_opening() {
    let r = receipt("item:a");
    let s = source(std::slice::from_ref(&r), &["item:a"]);
    let welcome = json!({"features":["open","batch_sequence"]});
    assert!(s.validate_binding("warehouse", &["item".into()]).is_ok());
    assert!(s.validate_binding("other", &["item".into()]).is_err());
    assert!(s.validate_binding("warehouse", &["other".into()]).is_err());
    assert!(
        s.opened(
            &json!({"features":["open"]}),
            &["item".into()],
            NOW,
            |_| panic!("unordered delivery must not fetch")
        )
        .is_err()
    );
    let bytes = r.to_string().into_bytes();
    let batch = s
        .opened(&welcome, &["item".into()], NOW, |_| Ok(bytes.clone()))
        .unwrap();
    let types = batch
        .iter()
        .map(|v| v["type"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(types, ["open", "record", "snapshot_complete", "complete"]);
    assert_eq!(batch[1]["observed_at"], AT);
    assert_eq!(batch[3]["status"], "succeeded");
    assert!(
        s.opened(&welcome, &["item".into()], NOW, |_| Ok(vec![]))
            .is_err()
    );
    assert!(
        s.opened(&json!({}), &["item".into()], NOW, |_| Ok(bytes.clone()))
            .is_err()
    );
}

#[test]
fn file_admission_stays_inside_the_staging_directory() {
    let dir = tempfile::tempdir().unwrap();
    let r = receipt("item:a");
    let s = source(std::slice::from_ref(&r), &["item:a"]);
    std::fs::write(dir.path().join("0"), r.to_string()).unwrap();
    assert_eq!(s.read(dir.path(), &["item".into()], NOW).unwrap().len(), 1);
    for name in [
        "../0",
        "/0",
        "nested/0",
        "C:\\0",
        "https://provider.invalid/0",
    ] {
        let mut plan = serde_json::to_value(&s).unwrap();
        plan["parts"][0]["path"] = json!(name);
        let bad: Source = serde_json::from_value(plan).unwrap();
        assert!(
            bad.read(dir.path(), &["item".into()], NOW)
                .unwrap_err()
                .contains("filename")
        );
    }
    #[cfg(unix)]
    {
        std::fs::rename(dir.path().join("0"), dir.path().join("outside")).unwrap();
        std::os::unix::fs::symlink("outside", dir.path().join("0")).unwrap();
        assert!(s.read(dir.path(), &["item".into()], NOW).is_err());
    }
}
