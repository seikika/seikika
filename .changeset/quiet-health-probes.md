---
"seikika": patch
---

A health probe that succeeds is now logged and traced at debug level, because Kubernetes asks every second. `/healthz` and `/readyz` are still measured in `/metrics`, and a failed probe is still logged. Set `RUST_LOG=info,seikika_api::http_trace=debug` to see every probe. A portal without a database that cannot write its state directory now says which directory, and that `SEIKIKA_STATE_DIR` changes it.
