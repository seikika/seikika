//! One portal CLI with an optional remote-only build and a SQL-only fallback.
#[cfg(any(feature = "client", feature = "portal"))]
mod client;
#[cfg(any(feature = "client", feature = "portal"))]
mod remote;
mod sql;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("{msg}");
    ExitCode::from(2)
}

#[cfg(feature = "portal")]
include!("main.rs");
#[cfg(not(feature = "portal"))]
include!("query.rs");
