---
date: 2026-11-20
pr: 6
commit: 05c1bdb5ed
---

# YAML formatting

**Context:** D97

Yamark 0.6.1 (Rust, MIT, `posit-dev/yamark` tag `v0.6.1`) with `compact = true`. `yamark format --check` on this repo's 36 tracked `.yaml`/`.yml` files: 8 ms once they are at the fixed point. The first format pass is not idempotent (8 files); the second pass is, and `--check` accepts it. Parsed `portal/seikika.yaml` is unchanged under PyYAML. `seikika validate` and `seikika derive` on the reference portal match `expected/` byte for byte; `seikika test` is 20/20 there (OpenFGA was not installed, so the `.fga.yaml` model test did not run), 5/5 on the starter, 9/9 on the github-actions package, and 98/98 on `portal`. `seikika assess check` stayed fresh. `tools/reference.py --check` and `tools/validate.py` pass after dropping PyYAML's YAML 1.1 timestamp resolver (`yaml.safe_load("reviewed: 2026-09-02")` is a `datetime.date`; serde_norway and Yamark keep a string). `scripts/validate-parity.py` is 25/25 when `validate.py` can import its loader; `python -I` does not put the script directory on `sys.path`, so the loader is loaded by file path. actionlint is clean on the workflows Yamark touches. `dist plan` rejects a reformatted `release.yml`, so that file stays dist's bytes (D98). Published timings (Yamark's site, secondary; the host 404'd and the numbers are in the tag's website sources): 4 MB YAML 79 ms vs yamlfmt 184 ms vs dprint 1.0 s vs Prettier 18.7 s. `crates/seikika-model/schema/*.json` was not rewritten

**Notes:** Yamark unquotes a timestamp because YAML 1.2 core schema has no timestamp type. Leaving the quotes would fail `--check`
