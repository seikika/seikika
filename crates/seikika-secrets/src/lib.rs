//! Pluggable secret backends for Seikika connector `${secret:…}` resolution.
//!
//! See [docs/design/secret-vault.md]. Extends D55: placeholders stay unresolved until runtime.
//!
//! Backends (first hit wins): env (`SEIKIKA_SECRET_*`), then configured remotes (Vault KV, AWS
//! Secrets Manager, GCP Secret Manager, Azure Key Vault). Values stay in memory: there is no file
//! backend, because a mounted file is readable by every connector (D01M8VTR44WHRZXHKDKCWYZ7JP0).

pub mod b64;
pub mod backends;
pub mod bytes;
pub mod config;
pub mod error;
pub mod http;
pub mod resolver;

pub use backends::SecretBackend;
pub use bytes::SecretBytes;
pub use config::{BackendConfig, SecretsConfig};
pub use error::SecretError;
pub use resolver::{
    SecretResolver, global, resolve_config, resolve_value, resolver_from_env, set_global,
};

#[cfg(test)]
mod test_env;
