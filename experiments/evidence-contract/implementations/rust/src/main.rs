//! Independent draft 0 profile for the interoperability driver.
//! Each input line asks to sign one shard or admit a batch under a trusted plan and policy.

use base64::prelude::*;
use ring::{digest, signature};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, BufRead, Write};

const MAX_BODY: usize = 1_048_576;
const MAX_INTEGER: u64 = (1 << 53) - 1;
// RFC 8410 Ed25519 SubjectPublicKeyInfo header preceding the 32 raw key bytes.
const SPKI_HEADER: &[u8] = b"\x30\x2a\x30\x05\x06\x03\x2b\x65\x70\x03\x21\x00";

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    Produce {
        plan: Value,
        index: usize,
        captured: u64,
        rows: Vec<Row>,
        extensions: BTreeMap<String, String>,
        #[serde(rename = "privateKey")]
        private_key: String,
    },
    Read {
        plan: Value,
        policy: Policy,
        packets: Vec<Packet>,
    },
}

#[derive(Deserialize)]
struct Plan {
    minor: u64,
    scope: [String; 6],
    mode: String,
    parts: Vec<Part>,
}

#[derive(Deserialize)]
struct Part {
    producer: String,
    measurement: String,
    ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Policy {
    minor: u64,
    now: u64,
    max_age: u64,
    trust: Vec<Grant>,
}

#[derive(Deserialize)]
struct Grant {
    scope: [String; 6],
    producer: String,
    modes: Vec<String>,
    key: String,
}

// An untagged struct variant accepts only an object, never a positional array.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Packet {
    Signed { body: String, signature: String },
}

// Struct declaration order is wire order. Only extension keys are sorted.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Body {
    version: [u64; 2],
    requires: [(); 0],
    intent: String,
    index: usize,
    status: String,
    captured: u64,
    rows: Vec<Row>,
    extensions: BTreeMap<String, String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: String,
    at: u64,
    value: Option<u8>,
}

fn bind(mut plan: Value) -> Option<(Plan, String)> {
    // Hash the complete input before projecting the fields used for admission.
    plan.sort_all_objects();
    let mut digest = digest::Context::new(&digest::SHA256);
    digest.update(b"seikika-trial\n");
    digest.update(&serde_json::to_vec(&plan).ok()?);
    let plan: Plan = serde_json::from_value(plan).ok()?;
    if plan.minor > 2
        || !matches!(
            plan.mode.as_str(),
            "observe" | "upsert" | "snapshot" | "delete"
        )
    {
        return None;
    }
    Some((plan, hex::encode(digest.finish())))
}

fn label(s: &str) -> bool {
    (1..=160).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":_.-".contains(&b))
}

impl Body {
    fn matches_part(&self, part: &Part, delete: bool, earliest: u64, latest: u64) -> bool {
        let mut missing: HashSet<_> = part.ids.iter().collect();
        (earliest..=latest).contains(&self.captured)
            && self.extensions.iter().all(|(k, v)| label(k) && label(v))
            && self.rows.iter().all(|row| {
                missing.remove(&row.id)
                    && (earliest..=self.captured).contains(&row.at)
                    && matches!((delete, row.value), (true, None) | (false, Some(0..=100)))
            })
            && missing.is_empty()
    }

    fn sign(&self, private_key: String) -> Option<Value> {
        let body = serde_json::to_string(self).ok()?;
        if body.len() > MAX_BODY {
            return None;
        }
        let der = BASE64_STANDARD.decode(private_key).ok()?;
        // Accept both PKCS#8 v1 (no public key) and v2.
        let key = signature::Ed25519KeyPair::from_pkcs8_maybe_unchecked(&der).ok()?;
        let signature = BASE64_STANDARD.encode(key.sign(body.as_bytes()));
        Some(json!({"ok": true, "body": body, "signature": signature}))
    }
}

impl Grant {
    fn verifies(&self, plan: &Plan, part: &Part, body: &[u8], sig: &[u8]) -> bool {
        if self.scope != plan.scope
            || self.producer != part.producer
            || !self.modes.contains(&plan.mode)
        {
            return false;
        }
        let Ok(der) = BASE64_STANDARD.decode(&self.key) else {
            return false;
        };
        let Some(key) = der.strip_prefix(SPKI_HEADER) else {
            return false;
        };
        signature::UnparsedPublicKey::new(&signature::ED25519, key)
            .verify(body, sig)
            .is_ok()
    }
}

fn read(plan: Plan, intent: String, policy: Policy, packets: Vec<Packet>) -> Option<Value> {
    if plan.minor > policy.minor || packets.len() != plan.parts.len() {
        return None;
    }
    let earliest = policy.now.saturating_sub(policy.max_age);
    let mut captures = HashMap::new();
    let mut bodies = BTreeMap::new();
    for Packet::Signed { body, signature } in packets {
        if body.len() > MAX_BODY || signature.len() != 88 {
            return None;
        }
        let shard: Body = serde_json::from_str(&body).ok()?;
        let part = plan.parts.get(shard.index)?;
        let sig: [u8; 64] = BASE64_STANDARD.decode(signature).ok()?.try_into().ok()?;
        if shard.version != [0, plan.minor]
            || shard.intent != intent
            || shard.status != "complete"
            || serde_json::to_string(&shard).ok()? != body
            || !shard.matches_part(
                part,
                plan.mode == "delete",
                earliest,
                policy.now.min(MAX_INTEGER),
            )
            || !policy
                .trust
                .iter()
                .any(|g| g.verifies(&plan, part, body.as_bytes(), &sig))
        {
            return None;
        }
        let group = (&part.producer, &part.measurement);
        if *captures.entry(group).or_insert(shard.captured) != shard.captured
            || bodies.insert(shard.index, body).is_some()
        {
            return None;
        }
    }
    Some(json!({"ok": true, "bodies": bodies.into_values().collect::<Vec<_>>() }))
}

fn handle(line: &[u8]) -> Option<Value> {
    match serde_json::from_slice(line).ok()? {
        Request::Produce {
            plan,
            index,
            captured,
            rows,
            extensions,
            private_key,
        } => {
            let (plan, intent) = bind(plan)?;
            let body = Body {
                version: [0, plan.minor],
                requires: [],
                intent,
                index,
                status: "complete".into(),
                captured,
                rows,
                extensions,
            };
            let part = plan.parts.get(index)?;
            if !body.matches_part(part, plan.mode == "delete", 0, MAX_INTEGER) {
                return None;
            }
            body.sign(private_key)
        }
        Request::Read {
            plan,
            policy,
            packets,
        } => {
            let (plan, intent) = bind(plan)?;
            read(plan, intent, policy, packets)
        }
    }
}

fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().split(b'\n') {
        let response = handle(&line?).unwrap_or_else(|| json!({"ok": false}));
        writeln!(out, "{response}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::{rand::SystemRandom, signature::KeyPair};

    fn packet_fixture() -> (Value, signature::Ed25519KeyPair) {
        let der = signature::Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let key = signature::Ed25519KeyPair::from_pkcs8(der.as_ref()).unwrap();
        let public = [SPKI_HEADER, key.public_key().as_ref()].concat();
        let scope = [
            "tenant",
            "portal",
            "component",
            "connector",
            "account",
            "kind",
        ];
        let plan = json!({
            "minor": 2, "scope": scope, "subject": "rev", "task": "a".repeat(64),
            "delivery": "run-1", "generation": 1, "mode": "snapshot", "drops": [],
            "parts": [{"producer": "worker", "measurement": "job-1", "ids": ["a"]}]
        });
        let request = json!({
            "op": "produce", "plan": plan, "index": 0, "captured": 100,
            "rows": [{"id": "a", "value": 100, "at": 40}], "extensions": {"z":"y","a":"x"},
            "privateKey": BASE64_STANDARD.encode(der.as_ref())
        });
        let mut packet = handle(request.to_string().as_bytes()).unwrap();
        packet.as_object_mut().unwrap().remove("ok");
        let grant = json!({
            "scope": scope, "producer": "worker", "modes": ["snapshot"],
            "key": BASE64_STANDARD.encode(public)
        });
        let policy = json!({"now": 100, "maxAge": 60, "minor": 2, "trust": [grant]});
        (
            json!({"op": "read", "plan": plan, "policy": policy, "packets": [packet]}),
            key,
        )
    }

    #[test]
    fn admits_time_boundaries_only_with_the_bound_plan_and_grant() {
        let (request, _) = packet_fixture();
        let original = &request["packets"][0]["body"];
        assert_eq!(
            handle(request.to_string().as_bytes()),
            Some(json!({"ok": true, "bodies": [original]}))
        );
        for (path, change) in [
            (
                "/packets/0/signature",
                json!(BASE64_STANDARD.encode([0; 64])),
            ),
            ("/plan/delivery", json!("run-2")),
            ("/policy/trust/0/scope/4", json!("other")),
            ("/policy/trust/0/modes", json!(["observe"])),
            ("/policy/maxAge", json!(59)),
            ("/policy/now", json!(99)),
        ] {
            let mut changed = request.clone();
            *changed.pointer_mut(path).unwrap() = change;
            assert!(handle(changed.to_string().as_bytes()).is_none(), "{path}");
        }
    }

    #[test]
    fn genuine_signatures_cannot_authorize_noncanonical_bytes() {
        let (mut request, key) = packet_fixture();
        let original = request["packets"][0]["body"].as_str().unwrap();
        for body in [
            original.replace("\"value\":100", "\"value\":1e2"),
            original.replace("\"index\":0", "\"index\":0,\"index\":0"),
            original.replace("\"a\":\"x\",\"z\":\"y\"", "\"z\":\"y\",\"a\":\"x\""),
            format!("{original}\n"),
        ] {
            let sig = BASE64_STANDARD.encode(key.sign(body.as_bytes()));
            request["packets"][0] = json!({"body": body, "signature": sig});
            assert!(handle(request.to_string().as_bytes()).is_none(), "{body}");
        }
    }
}
