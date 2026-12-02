//! Chained secret resolver and connector-config placeholder expansion.

use std::sync::{Arc, OnceLock};

use serde_json::{Map, Value};

use crate::backends::{EnvBackend, FileBackend, SecretBackend};
use crate::bytes::SecretBytes;
use crate::config::{BackendConfig, SecretsConfig};
use crate::error::{SecretError, warn_unresolved};

#[cfg(feature = "remote")]
use crate::http::{SharedHttp, default_http};

/// Ordered list of backends; first `Some` wins.
pub struct SecretResolver {
    backends: Vec<Arc<dyn SecretBackend>>,
    refs: std::collections::BTreeMap<String, String>,
    required: bool,
}

impl Default for SecretResolver {
    fn default() -> Self {
        Self {
            backends: vec![Arc::new(EnvBackend::process())],
            refs: Default::default(),
            required: false,
        }
    }
}

/// Construct one configured backend; a file backend without a directory is skipped.
fn configured_backend(
    config: &BackendConfig,
    #[cfg(feature = "remote")] _http: &SharedHttp,
) -> Result<Option<Arc<dyn SecretBackend>>, SecretError> {
    let backend: Option<Arc<dyn SecretBackend>> = match config {
        BackendConfig::Env => Some(Arc::new(EnvBackend::process())),
        BackendConfig::File { dir } => dir
            .clone()
            .or_else(|| std::env::var("SEIKIKA_SECRETS_DIR").ok().map(Into::into))
            .map(|dir| Arc::new(FileBackend::new(dir)) as Arc<dyn SecretBackend>),
        #[cfg(feature = "vault")]
        BackendConfig::Vault {
            address,
            mount,
            prefix,
            map,
        } => {
            let address = vault_address(address)?;
            Some(Arc::new(crate::backends::vault::VaultBackend::from_config(
                address,
                mount.clone(),
                prefix.clone(),
                map.clone(),
                _http.clone(),
            )))
        }
        #[cfg(feature = "aws")]
        BackendConfig::AwsSecretsManager {
            region,
            endpoint,
            map,
        } => Some(Arc::new(
            crate::backends::aws::AwsSecretsManager::from_config(
                region.clone(),
                endpoint.clone(),
                map.clone(),
                _http.clone(),
            ),
        )),
        #[cfg(feature = "gcp")]
        BackendConfig::GcpSecretManager {
            project,
            endpoint,
            map,
        } => {
            let project = gcp_project(project)?;
            Some(Arc::new(
                crate::backends::gcp::GcpSecretManager::from_config(
                    project,
                    endpoint.clone(),
                    map.clone(),
                    _http.clone(),
                ),
            ))
        }
        #[cfg(feature = "azure")]
        BackendConfig::AzureKeyVault {
            vault_url,
            endpoint,
            map,
        } => Some(Arc::new(
            crate::backends::azure::AzureKeyVault::from_config(
                vault_url.clone(),
                endpoint.clone(),
                map.clone(),
                _http.clone(),
            ),
        )),
    };
    Ok(backend)
}

/// Choose the Vault address from the manifest, then the supported environment variables.
#[cfg(feature = "vault")]
fn vault_address(configured: &Option<String>) -> Result<String, SecretError> {
    configured
        .clone()
        .or_else(|| std::env::var("SEIKIKA_VAULT_ADDR").ok())
        .or_else(|| std::env::var("VAULT_ADDR").ok())
        .ok_or_else(|| SecretError::Config("vault backend needs address / VAULT_ADDR".into()))
}

/// Choose the GCP project from the manifest, then the supported environment variables.
#[cfg(feature = "gcp")]
fn gcp_project(configured: &Option<String>) -> Result<String, SecretError> {
    configured
        .clone()
        .or_else(|| std::env::var("SEIKIKA_GCP_SECRETS_PROJECT").ok())
        .or_else(|| std::env::var("GOOGLE_CLOUD_PROJECT").ok())
        .ok_or_else(|| {
            SecretError::Config(
                "gcp_secret_manager needs project / SEIKIKA_GCP_SECRETS_PROJECT".into(),
            )
        })
}

impl SecretResolver {
    /// Create a resolver that tries the supplied backends in order, with no refs or required flag.
    pub fn new(backends: Vec<Arc<dyn SecretBackend>>) -> Self {
        Self {
            backends,
            refs: Default::default(),
            required: false,
        }
    }

    /// Replace logical-name mappings with the supplied provider URI references.
    pub fn with_refs(mut self, refs: std::collections::BTreeMap<String, String>) -> Self {
        self.refs = refs;
        self
    }

    /// Set whether unresolved placeholders are errors during configuration expansion.
    pub fn with_required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Return whether unresolved placeholders fail configuration expansion.
    pub fn required(&self) -> bool {
        self.required
    }

    /// Build the configured backend chain, using environment defaults and an env fallback.
    ///
    /// Returns an error if a required provider setting or the shared HTTP client is unavailable.
    pub fn from_env_and_config(cfg: &SecretsConfig) -> Result<Self, SecretError> {
        let mut backends: Vec<Arc<dyn SecretBackend>> = Vec::new();
        #[cfg(feature = "remote")]
        let http = default_http()?;

        for backend in &cfg.backends {
            if let Some(backend) = configured_backend(
                backend,
                #[cfg(feature = "remote")]
                &http,
            )? {
                backends.push(backend);
            }
        }

        if backends.is_empty() {
            backends.push(Arc::new(EnvBackend::process()));
        }

        Ok(Self {
            backends,
            refs: cfg.refs.clone(),
            required: cfg.required,
        })
    }

    /// Resolve a logical name through its reference or the backend chain.
    ///
    /// Returns `None` when no backend has it, or the last hard backend error if none succeeds.
    pub fn get(&self, logical: &str) -> Result<Option<SecretBytes>, SecretError> {
        // Escape-hatch URI in refs or inline `scheme:…` logical names.
        let lookup = self
            .refs
            .get(logical)
            .map(String::as_str)
            .unwrap_or(logical);

        if let Some((scheme, rest)) = split_scheme(lookup) {
            return self.get_uri(scheme, rest);
        }

        let mut last_err: Option<SecretError> = None;
        for b in &self.backends {
            match b.get(logical) {
                Ok(Some(v)) => return Ok(Some(v)),
                Ok(None) => {}
                Err(e) => {
                    if !missing_credentials(&e) {
                        last_err = Some(e);
                    }
                }
            }
        }
        if let Some(e) = last_err {
            return Err(e);
        }
        Ok(None)
    }

    fn get_uri(&self, scheme: &str, rest: &str) -> Result<Option<SecretBytes>, SecretError> {
        let logical = format!("{scheme}:{rest}");
        let mut last_err: Option<SecretError> = None;
        for b in &self.backends {
            let result = match scheme {
                "gcp-sm" | "gcp" if b.name() == "gcp_secret_manager" => b.get(&logical),
                "aws-sm" | "aws" if b.name() == "aws_secrets_manager" => b.get(&logical),
                "vault" if b.name() == "vault" => b.get(&logical),
                "azure-kv" | "azure" if b.name() == "azure_key_vault" => b.get(&logical),
                "env" if b.name() == "env" => b.get(rest),
                "file" if b.name() == "file" => b.get(rest),
                _ => continue,
            };
            match result {
                Ok(Some(value)) => return Ok(Some(value)),
                Ok(None) => {}
                Err(err) => {
                    if !missing_credentials(&err) {
                        last_err = Some(err);
                    }
                }
            }
        }
        if let Some(err) = last_err {
            return Err(err);
        }
        Ok(None)
    }
}

fn missing_credentials(err: &SecretError) -> bool {
    let msg = err.to_string();
    msg.contains("no access token")
        || msg.contains("no VAULT_TOKEN")
        || msg.contains("no AZURE_KEY_VAULT_TOKEN")
}

fn split_scheme(s: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = s.split_once(':')?;
    match scheme {
        "gcp-sm" | "gcp" | "aws-sm" | "aws" | "vault" | "azure-kv" | "azure" | "env" | "file" => {
            Some((scheme, rest))
        }
        _ => None,
    }
}

static GLOBAL: OnceLock<SecretResolver> = OnceLock::new();

/// Install a process-wide resolver (idempotent: first call wins).
pub fn set_global(resolver: SecretResolver) -> Result<(), SecretResolver> {
    GLOBAL.set(resolver)
}

/// Clear is not supported on OnceLock; tests should build a local resolver.
pub fn global() -> &'static SecretResolver {
    GLOBAL.get_or_init(|| {
        let cfg = SecretsConfig::from_env().unwrap_or_default();
        SecretResolver::from_env_and_config(&cfg).unwrap_or_default()
    })
}

/// Reset helper for tests that need a fresh env-derived resolver — builds a local one instead.
pub fn resolver_from_env() -> Result<SecretResolver, SecretError> {
    SecretResolver::from_env_and_config(&SecretsConfig::from_env()?)
}

/// Resolve `${env:…}` / `${secret:…}` throughout a JSON value (objects and arrays).
pub fn resolve_value(
    connector: &str,
    value: &Value,
    resolver: &SecretResolver,
) -> Result<Value, SecretError> {
    match value {
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                match resolve_leaf(connector, k, v, resolver)? {
                    Some(resolved) => {
                        out.insert(k.clone(), resolved);
                    }
                    None => {
                        // omitted
                    }
                }
            }
            Ok(Value::Object(out))
        }
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for (i, v) in items.iter().enumerate() {
                let key = format!("[{i}]");
                if let Some(resolved) = resolve_leaf(connector, &key, v, resolver)? {
                    out.push(resolved);
                }
            }
            Ok(Value::Array(out))
        }
        other => Ok(other.clone()),
    }
}

fn resolve_leaf(
    connector: &str,
    key: &str,
    value: &Value,
    resolver: &SecretResolver,
) -> Result<Option<Value>, SecretError> {
    match value {
        Value::Object(_) | Value::Array(_) => Ok(Some(resolve_value(connector, value, resolver)?)),
        Value::String(s) if s.starts_with("${") && s.ends_with('}') => {
            let inner = &s[2..s.len() - 1];
            let resolved = if let Some(name) = inner.strip_prefix("env:") {
                std::env::var(name).ok().map(Value::String)
            } else if let Some(name) = inner.strip_prefix("secret:") {
                resolver
                    .get(name)?
                    .map(|secret| Value::String(secret.into_string()))
            } else {
                None
            };
            match resolved {
                Some(v) => Ok(Some(v)),
                None => {
                    if resolver.required() && inner.starts_with("secret:") {
                        return Err(SecretError::Required {
                            name: inner.trim_start_matches("secret:").to_owned(),
                        });
                    }
                    warn_unresolved(connector, s, key);
                    Ok(None)
                }
            }
        }
        other => Ok(Some(other.clone())),
    }
}

/// Resolve connector config and merge `SEIKIKA_CONNECTOR_CONFIG_OVERRIDES`.
pub fn resolve_config(connector: &str, cfg: &Value, resolver: &SecretResolver) -> Value {
    let mut base = match cfg {
        Value::Object(_) | Value::Null => cfg.clone(),
        other => {
            // Non-object configs are passed through unchanged historically as empty object when Null.
            let _ = other;
            Value::Object(Map::new())
        }
    };
    if base.is_null() {
        base = Value::Object(Map::new());
    }

    let mut out = match resolve_value(connector, &base, resolver) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("seikika: connector {connector}: secrets resolve failed: {e}");
            Value::Object(Map::new())
        }
    };

    if let Ok(overrides) = std::env::var("SEIKIKA_CONNECTOR_CONFIG_OVERRIDES")
        && let Ok(Value::Object(all)) = serde_json::from_str::<Value>(&overrides)
        && let Some(Value::Object(mine)) = all.get(connector)
        && let Some(obj) = out.as_object_mut()
    {
        obj.extend(mine.clone());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeMap;

    fn probe(vars: &[(&str, &str)], body: fn()) {
        crate::test_env::probe(vars, body);
        assert!(std::thread::current().name().is_some());
    }

    #[test]
    fn env_before_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("my-secret"), "from-file").unwrap();
        let with_env = SecretResolver::new(vec![
            Arc::new(EnvBackend::from_map(BTreeMap::from([(
                "my-secret".into(),
                "from-env".into(),
            )]))),
            Arc::new(FileBackend::new(dir.path())),
        ]);
        assert_eq!(
            with_env.get("my-secret").unwrap().unwrap().expose(),
            "from-env"
        );
        let file_only = SecretResolver::new(vec![Arc::new(FileBackend::new(dir.path()))]);
        assert_eq!(
            file_only.get("my-secret").unwrap().unwrap().expose(),
            "from-file"
        );
    }

    #[test]
    fn configured_file_backends_keep_order_refs_and_required_policy() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        std::fs::write(first.path().join("key"), "first").unwrap();
        std::fs::write(second.path().join("key"), "second").unwrap();
        let config = SecretsConfig {
            required: true,
            backends: vec![
                BackendConfig::File {
                    dir: Some(first.path().to_owned()),
                },
                BackendConfig::File {
                    dir: Some(second.path().to_owned()),
                },
            ],
            refs: BTreeMap::from([("alias".into(), "file:key".into())]),
        };
        let resolver = SecretResolver::from_env_and_config(&config).unwrap();
        assert!(resolver.required());
        assert_eq!(resolver.get("key").unwrap().unwrap().expose(), "first");
        assert_eq!(resolver.get("alias").unwrap().unwrap().expose(), "first");
        assert!(resolver.get("missing").unwrap().is_none());
    }

    #[test]
    fn nested_resolve_and_omit() {
        let r = SecretResolver::new(vec![Arc::new(EnvBackend::from_map(BTreeMap::from([(
            "nested-key".into(),
            "nested-val".into(),
        )])))]);
        let cfg = json!({
            "outer": {
                "token": "${secret:nested-key}",
                "missing": "${secret:missing}",
                "plain": "x"
            },
            "list": ["${secret:nested-key}", "y"]
        });
        let out = resolve_config("c", &cfg, &r);
        assert_eq!(out["outer"]["token"], "nested-val");
        assert!(out["outer"].get("missing").is_none());
        assert_eq!(out["outer"]["plain"], "x");
        assert_eq!(out["list"][0], "nested-val");
    }

    #[test]
    fn required_mode_errors() {
        let r = SecretResolver::new(vec![Arc::new(EnvBackend::process())]).with_required(true);
        let cfg = json!({"k": "${secret:does-not-exist-xyz}"});
        let err = resolve_value("c", &cfg, &r).unwrap_err();
        assert!(matches!(err, SecretError::Required { .. }));
    }

    struct Stub {
        name: &'static str,
        hit: Option<&'static str>,
        error: Option<&'static str>,
        only: Option<&'static str>,
    }

    impl SecretBackend for Stub {
        fn name(&self) -> &'static str {
            self.name
        }

        fn get(&self, logical: &str) -> Result<Option<SecretBytes>, SecretError> {
            if self.only.is_some_and(|only| only != logical) {
                return Ok(None);
            }
            if let Some(message) = self.error {
                return Err(SecretError::backend(self.name, message));
            }
            Ok(self.hit.map(SecretBytes::new))
        }
    }

    fn stub(
        name: &'static str,
        hit: Option<&'static str>,
        error: Option<&'static str>,
    ) -> Arc<Stub> {
        Arc::new(Stub {
            name,
            hit,
            error,
            only: Some("key"),
        })
    }

    #[test]
    fn with_refs_routes_a_logical_name_through_a_file_uri() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("key"), "from-file").unwrap();
        let resolver = SecretResolver::new(vec![Arc::new(FileBackend::new(dir.path()))])
            .with_refs(BTreeMap::from([("alias".into(), "file:key".into())]));
        assert_eq!(
            resolver.get("alias").unwrap().unwrap().expose(),
            "from-file"
        );
    }

    #[test]
    fn scalars_pass_through_and_unknown_placeholders_are_omitted() {
        let resolver = SecretResolver::default();
        assert_eq!(resolve_value("c", &json!(1), &resolver).unwrap(), json!(1));
        assert_eq!(
            resolve_value("c", &json!("plain"), &resolver).unwrap(),
            json!("plain")
        );
        let out = resolve_value(
            "c",
            &json!({"known": "x", "other": "${other:value}"}),
            &resolver,
        )
        .unwrap();
        assert_eq!(out["known"], "x");
        assert!(out.get("other").is_none());
    }

    #[test]
    fn resolve_config_turns_null_and_non_objects_into_an_empty_object() {
        let resolver = SecretResolver::default();
        assert_eq!(resolve_config("probe", &Value::Null, &resolver), json!({}));
        assert_eq!(
            resolve_config("probe", &json!("text"), &resolver),
            json!({})
        );
        assert_eq!(
            resolve_config("probe", &json!([1, 2]), &resolver),
            json!({})
        );
    }

    #[test]
    fn required_config_failure_returns_an_empty_object() {
        let resolver = SecretResolver::new(vec![Arc::new(EnvBackend::from_map(BTreeMap::new()))])
            .with_required(true);
        let out = resolve_config(
            "probe",
            &json!({"keep": "yes", "token": "${secret:missing}"}),
            &resolver,
        );
        assert_eq!(out, json!({}));
    }

    #[test]
    fn an_unknown_scheme_is_a_literal_logical_name() {
        let resolver = SecretResolver::new(vec![Arc::new(Stub {
            name: "env",
            hit: Some("literal"),
            error: None,
            only: Some("custom:name"),
        })]);
        assert_eq!(
            resolver.get("custom:name").unwrap().unwrap().expose(),
            "literal"
        );
        assert!(resolver.get("other").unwrap().is_none());
    }

    #[test]
    fn env_scheme_reads_the_env_backend() {
        let resolver = SecretResolver::new(vec![stub("env", Some("from-env"), None)])
            .with_refs(BTreeMap::from([("alias".into(), "env:key".into())]));
        assert_eq!(resolver.get("alias").unwrap().unwrap().expose(), "from-env");
    }

    #[test]
    fn uri_lookup_skips_a_file_backend_that_does_not_have_the_secret() {
        let resolver = SecretResolver::new(vec![
            stub("file", None, None),
            stub("file", Some("from-second"), None),
        ])
        .with_refs(BTreeMap::from([("alias".into(), "file:key".into())]));
        assert_eq!(
            resolver.get("alias").unwrap().unwrap().expose(),
            "from-second"
        );
        let missing = SecretResolver::new(vec![stub("file", None, None)])
            .with_refs(BTreeMap::from([("alias".into(), "file:key".into())]));
        assert!(missing.get("alias").unwrap().is_none());
    }

    #[test]
    fn a_backend_error_is_returned_when_nothing_else_has_the_secret() {
        let resolver = SecretResolver::new(vec![
            stub("file", None, Some("unreadable")),
            stub("env", None, None),
        ]);
        let err = resolver.get("key").unwrap_err().to_string();
        assert!(err.contains("unreadable"), "{err}");
    }

    #[test]
    fn a_backend_without_credentials_is_skipped() {
        let resolver = SecretResolver::new(vec![
            stub("gcp", None, Some("no access token")),
            stub("file", Some("from-file"), None),
        ]);
        assert_eq!(resolver.get("key").unwrap().unwrap().expose(), "from-file");
    }

    #[test]
    fn invalid_utf8_in_a_mounted_file_is_an_error_without_the_payload() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("raw-token"), b"raw-token-prefix-\xff-tail").unwrap();
        let resolver = SecretResolver::new(vec![Arc::new(FileBackend::new(dir.path()))]);
        let err = resolver.get("raw-token").unwrap_err();
        assert!(matches!(err, SecretError::Io(_)));
        assert!(!err.to_string().contains("raw-token-prefix"));
    }

    #[test]
    fn uri_lookup_returns_a_hard_error_when_no_backend_has_the_secret() {
        let resolver = SecretResolver::new(vec![stub("file", None, Some("unreadable"))])
            .with_refs(BTreeMap::from([("alias".into(), "file:key".into())]));
        let err = resolver.get("alias").unwrap_err().to_string();
        assert!(err.contains("unreadable"), "{err}");
    }

    #[test]
    fn uri_lookup_uses_the_next_file_backend_after_an_error() {
        let resolver = SecretResolver::new(vec![
            stub("env", Some("from-env"), None),
            stub("file", None, Some("unreadable")),
            stub("file", Some("from-file"), None),
        ])
        .with_refs(BTreeMap::from([("alias".into(), "file:key".into())]));
        assert_eq!(resolver.get("key").unwrap().unwrap().expose(), "from-env");
        assert_eq!(
            resolver.get("alias").unwrap().unwrap().expose(),
            "from-file"
        );
    }

    #[test]
    fn uri_lookup_skips_a_backend_with_no_credentials() {
        let resolver = SecretResolver::new(vec![
            stub("file", None, Some("no VAULT_TOKEN / SEIKIKA_VAULT_TOKEN")),
            stub("file", Some("from-file"), None),
        ])
        .with_refs(BTreeMap::from([("alias".into(), "file:key".into())]));
        assert_eq!(
            resolver.get("alias").unwrap().unwrap().expose(),
            "from-file"
        );
    }

    #[test]
    fn configured_env_backend_is_part_of_the_chain() {
        let cfg = SecretsConfig {
            required: false,
            backends: vec![BackendConfig::Env],
            refs: BTreeMap::new(),
        };
        let resolver = SecretResolver::from_env_and_config(&cfg).unwrap();
        assert!(resolver.get("no-such-secret-xyz").unwrap().is_none());
    }

    #[test]
    fn an_empty_backend_list_falls_back_to_env() {
        let cfg = SecretsConfig {
            required: true,
            backends: vec![],
            refs: BTreeMap::new(),
        };
        let resolver = SecretResolver::from_env_and_config(&cfg).unwrap();
        assert!(resolver.required());
        assert!(resolver.get("no-such-secret-xyz").unwrap().is_none());
    }

    fn child_env_placeholder() {
        let resolver = SecretResolver::default();
        let out = resolve_config(
            "probe",
            &json!({
                "set": "${env:SEIKIKA_ENV_PROBE}",
                "missing": "${env:SEIKIKA_ENV_ABSENT}"
            }),
            &resolver,
        );
        assert_eq!(out["set"], "present");
        assert!(out.get("missing").is_none());
    }

    #[test]
    fn env_placeholders_read_the_process_environment() {
        probe(&[("SEIKIKA_ENV_PROBE", "present")], child_env_placeholder);
    }

    fn child_overrides() {
        let resolver = SecretResolver::default();
        let out = resolve_config("probe", &json!({"token": "base", "keep": "yes"}), &resolver);
        assert_eq!(out["token"], "over");
        assert_eq!(out["keep"], "yes");
        assert_eq!(out["extra"], 1);
    }

    #[test]
    fn connector_overrides_replace_resolved_keys() {
        probe(
            &[(
                "SEIKIKA_CONNECTOR_CONFIG_OVERRIDES",
                r#"{"probe":{"token":"over","extra":1},"other":{"token":"no"}}"#,
            )],
            child_overrides,
        );
    }

    fn child_invalid_overrides() {
        let resolver = SecretResolver::default();
        let out = resolve_config("probe", &json!({"token": "base"}), &resolver);
        assert_eq!(out, json!({"token": "base"}));
    }

    #[test]
    fn invalid_connector_overrides_are_left_unused() {
        probe(
            &[("SEIKIKA_CONNECTOR_CONFIG_OVERRIDES", "not-json")],
            child_invalid_overrides,
        );
    }

    fn child_global() {
        assert!(!global().required());
        assert!(global().get("no-such-secret-xyz").unwrap().is_none());
    }

    #[test]
    fn global_resolver_comes_from_the_environment() {
        probe(&[], child_global);
    }

    fn child_set_global() {
        let resolver = SecretResolver::new(vec![Arc::new(EnvBackend::from_map(BTreeMap::new()))])
            .with_required(true);
        assert!(set_global(resolver).is_ok());
        assert!(global().required());
        assert!(set_global(SecretResolver::default()).is_err());
    }

    #[test]
    fn set_global_keeps_the_first_resolver() {
        probe(&[], child_set_global);
    }

    fn child_resolver_from_env() {
        assert!(resolver_from_env().unwrap().required());
    }

    #[test]
    fn resolver_from_env_reads_the_required_flag() {
        probe(
            &[("SEIKIKA_SECRETS_REQUIRED", "true")],
            child_resolver_from_env,
        );
    }
}
