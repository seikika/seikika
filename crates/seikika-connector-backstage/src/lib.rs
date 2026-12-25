//! Backstage's entity references and the records built from entities, shared by the connectors
//! that read a catalog: this crate's binary through the Catalog REST API, and
//! `seikika-connector-git-files` from the descriptor files themselves. Both send the same
//! records, so a portal keeps its ids when a team turns Backstage off.

pub mod model;
