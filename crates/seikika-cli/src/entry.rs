//! Compile the command and query-only distributions from the same SQL command.
#[cfg(any(feature = "client", feature = "packages", feature = "server"))]
include!("main.rs");

#[cfg(not(any(feature = "client", feature = "packages", feature = "server")))]
include!("query.rs");
