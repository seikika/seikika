---
date: 2026-11-30
pr: 243
commit: 5058567379
---

# Review a configuration claim through its consumer

Added prompts to Definition, Measurement and Conformance in the [community rubric](https://github.com/seikika/seikika/blob/6432b64379cdade9061b2509f4038640b6abd973/sites/good-standard-bad-standard/scoring/rubric.json). The [Expo exercise](https://github.com/seikika/seikika/blob/6432b64379cdade9061b2509f4038640b6abd973/sites/good-standard-bad-standard/src/pages/compatibility.astro) asks a reviewer to judge the original pass-through claim before opening the consumer observations. The scored criteria, eight-point denominator and ten previously adjudicated calibration cases retain their v1 meanings.

From a Linux checkout of Seikika based on `84da1163`, ran `node packages/pnpm-expo/tests/app-scope.mjs` with the source-built CLI and Workspace connector. The [replay](../../packages/pnpm-expo/tests/app-scope.mjs) creates two real app files, includes the package and checks the IDs in the report. Both apps appeared with broad globs. Narrowing only the package setting still returned both. Narrowing the connector setting returned mobile alone with either package value. Repeated the replay with the package from `009e61ac` and the same binaries. It returned identical IDs. Substituting the historical description’s mobile-only prediction for the package-only run made the assertion fail on the extra tablet ID.

A fresh agent reviewer saw the historical description, the two app paths and the review prompts before seeing the observations or answer. It predicted mobile alone under the advertised contract and judged the behavioral evidence unknown. On seeing the first three observations it revised the pass-through judgment to contrary and pointed out that the connector-only configuration still needed exercising. The fourth run tested that case. This records one reviewer using the prompts. Measuring their effect on reviewer accuracy would require a comparison group.
