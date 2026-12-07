//! A portal manifest file, as `seikika validate` reads it: parse the YAML, then run the schema,
//! typed-model and cross-reference checks (which compile its CEL). Must not panic, whatever the
//! text.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(document) = serde_norway::from_str::<serde_json::Value>(text) else {
        return;
    };
    let _ = seikika_model::validate_manifest(&document, "seikika.yaml");
});
