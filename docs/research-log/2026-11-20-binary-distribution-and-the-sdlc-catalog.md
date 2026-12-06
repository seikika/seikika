---
date: 2026-11-20
commit: fd90def2d8
---

# Binary distribution and the SDLC catalog

**Context:** D87, Q16

dist (README, attestations, changelog), aqua (cosign and SLSA), mise (backends, aqua, mise.lock), npm platform packages (secondary), WASI 0.2 and Extism's component-model position, zizmor and actionlint install docs. `portal/sdlc/` declares 4 layers and 26 stages, read by the new `data` source; 4 stages assessed against `sdlc-stage-quality`

**Notes:** dist's latest release found is 0.30 (Sep 2025). The catalog's first run: maintainer/release, package-author/package and package-author/distribute missing; both build-connector stages partial. CI rebuilds OpenFGA, actionlint and fga from source and has no Rust cache (assessment of maintainer/build)
