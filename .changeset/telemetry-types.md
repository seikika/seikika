---
"seikika": patch
---

The Rust crate `seikika-telemetry` no longer exposes types of the `prometheus` crate. The functions of `catalog` that returned an instrument are gone: record values with the `record_*` and `set_*` functions and read them with `metrics_text`. `TelemetryError::Prometheus` now holds the message.
