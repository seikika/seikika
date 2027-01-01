use clap::Parser;
use std::process::ExitCode;
mod sql;

#[derive(Parser)]
#[command(
    name = "seikika",
    version,
    about = "Read-only SQL, federation and offline replay"
)]
struct QueryCli {
    #[command(subcommand)]
    command: Query,
}
#[derive(clap::Subcommand)]
enum Query {
    /// Query a checkout, providers, children or captured evidence.
    Sql(Box<sql::Options>),
}

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("{msg}");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let Query::Sql(options) = QueryCli::parse().command;
    sql::run(*options)
}
