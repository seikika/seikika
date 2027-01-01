//! Compile the portal and query-only distributions from the same SQL command.
#[cfg(feature = "portal")]
include!("main.rs");

#[cfg(not(feature = "portal"))]
include!("query.rs");
