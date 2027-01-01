---
"seikika": minor
---

The standard CLI now runs SQL with bundled SQLite. For 0.22 DataFusion behavior, build with `--features datafusion-engine` and select `--engine datafusion`. Run `seikika sql --engines` to inspect the installation. The lightweight build runs queries and replay without the portal. Trusted executable adapters can evaluate physical tables with `--engine process`.

Run a SQL standard from a YAML file with `seikika sql --checks FILE`. Declare the expected subjects separately from the rules, inspect their source requirements with `--explain` and replay all decisions from a single private capture. External sources now reject more explicit failure and pagination signals.

The DX fitting now verifies the database certificate and hostname by default. If your connection URL omits `sslmode`, use the hostname on the certificate and set `sslrootcert` to your private CA file when needed. Explicit TLS modes still take precedence.
