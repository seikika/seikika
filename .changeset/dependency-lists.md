---
"seikika": minor
---

Every released binary holds the list of its Rust dependencies, which `cargo audit bin` and `syft` read. The container image has an SBOM attestation, which `docker buildx imagetools inspect` shows.
