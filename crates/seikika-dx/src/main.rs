//! `seikika-dx`: carry Seikika report publications through DX custom tables.
//!
//! Direct, in CI with a DX DB user's connection string in DX_DATACLOUD_URL:
//!     seikika-dx publish REPORT [--keep N]
//!     seikika-dx read --portal NAME --publisher ID
//!     seikika-dx audit
//!     seikika-dx migrate | verify [--as reader]
//! Through a proxy, with an OIDC ID token instead (`--url` or DX_PROXY_URL): the same
//! publish, read and audit. The proxy itself, the only holder of the credential:
//!     seikika-dx serve --policy POLICY.yaml [--listen ADDR] [--max-clients N] [--header-timeout S] [--check]
//!
//! Exit status: 0 on success (and when a newer run has already published), 1 when a publication
//! is missing, refused or tampered with, or the contract refuses this client, 2 on a usage or
//! connection error.

use clap::{Parser, Subcommand, ValueEnum};
use seikika_dx::client::Client;
use seikika_dx::db::{Error, Published, Store};
use seikika_dx::policy::Policy;
use seikika_dx::report::{self, Invalid, Publication};
use seikika_dx::serve::{App, Serving, run};
use seikika_identity::{PortalId, Verifier};
use seikika_store::schema_contract::{Contract, Role};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

const PREFIX: &str = "seikika-dx: ";
/// The database's connection string: a DX DB user's URL. Never on a command line.
const ENV_URL: &str = "DX_DATACLOUD_URL";

#[derive(Parser)]
#[command(
    name = "seikika-dx",
    version,
    about = "Carry Seikika report publications through DX custom tables"
)]
struct Cli {
    /// A contract file to use instead of the one built in: to try a newer contract.
    #[arg(long, global = true, value_name = "FILE")]
    contract: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Args)]
struct Proxy {
    /// Send this to a seikika-dx proxy instead of the database, with an OIDC ID token from the
    /// CI job as the credential.
    #[arg(long, env = "DX_PROXY_URL", value_name = "URL")]
    url: Option<String>,
    /// The audience to request the token for (default: the URL).
    #[arg(long, env = "DX_PROXY_AUDIENCE", requires = "url")]
    audience: Option<String>,
}

#[derive(Clone, Copy, ValueEnum)]
enum As {
    Writer,
    Reader,
}

#[derive(Subcommand)]
enum Command {
    /// Store a report.json that names its publisher, and its levels and rule outcomes.
    Publish {
        report: PathBuf,
        /// Keep only the newest N generations of this publisher's portal (direct only; a
        /// proxy keeps what its policy says).
        #[arg(long, default_value_t = 0)]
        keep: u32,
        #[command(flatten)]
        proxy: Proxy,
    },
    /// Print a publisher's newest report.json of a portal, byte for byte.
    Read {
        #[arg(long, value_parser = portal)]
        portal: String,
        /// The publisher's portal identity, such as github:github.com/812345601.
        #[arg(long)]
        publisher: PortalId,
        #[command(flatten)]
        proxy: Proxy,
    },
    /// Check every current publication and that its rows match its report.
    Audit {
        #[command(flatten)]
        proxy: Proxy,
    },
    /// Apply the contract's missing migrations, then verify the database as a writer.
    Migrate,
    /// Check that the database admits this client, without changing it.
    Verify {
        #[arg(long = "as", value_enum, default_value = "writer")]
        role: As,
    },
    /// Serve publishers and readers that present OIDC ID tokens, holding the credential alone.
    Serve {
        /// The policy: audience, trusted issuers, publishers and readers.
        #[arg(long, value_name = "FILE")]
        policy: PathBuf,
        /// Where to listen (default: 0.0.0.0 and $PORT, or 8080).
        #[arg(long)]
        listen: Option<String>,
        /// Database connections to keep, at most.
        #[arg(long, default_value_t = 4)]
        connections: u32,
        /// Client connections to serve at once; more are closed as they arrive.
        #[arg(long, default_value_t = 256)]
        max_clients: usize,
        /// Seconds a client may take to send a request's headers before it is cut off.
        #[arg(long, default_value_t = 15, value_parser = clap::value_parser!(u64).range(1..=300))]
        header_timeout: u64,
        /// Check the policy and exit, without the database: for CI before a deploy.
        #[arg(long)]
        check: bool,
    },
}

fn portal(s: &str) -> Result<String, String> {
    report::portal_name(s)
        .then(|| s.to_owned())
        .ok_or_else(|| "not a portal name".into())
}

enum Exit {
    Refused(String),
    Failed(String),
}

impl From<Error> for Exit {
    fn from(e: Error) -> Self {
        match e {
            Error::Refused(m) => Exit::Refused(m),
            Error::Failed(m) => Exit::Failed(m),
        }
    }
}

impl From<Invalid> for Exit {
    fn from(e: Invalid) -> Self {
        match e {
            Invalid::Refused(m) => Exit::Refused(m),
            Invalid::Malformed(m) => Exit::Failed(m),
        }
    }
}

async fn store(contract: Contract, connections: u32) -> Result<Store, Exit> {
    let url = std::env::var(ENV_URL)
        .ok()
        .filter(|u| !u.is_empty())
        .ok_or_else(|| {
            Exit::Failed(format!(
                "set {ENV_URL} to a DX DB user's connection string, or --url to a proxy"
            ))
        })?;
    if !url.starts_with("postgres://") && !url.starts_with("postgresql://") {
        return Err(Exit::Failed(format!(
            "{ENV_URL} must be a postgres://user:password@host:port/database URL"
        )));
    }
    Ok(Store::connect(&url, contract, connections).await?)
}

fn load_report(path: &Path) -> Result<(Vec<u8>, serde_json::Value), Exit> {
    let bytes =
        std::fs::read(path).map_err(|e| Exit::Failed(format!("{}: {e}", path.display())))?;
    let parsed =
        report::parse(&bytes).map_err(|e| Exit::Failed(format!("{}: {e}", path.display())))?;
    Ok((bytes, parsed))
}

fn said(published: &Published, p: &Publication) {
    match published {
        Published::Stored { levels, outcomes } => eprintln!(
            "published {} as {} ({}) generation {} attempt {}: {levels} levels, {outcomes} rule \
             outcomes",
            p.portal, p.publisher, p.via, p.generation, p.attempt
        ),
        Published::Already => eprintln!(
            "{} generation {} attempt {} was already published with this report",
            p.portal, p.generation, p.attempt
        ),
        Published::Stale(why) => eprintln!("{PREFIX}not published: {why}"),
    }
}

/// The proxy's URL, unless empty: an empty `DX_PROXY_URL` means direct.
fn proxied(proxy: &Proxy) -> Option<&str> {
    proxy.url.as_deref().filter(|u| !u.is_empty())
}

fn client(url: &str, proxy: &Proxy) -> Result<Client, Exit> {
    Ok(Client::new(url, proxy.audience.as_deref())?)
}

async fn publish(contract: Contract, report: &Path, keep: u32, proxy: &Proxy) -> Result<(), Exit> {
    let (bytes, parsed) = load_report(report)?;
    if let Some(url) = proxied(proxy) {
        let answer = client(url, proxy)?.publish(bytes).await?;
        let message = answer["message"].as_str().unwrap_or_default();
        if answer["outcome"] == "stale" {
            eprintln!("{PREFIX}{message}");
        } else {
            eprintln!("{message}");
        }
        return Ok(());
    }
    if !parsed["publication"]["portal"]
        .as_str()
        .is_some_and(report::portal_name)
    {
        return Err(Exit::Failed(format!(
            "{} names no valid publication.portal",
            report.display()
        )));
    }
    let claim = report::publisher(&parsed)?.ok_or_else(|| {
        Exit::Refused(format!(
            "{} names no publisher: set `portal.identity` in the portal's seikika.yaml \
             (for GitHub Actions, `identity: {{provider: github}}`) and build it again",
            report.display()
        ))
    })?;
    let p = Publication::new(bytes, &parsed, &claim)?;
    let store = store(contract, 1).await?;
    store.migrate().await?;
    let done = store.publish(&p, keep).await?;
    said(&done, &p);
    Ok(())
}

async fn read(
    contract: Contract,
    portal: &str,
    publisher: &PortalId,
    proxy: &Proxy,
) -> Result<(), Exit> {
    let bytes = match proxied(proxy) {
        Some(url) => client(url, proxy)?.read(portal, publisher).await?,
        None => store(contract, 1).await?.read(portal, publisher).await?.1,
    };
    let mut out = std::io::stdout().lock();
    out.write_all(&bytes)
        .and_then(|()| out.flush())
        .map_err(|e| Exit::Failed(e.to_string()))
}

async fn audit(contract: Contract, proxy: &Proxy) -> Result<(), Exit> {
    let (ok, problems) = match proxied(proxy) {
        Some(url) => {
            let a = client(url, proxy)?.audit().await?;
            let list = |k: &str| -> Vec<String> {
                a[k].as_array()
                    .map(|v| {
                        v.iter()
                            .filter_map(|s| s.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            (list("ok"), list("problems"))
        }
        None => store(contract, 1).await?.audit().await?,
    };
    for name in &ok {
        eprintln!("ok  {name}");
    }
    for problem in &problems {
        eprintln!("problem  {problem}");
        if std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true") {
            println!("::warning title=DX publication::{problem}");
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Exit::Refused(format!(
            "{} problem(s) in {} current publication(s)",
            problems.len(),
            ok.len() + problems.len()
        )))
    }
}

async fn serve(
    contract: Contract,
    policy: &Path,
    listen: Option<String>,
    connections: u32,
    serving: Serving,
    check: bool,
) -> Result<(), Exit> {
    let text = std::fs::read_to_string(policy)
        .map_err(|e| Exit::Failed(format!("{}: {e}", policy.display())))?;
    let policy = Policy::parse(&text).map_err(|e| Exit::Failed(format!("the policy: {e}")))?;
    let verifier = Verifier::new(&policy.audience, policy.issuers.clone())
        .map_err(|e| Exit::Failed(format!("the policy: {e}")))?;
    if check {
        eprintln!(
            "the policy admits {} publisher(s) and {} reader(s) with tokens for {} from {} \
             issuer(s), {} requests a minute each",
            policy.publishers.len(),
            policy.readers.len(),
            policy.audience,
            policy.issuers.len(),
            policy.limits.requests_per_minute
        );
        return Ok(());
    }
    let store = store(contract, connections).await?;
    // The proxy is the one writer that migrates, before it serves anyone.
    store.migrate().await?;
    let listen = listen.unwrap_or_else(|| {
        format!(
            "0.0.0.0:{}",
            std::env::var("PORT").unwrap_or_else(|_| "8080".into())
        )
    });
    let app = Arc::new(App::new(policy, Arc::new(verifier), store));
    run(app, &listen, serving).await.map_err(Exit::Failed)
}

async fn main_(cli: Cli) -> Result<(), Exit> {
    let contract = match &cli.contract {
        Some(file) => seikika_dx::contract::from_file(file).map_err(Exit::Failed)?,
        None => seikika_dx::contract::builtin(),
    };
    match cli.command {
        Command::Publish {
            report,
            keep,
            proxy,
        } => publish(contract, &report, keep, &proxy).await,
        Command::Read {
            portal,
            publisher,
            proxy,
        } => read(contract, &portal, &publisher, &proxy).await,
        Command::Audit { proxy } => audit(contract, &proxy).await,
        Command::Migrate => {
            let level = store(contract.clone(), 1).await?.migrate().await?;
            eprintln!(
                "ok {} at level {}: the store is at level {level}",
                contract.name,
                contract.level()
            );
            Ok(())
        }
        Command::Verify { role } => {
            let role = match role {
                As::Writer => Role::Writer,
                As::Reader => Role::Reader,
            };
            let level = store(contract.clone(), 1).await?.verify(role).await?;
            eprintln!(
                "ok {} as {} at level {}: the store is at level {level}",
                contract.name,
                role.name(),
                contract.level()
            );
            Ok(())
        }
        Command::Serve {
            policy,
            listen,
            connections,
            max_clients,
            header_timeout,
            check,
        } => {
            let serving = Serving {
                connections: max_clients,
                header_timeout: std::time::Duration::from_secs(header_timeout),
            };
            serve(contract, &policy, listen, connections, serving, check).await
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{PREFIX}{e}");
            return ExitCode::from(2);
        }
    };
    match runtime.block_on(main_(cli)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Exit::Refused(m)) => {
            eprintln!("{PREFIX}{m}");
            ExitCode::from(1)
        }
        Err(Exit::Failed(m)) => {
            eprintln!("{PREFIX}{m}");
            ExitCode::from(2)
        }
    }
}
