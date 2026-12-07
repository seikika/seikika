//! A connector's ingest body, as `POST /v1/ingest` reads it: parse the batch (a JSON array or
//! NDJSON), then validate and split it. Must not panic, whatever the bytes.
#![no_main]

use libfuzzer_sys::fuzz_target;
use seikika_connect_core::check;

fuzz_target!(|data: &[u8]| {
    let Ok(batch) = check::parse_batch(data) else {
        return;
    };
    for message in &batch {
        if message.get("type").and_then(|t| t.as_str()) == Some("register") {
            let _ = check::capability_warnings(message);
        }
    }
    let declared = ["service".to_owned(), "team".to_owned()];
    let _ = check::partition(batch, &declared);
});
