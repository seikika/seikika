---
date: 2026-12-09
---

# Reserve seikika-languages on crates.io before the release

- **Why:** #623 added `seikika-languages`, a new publishable crate. The #553 retrospective
  ([assessment](../../.seikika/release-retrospectives/assessments/release-learning/release/seikika/seikika/553.yaml))
  asks release maintainers to classify new crates and settle their first uploads before the next
  Version Packages merge. In #553 the Rust workflow stopped for two first uploads.
- **Why not upload the real crate now:** `cargo publish --dry-run -p seikika-languages` at
  `7f3dee5` fails with `could not find languages in seikika_model`. The crate pins `seikika-model`
  `0.9.0`, which was published before the `languages` module. It can only ship in lockstep
  with the next workspace version.
- **Why a reservation:** crates.io's trusted-publisher create handler loads the crate first
  ([`create.rs`](https://github.com/rust-lang/crates.io/blob/main/src/controllers/trustpub/github_configs/create.rs),
  `load_crate`), so a publisher can't be registered before the name exists.
  [`crate-index.ts`](../../scripts/release/crate-index.ts) `plan` counts a name as a first upload only
  when the index returns 404. A name with an earlier version is pending, and it publishes with OIDC.
- **Done:** with an owner's token, published `seikika-languages` `0.0.0` from an empty directory:
  no API, a `no_std` doc-only lib, MIT, and a README that links to the source. The dry run passed
  first. Registered GitHub config 42009 with `seikika/seikika`, `publish-crates.yml` and
  `crates-io-publish`, the same as `seikika-model`'s 37343. The index now serves `0.0.0`.
- **Checked:** the loop added to [RELEASING.md](../RELEASING.md#rust-crates-on-cratesio), run from the
  doc text, prints `1` for all 34 publishable members. Without a User-Agent the crates.io API refuses
  the request and the loop printed `0`; the documented command sends one.
- **Yanked later the same day:** the token has no yank scope (`cargo yank` → 403), so an owner
  yanked `0.0.0` on the website. The index then served it with `"yanked":true`, and config 42009 was
  still registered.
- **Not done:** no crate has crates.io's trusted-publishing-only setting (`trustpub_only` is false
  on all 34, the reservation included), although RELEASING.md says to keep the requirement enabled
  ([#635](https://github.com/seikika/seikika/issues/635)).
