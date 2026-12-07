//! Carry Seikika report publications through DX custom tables.
//!
//! A fitting between two tools, not part of the box: Seikika knows nothing of DX, and DX knows
//! nothing of Seikika. DX custom tables are Postgres tables in the `custom` schema of a DX Data
//! Cloud database (<https://docs.getdx.com/custom-tables/>). Two Seikika capabilities do the hard
//! parts: [portal identity](../../docs/design/portal-identity.md) says who published a report,
//! and the tables' [schema contract](../../docs/design/schema-contracts.md), built in here, keeps
//! the database usable while its clients upgrade at different times.
//!
//! One binary, three ways to run it (docs/design/dx-proxy.md):
//!
//! - **Direct**: a CI job holds a DX DB user's connection string and writes itself.
//! - **Serve**: one service holds the credential; CI jobs present OIDC ID tokens instead.
//! - **Client**: the same commands, sent to that service with `--url`.

/// The CI side of the proxy: requests carrying the job's OIDC ID token.
pub mod client;
/// The tables' schema contract, built into the binary.
pub mod contract;
/// DX's database: publish, read, audit, migrate and verify under the contract.
pub mod db;
/// Who the proxy serves: trusted issuers, publishers and readers.
pub mod policy;
/// A `report.json`'s publisher, key and the rows DX queries.
pub mod report;
/// The proxy's HTTP service.
pub mod serve;
