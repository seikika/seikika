# Seikika Rust crates

These crates build the Seikika CLI, server, and first-party connectors. To work
on them, follow [Build and check Seikika](../npm/site/src/content/docs/start/run.md)
from the repository root.

| Crate | Responsibility |
| --- | --- |
| [seikika-api](seikika-api/README.md) | Serves a configured portal over HTTP and the Model Context Protocol (MCP). |
| [seikika-authz](seikika-authz/README.md) | Identifies callers and checks what they can access in a portal. |
| [seikika-capabilities](seikika-capabilities/README.md) | Holds documents, tool panels and workloads, which plug into the server without being part of it. |
| [seikika-cli](seikika-cli/README.md) | Builds the `seikika` command. |
| [seikika-connect](seikika-connect/README.md) | Defines how Seikika and connectors exchange records and commands. |
| [seikika-connect-core](seikika-connect-core/README.md) | Holds the connector control channel's rules without I/O, so the server and the browser sandbox run the same code. |
| [seikika-connect-wasm](seikika-connect-wasm/README.md) | Compiles the connector control channel's rules to WebAssembly for the connector sandbox. |
| [seikika-connector-assessments](seikika-connector-assessments/README.md) | Reads a portal's assessment files and the findings they raise; every portal runs it as `seikika-assessments`. |
| [seikika-connector-federation](seikika-connector-federation/README.md) | Finds the child portals a parent federates, in a checkout, from Git remotes or across a GitHub organization. |
| [seikika-connector-git-files](seikika-connector-git-files/README.md) | Reads catalog files from local checkouts or through the GitHub contents API. |
| [seikika-connector-github](seikika-connector-github/README.md) | Reads GitHub repositories, CODEOWNERS, apps, and installations. |
| [seikika-connector-cloudflare](seikika-connector-cloudflare/README.md) | Reads Workers deployments and version traffic splits. |
| [seikika-connector-argocd](seikika-connector-argocd/README.md) | Reads Argo CD applications and syncs one as a previewed, verified action. |
| [seikika-connector-http](seikika-connector-http/README.md) | Reads any JSON REST API from settings, about one component when someone looks or in full. |
| [seikika-connector-kubernetes](seikika-connector-kubernetes/README.md) | Reads a Kubernetes cluster's workloads and their pods with list access only, one entry per cluster. |
| [seikika-connector-port](seikika-connector-port/README.md) | Imports Port catalogs and delegates actions and workflows, one entry per installation. |
| [seikika-connector-backstage](seikika-connector-backstage/README.md) | Reads a Backstage software catalog through its Catalog REST API, one entry per deployment. |
| [seikika-connector-grafana](seikika-connector-grafana/README.md) | Reads Prometheus metrics and dashboard links through Grafana. |
| [seikika-connector-gitlab](seikika-connector-gitlab/README.md) | Reads projects and group membership from GitLab.com or a self-managed GitLab instance. |
| [seikika-connector-runner](seikika-connector-runner/README.md) | Runs configured local tools and feeds their results into Seikika. |
| [seikika-connector-scim](seikika-connector-scim/README.md) | Receives user and group changes from an identity provider over System for Cross-domain Identity Management (SCIM) 2.0 and sends them to Seikika. |
| [seikika-connector-singer](seikika-connector-singer/README.md) | Runs an unmodified Singer tap and translates its output into read-only records, keeping snapshot and cursor guarantees whatever the tap prints. |
| [seikika-connector-tokei](seikika-connector-tokei/README.md) | Counts lines of code, comments and blanks per language with the tokei library. |
| [seikika-derive](seikika-derive/README.md) | Turns a consistent snapshot of raw inputs into catalog entities, relations, and scores. |
| [seikika-exec](seikika-exec/README.md) | Runs Seikika self-service actions. |
| [seikika-expr](seikika-expr/README.md) | Checks and evaluates Common Expression Language (CEL) expressions for Seikika manifests and catalog queries. |
| [seikika-languages](seikika-languages/README.md) | Resolves a file to its language, the units that own it and the profile that checks it, from GitHub Linguist's rules and the portal's `languages:` section; feeds the reserved `Language` and `Unit` kinds. |
| [seikika-maintainer-facts](seikika-maintainer-facts/README.md) | Reports this repository's own maintainer facts (connector crates, docs pages, skills, schemas and design-doc conventions) for Seikika for Seikika; not released. |
| [seikika-meta-signals](seikika-meta-signals/README.md) | Prints the meta-scoring package's signals about a portal's own standards; a tool that also runs on its own. |
| [seikika-model](seikika-model/README.md) | Defines and validates the portal manifest, which is the configuration that tells Seikika what to collect, map, and check. |
| [seikika-org](seikika-org/README.md) | Runs organization scenarios: many portals composed in memory, with their federated vocabulary, scores and assertions. |
| [seikika-org-wasm](seikika-org-wasm/README.md) | Compiles the organization scenario harness to WebAssembly for the federation playground. |
| [seikika-secrets](seikika-secrets/README.md) | Resolves connector secret references when a portal runs. |
| [seikika-serve](seikika-serve/README.md) | Starts the server with every capability, its sign-in, storage and connectors; `seikika serve` calls it. |
| [seikika-store](seikika-store/README.md) | Stores raw connector records and values that Seikika manages. |
| [seikika-surface](seikika-surface/README.md) | Writes a surface: another product's API, served by its own program behind `/x/<name>/` and answered from `/v1` as each caller. |
| [seikika-surface-port](seikika-surface-port/README.md) | Serves Port catalog reads from a Seikika portal with caller authorization. |
| [seikika-surface-backstage](seikika-surface-backstage/README.md) | Answers Backstage's Catalog REST API from a portal, so Backstage frontends and clients read Seikika. |
| [seikika-telemetry](seikika-telemetry/README.md) | Sets up telemetry and exposes metrics. |
