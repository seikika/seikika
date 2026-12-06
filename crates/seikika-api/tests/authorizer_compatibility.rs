//! Custom authorizers that implement only the original delta interface can replay a transient failure.
use seikika_authz::{Authorizer, Tuple};
use serde_json::Value;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Delta = (Vec<Tuple>, Vec<Tuple>);

#[derive(Default)]
struct LegacyAuthorizer {
    attempts: Mutex<Vec<Delta>>,
}

#[async_trait::async_trait]
impl Authorizer for LegacyAuthorizer {
    async fn check(&self, _: &str, _: &str, _: &str) -> Result<bool, String> {
        unreachable!()
    }
    async fn batch_check(&self, _: &[Tuple]) -> Result<Vec<bool>, String> {
        unreachable!()
    }
    async fn list_objects(&self, _: &str, _: &str, _: &str) -> Result<Vec<String>, String> {
        unreachable!()
    }
    fn model(&self) -> &Value {
        &Value::Null
    }

    async fn sync_tuples(&self, added: &[Tuple], removed: &[Tuple]) -> Result<(), String> {
        let mut attempts = self.attempts.lock().unwrap();
        attempts.push((added.to_vec(), removed.to_vec()));
        if attempts.len() == 1 {
            Err("temporary write failure".into())
        } else {
            Ok(())
        }
    }
}

#[tokio::test]
async fn custom_authorizer_retries_the_same_delta_without_inventory() {
    let portal = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/reference-portal");
    let src = seikika_model::load::load(&portal).unwrap();
    let (manifest, _) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
    let authorizer = Arc::new(LegacyAuthorizer::default());
    let state = seikika_api::app_state_with(
        manifest.unwrap(),
        &src.document,
        Arc::new(seikika_store::SharedMem(Mutex::new(
            seikika_store::load_fixtures(&portal).unwrap(),
        ))),
        None,
        seikika_api::Config {
            debounce: Duration::from_millis(10),
            poll: Duration::from_millis(10),
            ..Default::default()
        },
        seikika_authz::authn::Authenticator::new(
            seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
            None,
        ),
        Some(authorizer.clone()),
    );
    let version = state.store.input_version().await.unwrap();
    let publisher = tokio::spawn(state.clone().run_snapshot_loop());
    state
        .wait_for(version, Duration::from_secs(3))
        .await
        .expect("transient failure must recover");
    publisher.abort();
    let attempts = authorizer.attempts.lock().unwrap();
    assert_eq!(attempts.len(), 2);
    assert!(!attempts[0].0.is_empty());
    assert_eq!(attempts[0], attempts[1]);
}
