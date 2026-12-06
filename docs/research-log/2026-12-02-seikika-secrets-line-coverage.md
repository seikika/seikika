---
date: 2026-12-02
pr: 312
commit: 7b25d4d3c8
---

# seikika-secrets line coverage

On the tip that records [D01M8T6JWZXH1X82H31Q5XWYMHC](../decisions/D01M8T6JWZXH1X82H31Q5XWYMHC.md), `python3 scripts/rust_coverage.py` (Rust 1.97.0 `llvm-cov`, `cargo test --locked -p seikika-secrets --lib --no-default-features`) reported 68% lines and 166 uncovered. Five tests failed on that binary before any production edit:

- `backends::file::tests::logical_name_cannot_escape_the_secrets_directory` — `FileBackend::get` read a file outside the secrets directory when the logical name was an absolute path.
- `config::tests::empty_secrets_dir_is_not_a_file_root` — an empty `SEIKIKA_SECRETS_DIR` was stored as `File { dir: Some("") }`.
- `config::tests::configured_env_backend_stays_ahead_of_the_mounted_directory` — with `SEIKIKA_SECRETS_CONFIG` listing env and `SEIKIKA_SECRETS_DIR` set, the file backend was inserted first and its value beat the env value.
- `resolver::tests::uri_lookup_skips_a_backend_with_no_credentials` — a `file:` lookup stopped on a file backend error whose message was `no VAULT_TOKEN / SEIKIKA_VAULT_TOKEN`.
- `resolver::tests::uri_lookup_uses_the_next_file_backend_after_an_error` — a `file:` lookup stopped on `unreadable` instead of using the next file backend.

`decode("tq==")` is `[182]`, not `b"M"`, so a lowercase base64 fixture was corrected to the RFC 4648 vectors and the decoder was left as it was. `resolve_config` still turns a required miss, null, and a non-object into `{}`. After rejecting a logical name that is not one normal directory entry, treating an empty secrets directory as unset, inserting a mounted directory after an env backend, and continuing a URI lookup past a missing-credential error, the same command reported 100% lines and 0 uncovered.
