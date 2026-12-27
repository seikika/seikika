//! Errors from secret backends and the resolver.

/// Failure talking to a backend or loading configuration. Missing secrets are `Ok(None)`, not errors.
#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error("secrets config: {0}")]
    Config(String),
    #[error("secret backend {backend}: {message}")]
    Backend {
        backend: &'static str,
        message: String,
    },
    #[error("secret {name} is required but unresolved")]
    Required { name: String },
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

impl SecretError {
    /// Construct a backend failure with a provider name and diagnostic message.
    pub fn backend(backend: &'static str, message: impl Into<String>) -> Self {
        Self::Backend {
            backend,
            message: message.into(),
        }
    }
}

/// Say on stderr that a placeholder in the configuration of `name`, a connector, a surface or a
/// notification channel, has no value.
pub fn warn_unresolved(name: &str, placeholder: &str, key: &str) {
    eprintln!("seikika: config of {name}: {placeholder} is not set; leaving `{key}` out");
}
