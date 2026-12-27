//! Authentication and authorization (docs/v1-spec.md §9; authorization.md §4.3, D38).
//!
//! - [`Authorizer`]: the contract (G3); [`openfga::OpenFga`] is the v1 implementation, run as a
//!   co-process inside the container.
//! - [`fga_dsl`]: OpenFGA modelling language → model JSON.
//! - [`fgatest`]: `.fga.yaml` tests through the Authorizer.
//! - [`graph`]: checks answered from one published set of tuples, with OpenFGA for the rest.
//! - [`local`]: checks from tuples alone, for a checkout with no server.
//! - [`authn`]: identity from an identity-aware proxy, OIDC bearer tokens, PATs or dev headers.
//! - [`signin`]: browser sign-in through an OpenID Connect provider, and its sessions.

pub mod authn;
pub mod fga_dsl;
pub mod fgatest;
pub mod graph;
pub mod local;
pub mod openfga;
pub mod signin;

pub use openfga::{Datastore, OpenFga, Tuple};

/// The authorization contract (docs/v1-spec.md §7.1).
#[async_trait::async_trait]
pub trait Authorizer: Send + Sync {
    async fn check(&self, user: &str, relation: &str, object: &str) -> Result<bool, String>;
    async fn batch_check(&self, checks: &[Tuple]) -> Result<Vec<bool>, String>;
    async fn list_objects(
        &self,
        user: &str,
        relation: &str,
        object_type: &str,
    ) -> Result<Vec<String>, String>;
    /// The model's JSON form (to know which types and relations exist).
    fn model(&self) -> &serde_json::Value;
    /// `tuples` (`{user, relation, object}` objects) indexed for checks this authorizer would
    /// answer the same way, for one that follows OpenFGA's semantics. `None` asks it every check.
    fn graph(&self, _tuples: &[serde_json::Value]) -> Option<graph::TupleGraph> {
        None
    }
    /// Apply a tuple delta, for implementations that hold tuples themselves (in-memory mode).
    /// The Postgres view implementation reads `seikika.derived_tuples` and ignores this.
    async fn sync_tuples(&self, added: &[Tuple], removed: &[Tuple]) -> Result<(), String>;
    /// Read the complete tuple set after an uncertain write. Return `Ok(None)`
    /// when inventory is unsupported and the caller must replay the original delta.
    async fn stored_tuples(&self) -> Result<Option<std::collections::BTreeSet<Tuple>>, String> {
        Ok(None)
    }
}

#[async_trait::async_trait]
impl Authorizer for OpenFga {
    async fn check(&self, user: &str, relation: &str, object: &str) -> Result<bool, String> {
        OpenFga::check(self, user, relation, object).await
    }
    async fn batch_check(&self, checks: &[Tuple]) -> Result<Vec<bool>, String> {
        OpenFga::batch_check(self, checks).await
    }
    async fn list_objects(
        &self,
        user: &str,
        relation: &str,
        object_type: &str,
    ) -> Result<Vec<String>, String> {
        OpenFga::list_objects(self, user, relation, object_type).await
    }
    async fn stored_tuples(&self) -> Result<Option<std::collections::BTreeSet<Tuple>>, String> {
        self.read_tuples().await.map(Some)
    }
    fn model(&self) -> &serde_json::Value {
        &self.model
    }
    fn graph(&self, tuples: &[serde_json::Value]) -> Option<graph::TupleGraph> {
        Some(graph::TupleGraph::new(&self.model, tuples))
    }
    async fn sync_tuples(&self, added: &[Tuple], removed: &[Tuple]) -> Result<(), String> {
        match self.datastore {
            Datastore::Memory => self.publish_tuples(added, removed).await,
            Datastore::Postgres(_) => Ok(()),
        }
    }
}
