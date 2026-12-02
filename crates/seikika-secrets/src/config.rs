//! Operator-facing secrets configuration (env + optional JSON/YAML file).

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::error::SecretError;

/// One configured remote (or local) backend.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BackendConfig {
    Env,
    #[cfg(feature = "vault")]
    Vault {
        #[serde(default)]
        address: Option<String>,
        #[serde(default)]
        mount: Option<String>,
        #[serde(default)]
        prefix: Option<String>,
        #[serde(default)]
        map: BTreeMap<String, String>,
    },
    #[cfg(feature = "aws")]
    AwsSecretsManager {
        #[serde(default)]
        region: Option<String>,
        #[serde(default)]
        endpoint: Option<String>,
        #[serde(default)]
        map: BTreeMap<String, String>,
    },
    #[cfg(feature = "gcp")]
    GcpSecretManager {
        #[serde(default)]
        project: Option<String>,
        #[serde(default)]
        endpoint: Option<String>,
        #[serde(default)]
        map: BTreeMap<String, String>,
    },
    #[cfg(feature = "azure")]
    AzureKeyVault {
        vault_url: String,
        #[serde(default)]
        endpoint: Option<String>,
        #[serde(default)]
        map: BTreeMap<String, String>,
    },
}

/// Runtime secrets configuration. Loaded from `SEIKIKA_SECRETS_CONFIG` or built from env.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SecretsConfig {
    /// When true, missing `${secret:}` values fail instead of soft-omit.
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub backends: Vec<BackendConfig>,
    /// Logical name → provider URI (`gcp-sm:…`, `vault:…`, …) for escape-hatch routing.
    #[serde(default)]
    pub refs: BTreeMap<String, String>,
}

impl SecretsConfig {
    /// Build from process environment.
    ///
    /// - `SEIKIKA_SECRETS_CONFIG` — path to JSON/YAML, or inline JSON
    /// - `SEIKIKA_SECRETS_DIR` — refused: secrets stay in memory (D01M8VTR44WHRZXHKDKCWYZ7JP0)
    /// - `SEIKIKA_SECRETS_REQUIRED=1|true` — hard fail on missing secrets
    /// - `SEIKIKA_SECRETS_REFS` — JSON object of logical → URI
    /// - Cloud: `SEIKIKA_VAULT_ADDR`, `SEIKIKA_GCP_SECRETS_PROJECT`, `SEIKIKA_AWS_SECRETS_ENABLE`,
    ///   `SEIKIKA_AZURE_KEY_VAULT_URL`, plus optional `SEIKIKA_*_SECRETS_MAP` JSON maps
    pub fn from_env() -> Result<Self, SecretError> {
        let mut cfg = if let Ok(raw) = std::env::var("SEIKIKA_SECRETS_CONFIG") {
            Self::parse_blob(&raw)?
        } else {
            Self::default()
        };

        if std::env::var("SEIKIKA_SECRETS_REQUIRED")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
        {
            cfg.required = true;
        }

        // A mounted file is readable by every connector that runs as the server's user, so
        // Seikika no longer reads one (D01M8VTR44WHRZXHKDKCWYZ7JP0).
        if std::env::var("SEIKIKA_SECRETS_DIR").is_ok_and(|dir| !dir.is_empty()) {
            return Err(SecretError::Config(
                "SEIKIKA_SECRETS_DIR is no longer read: a mounted secrets file is readable by \
                 every connector. Pass each secret as SEIKIKA_SECRET_<NAME> or configure a \
                 secret manager backend"
                    .into(),
            ));
        }

        if let Ok(refs) = std::env::var("SEIKIKA_SECRETS_REFS") {
            let parsed: BTreeMap<String, String> = serde_json::from_str(&refs)
                .map_err(|e| SecretError::Config(format!("SEIKIKA_SECRETS_REFS: {e}")))?;
            cfg.refs.extend(parsed);
        }

        // With no list, the remotes come from their environment variables. Env always comes
        // first (D55), also when operators list only remotes.
        if cfg.backends.is_empty() {
            Self::push_cloud_from_env(&mut cfg)?;
        }
        if !cfg.backends.iter().any(|b| matches!(b, BackendConfig::Env)) {
            cfg.backends.insert(0, BackendConfig::Env);
        }

        Ok(cfg)
    }

    fn parse_blob(raw: &str) -> Result<Self, SecretError> {
        let trimmed = raw.trim();
        if trimmed.starts_with('{') {
            return serde_json::from_str(trimmed)
                .map_err(|e| SecretError::Config(format!("SEIKIKA_SECRETS_CONFIG JSON: {e}")));
        }
        let path = PathBuf::from(trimmed);
        let text = std::fs::read_to_string(&path).map_err(|e| {
            SecretError::Config(format!(
                "SEIKIKA_SECRETS_CONFIG file {}: {e}",
                path.display()
            ))
        })?;
        if path.extension().is_some_and(|e| e == "yaml" || e == "yml") {
            serde_norway::from_str(&text).map_err(|e| {
                SecretError::Config(format!(
                    "SEIKIKA_SECRETS_CONFIG YAML {}: {e}",
                    path.display()
                ))
            })
        } else {
            serde_json::from_str(&text)
                .map_err(|e| SecretError::Config(format!("SEIKIKA_SECRETS_CONFIG: {e}")))
        }
    }

    fn push_cloud_from_env(cfg: &mut Self) -> Result<(), SecretError> {
        #[cfg(feature = "vault")]
        if std::env::var_os("SEIKIKA_VAULT_ADDR").is_some()
            || std::env::var_os("VAULT_ADDR").is_some()
        {
            cfg.backends.push(BackendConfig::Vault {
                address: std::env::var("SEIKIKA_VAULT_ADDR")
                    .or_else(|_| std::env::var("VAULT_ADDR"))
                    .ok(),
                mount: std::env::var("SEIKIKA_VAULT_MOUNT").ok(),
                prefix: std::env::var("SEIKIKA_VAULT_PREFIX").ok(),
                map: load_map_env("SEIKIKA_VAULT_SECRETS_MAP")?,
            });
        }
        #[cfg(feature = "gcp")]
        if let Ok(project) = std::env::var("SEIKIKA_GCP_SECRETS_PROJECT")
            .or_else(|_| std::env::var("GOOGLE_CLOUD_PROJECT"))
            && !project.is_empty()
        {
            cfg.backends.push(BackendConfig::GcpSecretManager {
                project: Some(project),
                endpoint: std::env::var("SEIKIKA_GCP_SECRETS_ENDPOINT").ok(),
                map: load_map_env("SEIKIKA_GCP_SECRETS_MAP")?,
            });
        }
        #[cfg(feature = "aws")]
        if std::env::var_os("SEIKIKA_AWS_SECRETS_ENABLE").is_some()
            || std::env::var_os("SEIKIKA_AWS_SECRETS_ENDPOINT").is_some()
        {
            cfg.backends.push(BackendConfig::AwsSecretsManager {
                region: std::env::var("SEIKIKA_AWS_REGION")
                    .or_else(|_| std::env::var("AWS_REGION"))
                    .or_else(|_| std::env::var("AWS_DEFAULT_REGION"))
                    .ok(),
                endpoint: std::env::var("SEIKIKA_AWS_SECRETS_ENDPOINT").ok(),
                map: load_map_env("SEIKIKA_AWS_SECRETS_MAP")?,
            });
        }
        #[cfg(feature = "azure")]
        if let Ok(url) = std::env::var("SEIKIKA_AZURE_KEY_VAULT_URL")
            && !url.is_empty()
        {
            cfg.backends.push(BackendConfig::AzureKeyVault {
                vault_url: url,
                endpoint: std::env::var("SEIKIKA_AZURE_KEY_VAULT_ENDPOINT").ok(),
                map: load_map_env("SEIKIKA_AZURE_SECRETS_MAP")?,
            });
        }
        let _ = cfg;
        Ok(())
    }
}

fn load_map_env(name: &str) -> Result<BTreeMap<String, String>, SecretError> {
    match std::env::var(name) {
        Ok(raw) if !raw.is_empty() => {
            serde_json::from_str(&raw).map_err(|e| SecretError::Config(format!("{name}: {e}")))
        }
        _ => Ok(BTreeMap::new()),
    }
}

/// Env var name for a logical secret (`github-app-private-key` → `SEIKIKA_SECRET_GITHUB_APP_PRIVATE_KEY`).
pub fn env_var_for(logical: &str) -> String {
    format!(
        "SEIKIKA_SECRET_{}",
        logical.to_uppercase().replace('-', "_")
    )
}

#[cfg(test)]
mod tests {
    use super::{BackendConfig, SecretsConfig, load_map_env};
    use crate::resolver_from_env;
    fn probe(vars: &[(&str, &str)], body: fn()) {
        crate::test_env::probe(vars, body);
        assert!(std::thread::current().name().is_some());
    }
    fn child_unset_environment() {
        let cfg = SecretsConfig::from_env().unwrap();
        assert!(!cfg.required);
        assert!(cfg.refs.is_empty());
        assert!(matches!(cfg.backends.as_slice(), [BackendConfig::Env]));
    }

    #[test]
    fn unset_environment_uses_only_the_env_backend() {
        probe(&[], child_unset_environment);
    }

    fn child_required_one() {
        assert!(SecretsConfig::from_env().unwrap().required);
    }

    #[test]
    fn required_accepts_one() {
        probe(&[("SEIKIKA_SECRETS_REQUIRED", "1")], child_required_one);
    }

    fn child_required_true() {
        assert!(SecretsConfig::from_env().unwrap().required);
    }

    #[test]
    fn required_accepts_true_ignoring_case() {
        probe(&[("SEIKIKA_SECRETS_REQUIRED", "TRUE")], child_required_true);
    }

    fn child_required_yes() {
        assert!(!SecretsConfig::from_env().unwrap().required);
    }

    #[test]
    fn required_ignores_other_words() {
        probe(&[("SEIKIKA_SECRETS_REQUIRED", "yes")], child_required_yes);
    }

    fn child_mounted_directory_is_refused() {
        let err = SecretsConfig::from_env().unwrap_err().to_string();
        assert!(
            err.contains("SEIKIKA_SECRETS_DIR is no longer read"),
            "{err}"
        );
        assert!(err.contains("SEIKIKA_SECRET_<NAME>"), "{err}");
        assert!(
            resolver_from_env().is_err(),
            "no resolver reads the directory"
        );
    }

    #[test]
    fn a_mounted_secrets_directory_is_refused_rather_than_read() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("my-secret"), "from-file\n").unwrap();
        let path = dir.path().to_str().unwrap().to_owned();
        probe(
            &[("SEIKIKA_SECRETS_DIR", &path)],
            child_mounted_directory_is_refused,
        );
    }

    fn child_empty_dir() {
        let cfg = SecretsConfig::from_env().unwrap();
        assert!(matches!(cfg.backends.as_slice(), [BackendConfig::Env]));
    }

    #[test]
    fn an_empty_secrets_dir_is_ignored() {
        probe(&[("SEIKIKA_SECRETS_DIR", "")], child_empty_dir);
    }

    fn child_file_backend_is_unknown() {
        let err = SecretsConfig::from_env().unwrap_err().to_string();
        assert!(err.contains("unknown variant `file`"), "{err}");
    }

    #[test]
    fn a_configured_file_backend_is_rejected() {
        probe(
            &[(
                "SEIKIKA_SECRETS_CONFIG",
                r#"{"backends":[{"type":"file","dir":"/var/secrets"}]}"#,
            )],
            child_file_backend_is_unknown,
        );
    }

    fn child_inline_json() {
        let cfg = SecretsConfig::from_env().unwrap();
        assert!(cfg.required);
        assert!(matches!(cfg.backends.as_slice(), [BackendConfig::Env]));
    }

    #[test]
    fn inline_json_config_sets_required_and_keeps_env() {
        probe(
            &[(
                "SEIKIKA_SECRETS_CONFIG",
                r#"  {"required":true,"backends":[]}"#,
            )],
            child_inline_json,
        );
    }

    fn child_env_only() {
        let cfg = SecretsConfig::from_env().unwrap();
        assert!(matches!(cfg.backends.as_slice(), [BackendConfig::Env]));
    }

    #[test]
    fn a_listed_env_backend_is_kept_once() {
        probe(
            &[("SEIKIKA_SECRETS_CONFIG", r#"{"backends":[{"type":"env"}]}"#)],
            child_env_only,
        );
    }

    #[cfg(feature = "vault")]
    fn child_remote_only() {
        let cfg = SecretsConfig::from_env().unwrap();
        assert!(matches!(
            cfg.backends.as_slice(),
            [BackendConfig::Env, BackendConfig::Vault { .. }]
        ));
    }

    #[cfg(feature = "vault")]
    #[test]
    fn a_remote_only_chain_still_starts_with_env() {
        probe(
            &[(
                "SEIKIKA_SECRETS_CONFIG",
                r#"{"backends":[{"type":"vault","address":"https://vault.example"}]}"#,
            )],
            child_remote_only,
        );
    }

    fn child_invalid_inline_json() {
        let err = SecretsConfig::from_env().unwrap_err().to_string();
        assert!(err.contains("SEIKIKA_SECRETS_CONFIG JSON"), "{err}");
    }

    #[test]
    fn invalid_inline_json_is_rejected() {
        probe(
            &[("SEIKIKA_SECRETS_CONFIG", "{")],
            child_invalid_inline_json,
        );
    }

    fn child_missing_config_file() {
        let err = SecretsConfig::from_env().unwrap_err().to_string();
        assert!(err.contains("SEIKIKA_SECRETS_CONFIG file"), "{err}");
    }

    #[test]
    fn missing_config_file_is_rejected() {
        probe(
            &[(
                "SEIKIKA_SECRETS_CONFIG",
                "/tmp/seikika-secrets-missing-config.json",
            )],
            child_missing_config_file,
        );
    }

    #[test]
    fn yaml_and_json_files_load_and_invalid_files_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let yaml = dir.path().join("secrets.yaml");
        let yml = dir.path().join("secrets.yml");
        let json = dir.path().join("secrets.json");
        let bad_yaml = dir.path().join("bad.yaml");
        let bad_json = dir.path().join("bad.json");
        std::fs::write(&yaml, "required: true\nbackends:\n  - type: env\n").unwrap();
        std::fs::write(&yml, "required: true\nbackends:\n  - type: env\n").unwrap();
        std::fs::write(&json, r#"{"required":true,"backends":[{"type":"env"}]}"#).unwrap();
        std::fs::write(&bad_yaml, "backends: [\n").unwrap();
        std::fs::write(&bad_json, "{").unwrap();

        for path in [&yaml, &yml, &json] {
            let cfg = SecretsConfig::parse_blob(path.to_str().unwrap()).unwrap();
            assert!(cfg.required);
            assert!(matches!(cfg.backends.first(), Some(BackendConfig::Env)));
        }
        let yaml_err = SecretsConfig::parse_blob(bad_yaml.to_str().unwrap())
            .unwrap_err()
            .to_string();
        assert!(yaml_err.contains("YAML"), "{yaml_err}");
        let json_err = SecretsConfig::parse_blob(bad_json.to_str().unwrap())
            .unwrap_err()
            .to_string();
        assert!(json_err.contains("SEIKIKA_SECRETS_CONFIG:"), "{json_err}");
    }

    fn child_refs_override() {
        let cfg = SecretsConfig::from_env().unwrap();
        assert_eq!(cfg.refs.get("alias").map(String::as_str), Some("file:new"));
        assert_eq!(cfg.refs.get("other").map(String::as_str), Some("env:x"));
    }

    #[test]
    fn environment_refs_override_config_refs() {
        probe(
            &[
                ("SEIKIKA_SECRETS_CONFIG", r#"{"refs":{"alias":"file:old"}}"#),
                (
                    "SEIKIKA_SECRETS_REFS",
                    r#"{"alias":"file:new","other":"env:x"}"#,
                ),
            ],
            child_refs_override,
        );
    }

    fn child_invalid_refs() {
        let err = SecretsConfig::from_env().unwrap_err().to_string();
        assert!(err.contains("SEIKIKA_SECRETS_REFS"), "{err}");
    }

    #[test]
    fn invalid_refs_are_rejected() {
        probe(&[("SEIKIKA_SECRETS_REFS", "[")], child_invalid_refs);
    }

    fn child_map_unset() {
        assert!(
            load_map_env("SEIKIKA_VAULT_SECRETS_MAP")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn secret_map_env_is_empty_when_unset() {
        probe(&[], child_map_unset);
    }

    fn child_map_blank() {
        assert!(
            load_map_env("SEIKIKA_VAULT_SECRETS_MAP")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn secret_map_env_is_empty_when_blank() {
        probe(&[("SEIKIKA_VAULT_SECRETS_MAP", "")], child_map_blank);
    }

    fn child_map_json() {
        let map = load_map_env("SEIKIKA_VAULT_SECRETS_MAP").unwrap();
        assert_eq!(
            map.get("jira-app-token").map(String::as_str),
            Some("vault:jira")
        );
    }

    #[test]
    fn secret_map_env_parses_json() {
        probe(
            &[(
                "SEIKIKA_VAULT_SECRETS_MAP",
                r#"{"jira-app-token":"vault:jira"}"#,
            )],
            child_map_json,
        );
    }

    fn child_map_invalid() {
        let err = load_map_env("SEIKIKA_VAULT_SECRETS_MAP")
            .unwrap_err()
            .to_string();
        assert!(err.contains("SEIKIKA_VAULT_SECRETS_MAP"), "{err}");
    }

    #[test]
    fn secret_map_env_rejects_invalid_json() {
        probe(&[("SEIKIKA_VAULT_SECRETS_MAP", "nope")], child_map_invalid);
    }
}
