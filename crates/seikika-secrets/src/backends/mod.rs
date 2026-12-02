//! Secret backend implementations.

mod env;
mod file;

#[cfg(feature = "aws")]
pub mod aws;
#[cfg(feature = "azure")]
pub mod azure;
#[cfg(feature = "gcp")]
pub mod gcp;
#[cfg(feature = "vault")]
pub mod vault;

pub use env::EnvBackend;
pub use file::FileBackend;

use crate::bytes::SecretBytes;
use crate::error::SecretError;

/// A source of secret values keyed by logical name (`github-app-private-key`).
pub trait SecretBackend: Send + Sync {
    fn name(&self) -> &'static str;
    fn get(&self, logical: &str) -> Result<Option<SecretBytes>, SecretError>;
}

/// Apply an optional logical→provider map, then fall back to the logical name.
pub(crate) fn mapped<'a>(
    map: &'a std::collections::BTreeMap<String, String>,
    logical: &'a str,
) -> &'a str {
    map.get(logical).map(String::as_str).unwrap_or(logical)
}

#[cfg(test)]
mod tests {
    use super::mapped;
    use std::collections::BTreeMap;

    #[test]
    fn mapped_name_or_the_logical_name() {
        let mut map = BTreeMap::new();
        assert_eq!(
            mapped(&map, "github-app-private-key"),
            "github-app-private-key"
        );
        map.insert(
            "github-app-private-key".into(),
            "seikika-github-app-pem".into(),
        );
        assert_eq!(
            mapped(&map, "github-app-private-key"),
            "seikika-github-app-pem"
        );
        assert_eq!(mapped(&map, "other"), "other");
    }
}
