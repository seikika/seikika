---
date: 2026-11-30
pr: 229
commit: 97228e94de
---

# Standards package marketplace

Reviewed the fourteen manifests and their operator guides against the task, provenance and evidence patterns in Terraform Registry, GitHub Actions Marketplace and Artifact Hub. The [research and inventory audit](../audits/package-product-marketing.md) identifies the deciding evidence for each package and links to the sources behind the [publishing standard](../design/package-field-guides.md).

On Linux with the checkout's Seikika CLI, ran `seikika validate packages/NAME/tests`, `seikika test packages/NAME/tests` and `seikika report packages/NAME/tests --fixtures -o html` for every package. All 76 assertions passed. Inspected the report entities and captured fourteen screenshots from these fixture reports with Chromium. The Expo manifest's compatibility parameter was documented as selecting app paths, but its fragments never read it. The functional control is `config.expoApps` on the Workspace connector. This review verified local fixture results and inspected the package definitions. It did not measure independent reader comprehension.
