use clap::Parser;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "seikika", version)]
#[cfg_attr(feature = "client", command(
    long_version = concat!(env!("CARGO_PKG_VERSION"), " (remote client)"),
    about = "Remote Seikika client with SQL and a stdio MCP bridge",
    after_help = "For local portals, package installation and hosting, install the default Seikika CLI."
))]
#[cfg_attr(not(feature = "client"), command(
    long_version = concat!(env!("CARGO_PKG_VERSION"), " (SQL only)"),
    about = "Read-only SQL and replay"
))]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Subcommand)]
enum Command {
    #[cfg_attr(
        feature = "client",
        command(about = "Join catalog data and live resources with a read-only SQL query")
    )]
    #[cfg_attr(
        not(feature = "client"),
        command(about = "Query files, providers or captures")
    )]
    Sql(Box<sql::Options>),
    #[cfg(feature = "client")]
    #[command(flatten)]
    Remote(Box<remote::Command>),
    #[cfg(feature = "client")]
    /// Print installed commands as connector records (NDJSON).
    Describe,
}

fn main() -> ExitCode {
    #[cfg(feature = "client")]
    remote::quiet_on_closed_pipe();
    #[cfg(not(feature = "client"))]
    let cli = Cli::parse();
    #[cfg(feature = "client")]
    let cli = Cli::try_parse().unwrap_or_else(|err| {
        if err.kind() == clap::error::ErrorKind::InvalidSubcommand {
            eprintln!(
                "Remote client. Install the default Seikika CLI for local and server commands."
            );
        }
        err.exit()
    });
    match cli.command {
        Command::Sql(options) => sql::run(*options),
        #[cfg(feature = "client")]
        Command::Remote(c) => remote::run(*c),
        #[cfg(feature = "client")]
        Command::Describe => {
            use clap::CommandFactory;
            remote::describe(&Cli::command());
            ExitCode::SUCCESS
        }
    }
}
