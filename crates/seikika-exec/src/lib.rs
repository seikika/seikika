//! Action runs (docs/design/action-runs.md, docs/design/federated-actions.md): the Seikika layer of
//! a preview ([`check`]), executors ([`executor`], with the CI drivers in [`ci`] and the forge
//! drivers in [`forge`]) and the run lifecycle with confirm tokens, approvals and verification
//! ([`run`]), and approval grants between portals ([`grant`]). Both a repo portal's `seikika run`
//! and the server drive runs through this crate; authorization and storage are theirs.

#[cfg(not(target_arch = "wasm32"))]
pub mod check;
#[cfg(not(target_arch = "wasm32"))]
pub mod ci;
pub mod condition;
pub mod decision;
#[cfg(not(target_arch = "wasm32"))]
pub mod executor;
#[cfg(not(target_arch = "wasm32"))]
pub mod federation;
#[cfg(not(target_arch = "wasm32"))]
pub mod forge;
#[cfg(not(target_arch = "wasm32"))]
pub mod grant;
#[cfg(not(target_arch = "wasm32"))]
mod http;
#[cfg(not(target_arch = "wasm32"))]
pub mod line;
pub mod machine;
#[cfg(not(target_arch = "wasm32"))]
pub mod prepare;
#[cfg(not(target_arch = "wasm32"))]
pub mod run;
#[cfg(test)]
mod test_support;
