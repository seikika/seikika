---
date: 2026-12-03
pr: 356
commit: af3ab5be95
---

# Root assessment findings: voice, grain, waiver exits

[design/root-findings.md](../design/root-findings.md) (built since; see the entry above).

**Sources read** from their repositories, because most docs hosts are blocked here:
- *Software Engineering at Google*, ch. 20 and 22 (abseil.github.io);
- the Rust RFC README, PEP 1, KEP-0000, GitHub's delegated-bypass docs;
- exception schemas: Conftest, zizmor, Azure Policy, cargo-deny, cargo-audit, Trivy, OSV-Scanner, Snyk, Kyverno, NIST OSCAL and todo-or-die;
- OWASP SAMM, OpenSSF Scorecard and SLSA v1.2;
- axodotdev/cargo-dist at 932e1156 (v0.34.0 is the latest release).

**Secondary:** RFC 7282, the Tricorder papers (10% and 25% tiers), Cortex and Soundcheck exemptions, CMMI SCAMPI, ISO 19011, IAF MD 1, and the LLM batching papers (*Judged in Company*, *Batch Prompting*). All were read as search snippets or abstracts only.

**Measured:**
- `sdlc-stage-quality`: in 23 of 24 (layer, criterion) pairs, the stages of one layer got different verdicts.
- All 8 stages with an empty `checks:` list failed `executable-exit`. The 19 with checks split 12 pass, 6 fail and 1 unsure.
- 3 of 774 commits touched `.seikika/sdlc/stages/`, and all 27 stage assessments are fresh.
- `zizmor --offline` 1.32.0 on `release.yml`: 2 high `unpinned-images` and 3 medium `template-injection` findings. The high `excessive-permissions` finding the waiver cites is gone.
- The build jobs install dist with an unhashed `curl | sh`, while the plan job pins it by SHA-256.
- dist's own zizmor test config (`cargo-dist/tests/gallery/zizmor_testing_config.yml`) disables `template-injection` and `unpinned-images`.
- A scratch patch of `release.yml`, outside the repository, reported no zizmor findings. Through actionlint 1.7.12, shellcheck reports 8 notes on it against 4 on the current file. The extra ones are the unfinished install step's unused variables and the deliberately unquoted arguments. It was not run on GitHub's runners.
- `seikika assess check .seikika` lists `portal:acme` and `portal:repo` as missing `portal-quality` assessments.
