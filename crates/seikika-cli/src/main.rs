// The `seikika` binary (docs/v1-spec.md §7.7).

#[cfg(feature = "local")]
mod action_tests;
#[cfg(feature = "local")]
mod assess;
#[cfg(feature = "local")]
mod authoring;
#[cfg(feature = "local")]
mod catalog_check;
#[cfg(feature = "local")]
mod causes;
#[cfg(feature = "client")]
mod client;
#[cfg(feature = "local")]
mod connector_snapshot;
#[cfg(any(feature = "local", feature = "server"))]
mod contract;
#[cfg(feature = "local")]
mod coverage;
#[cfg(feature = "local")]
mod display;
#[cfg(feature = "local")]
mod fixture_sets;
#[cfg(feature = "local")]
mod init;
#[cfg(any(feature = "local", feature = "packages"))]
mod install;
#[cfg(feature = "local")]
mod judged;
#[cfg(feature = "local")]
mod lifecycle;
#[cfg(feature = "local")]
mod meta;
#[cfg(feature = "local")]
mod model;
#[cfg(feature = "local")]
mod mutations;
#[cfg(feature = "packages")]
mod oci;
#[cfg(feature = "local")]
mod package_evidence;
#[cfg(feature = "local")]
mod plan;
#[cfg(feature = "local")]
mod portal;
#[cfg(feature = "local")]
mod rebellion;
#[cfg(feature = "local")]
mod report;
#[cfg(feature = "local")]
mod resolve;
#[cfg(feature = "local")]
mod resync;
#[cfg(feature = "local")]
mod run;
#[cfg(feature = "client")]
mod sql;
#[cfg(feature = "local")]
mod standards_graph;
#[cfg(feature = "packages")]
mod template;
#[cfg(feature = "local")]
mod tools;
#[cfg(feature = "local")]
mod verify;
#[cfg(feature = "local")]
mod voice;
#[cfg(feature = "local")]
mod waivers;

#[cfg(any(feature = "local", feature = "packages"))]
use clap::ValueEnum;
use clap::{CommandFactory, Parser, Subcommand};
#[cfg(feature = "server")]
#[cfg(unix)]
use seikika_serve::detach;
#[cfg(feature = "server")]
use seikika_serve::server;

/// mimalloc, not the system allocator: the recompute allocates from every thread, and glibc's
/// malloc was 38% of its profile (docs/research-log/2026-11-20-scale-profile.md).
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
#[cfg(any(feature = "local", feature = "server", feature = "packages"))]
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "seikika", version)]
#[cfg_attr(
    feature = "server",
    command(
        about = "Agent-first internal developer portal",
        after_help = "Use seikika <command> --help for options and subcommands. For machine-readable command and MCP tool descriptions, run seikika describe."
    )
)]
#[cfg_attr(
    not(feature = "server"),
    command(
        about = "Seikika • use --help to list installed commands",
        after_help = "Run seikika describe for machine-readable commands. Install Standard for all commands and MCP tools."
    )
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

// A one-shot query should not allocate the argument trees for every
// maintainer and server command. Share the subcommand with help and describe.
#[cfg(feature = "client")]
#[derive(Parser)]
#[command(name = "seikika")]
struct SqlCli {
    #[command(subcommand)]
    command: SqlCommand,
}

#[cfg(feature = "client")]
#[derive(Subcommand)]
enum SqlCommand {
    /// Join catalog data and live resources with a read-only SQL query.
    Sql(Box<sql::Options>),
}

#[derive(Subcommand)]
enum Command {
    #[cfg(feature = "client")]
    #[command(flatten)]
    Sql(SqlCommand),
    /// Create a portal with an interactive choice of connectors and standards packages.
    #[cfg(feature = "local")]
    Init {
        /// Portal directory to create or initialize.
        #[arg(default_value = ".seikika")]
        path: PathBuf,
        /// Use the default Workspace connector and skip the prompts.
        #[arg(long, short)]
        yes: bool,
        /// Create a ratchet and pinned GitHub workflow for a command that prints SARIF (JSON argv).
        #[arg(long, conflicts_with = "yes")]
        ratchet_sarif: Option<String>,
        #[command(flatten)]
        catalog: init::catalog_files::Options,
    },
    /// Write the Backstage catalog files that repositories lack, or check a change to them.
    #[cfg(feature = "local")]
    Catalog {
        #[command(subcommand)]
        command: CatalogCommand,
    },
    /// Validate a portal: manifest schema, cross-references, action input forms, CEL, files and
    /// fixtures. Exit code 0 when valid, 1 when there are errors, 2 when it can't be loaded.
    #[cfg(feature = "local")]
    Validate {
        /// Validate every explicitly declared local component and its fixtures.
        #[arg(long)]
        tree: bool,
        /// A portal directory (containing seikika.yaml) or a manifest file.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Recompute derived state from the portal's fixtures and run its expectation files
    /// (tests/*.test.yaml), and the action cases its manifest lists under `tests`. Exit code 1 if
    /// any expectation fails.
    ///
    /// An action case runs the real lifecycle (requester, approvers, an origin that rejects the
    /// push) in a scratch clone of the repository, so nothing reaches its origin. See the action tests in
    /// examples/federated-actions/minimal-repo for the format.
    #[cfg(feature = "local")]
    Test {
        /// A portal directory (containing seikika.yaml) or a manifest file.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Replay direct score assertions in this portal and matching package suites (advisory).
        #[arg(long)]
        mutations: bool,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Show what a manifest change would do: two recomputes over the same inputs, then a diff.
    /// The inputs are the portal's fixtures, or with --remote the records of a running portal.
    #[cfg(feature = "local")]
    Plan(plan::Options),
    /// Check a deployed portal: that it is ready, runs this checkout's manifest and access model,
    /// refuses callers without a credential, holds a catalog, reads its sources and answers agents.
    /// Needs an administrator. Exits with 1 when a check fails.
    #[cfg(feature = "local")]
    Verify(verify::Options),
    /// Run the server: snapshot loop + REST API. Uses Postgres when --database-url (or
    /// DATABASE_URL) is set, otherwise an in-memory store (optionally preloaded with fixtures).
    ///
    /// Sign-in: on a loopback address callers say who they are (`--as user:<id>` on `seikika run
    /// --url` and the reads); elsewhere they need a token. `SEIKIKA_AUTH_MODE` overrides (`dev`,
    /// `token`, `iap-google`, `cloudflare-access`, `oidc`, `github`).
    ///
    /// Connectors: each in-image connector starts in its own Landlock domain. On a host without
    /// Landlock, `SEIKIKA_CONNECTOR_CONFINEMENT=best-effort` (the default) starts it unconfined
    /// and says so in `/readyz` and `/v1/connectors`; `required` refuses to start it.
    ///
    /// State: without a database, action runs are kept in `SEIKIKA_STATE_DIR` (default
    /// `~/.local/state/seikika`) under `served/<portal>/runs` and survive a restart. A portal with
    /// `federation.children` keeps their clones under `federation/` there.
    ///
    /// Approvals: a portal that approves its children's actions signs them with the key in the
    /// variable that `federation.signingKey` names. In `dev` mode it can keep a key in
    /// `served/<portal>/signing-key` instead. The key children pin is printed at start and by
    /// `seikika run --url <server>`.
    ///
    /// Stop it with Ctrl-C or SIGTERM. `--detach` runs it in the background instead: it returns once
    /// the server answers and has read its entities, for at most 15 seconds more, printing its URL,
    /// pid, log and approval key, and starts it again after a crash. `--stop` stops it.
    #[cfg(feature = "server")]
    Serve(Box<ServeArgs>),
    /// Score a repository locally: run the portal's in-image connectors once (or use its fixtures),
    /// recompute, and print every scorecard with the evidence for failing rules. With --baseline,
    /// compare against a committed results file (a ratchet): regressions exit 1, --update records
    /// improvements, --ci also fails when the file is out of date.
    #[cfg(feature = "local")]
    Report(Box<report::Options>),
    /// Discover assessment obligations and verify judgments for a lifecycle moment.
    #[cfg(feature = "local")]
    Lifecycle {
        #[command(subcommand)]
        what: lifecycle::Command,
    },
    /// Compile an agent skill or check one draft entity against its recipe.
    #[cfg(feature = "local")]
    Skills(authoring::Options),
    /// How a kind's entities are shown: `display show KIND` prints its display keys, and
    /// `--resolved` the page its entities get, marking the file that set each key.
    #[cfg(feature = "local")]
    Display(display::Options),
    /// Inspect a standard assignment, declare a scoped objection, or review its decision record.
    #[cfg(feature = "local")]
    Rebellion(rebellion::Options),
    /// Preview and run a self-service action without a server, in a repo or parent portal:
    /// `seikika run` lists the actions, `seikika run <action> --input k=v` previews (effects and a
    /// confirm token), `--confirm <token>` runs it and verifies its postcondition, and a child
    /// portal's actions are dispatched to the child (federation).
    ///
    /// A parent portal (`federation.children`) holds approvals in its checkout: `--as <person>`
    /// requests, `--approve <run>` or `--reject <run>` decides, and the last approval signs the
    /// grant with the key `seikika run` lists and runs the child. Use the preview to check the target,
    /// effects and required approvals before requesting a change.
    #[cfg(feature = "local")]
    Run(Box<run::Options>),
    /// Send a portal's fixtures to a running server through the ingest API (one batch per
    /// connector, then native values), and wait for the snapshot that contains them.
    #[cfg(feature = "server")]
    Push {
        /// A portal directory (containing seikika.yaml) or a manifest file.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// The running server.
        #[arg(long, default_value = "http://127.0.0.1:8080")]
        url: String,
    },
    /// Read one entity (fields and where each came from).
    #[cfg(feature = "client")]
    Get {
        /// Entity id, e.g. repository:payments-api.
        id: String,
        /// Comma-separated fields to return (default: every visible field).
        #[arg(long)]
        fields: Option<String>,
        #[command(flatten)]
        remote: Remote,
    },
    /// Entities of a kind matching a CEL filter over `entity` (and `scores`).
    #[cfg(feature = "client")]
    Query {
        /// Entity kind, e.g. Repository.
        #[arg(long)]
        kind: String,
        /// CEL over `entity` and `scores['<scorecard>']` ({level, rules}); keeps matches.
        #[arg(long)]
        filter: Option<String>,
        /// Comma-separated fields to return (default: every visible field).
        #[arg(long)]
        fields: Option<String>,
        #[command(flatten)]
        remote: Remote,
    },
    /// Find entities by name or title.
    #[cfg(feature = "client")]
    Search {
        /// Text to find in entity ids and titles.
        query: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// List named catalog collections or page through the visible entities in one collection.
    #[cfg(feature = "client")]
    Collection {
        /// Collection name. Omit to list all collection definitions.
        name: Option<String>,
        /// Continue after this member ID.
        #[arg(long, requires = "name")]
        after: Option<String>,
        /// Snapshot returned by the first read. A changed snapshot requires restarting pagination.
        #[arg(long, requires = "name")]
        snapshot: Option<String>,
        /// Number of members per page, from 1 to 1000.
        #[arg(long, requires = "name", value_parser = clap::value_parser!(u32).range(1..=1000))]
        limit: Option<u32>,
        #[command(flatten)]
        remote: Remote,
    },
    /// Neighbours of an entity.
    #[cfg(feature = "client")]
    Graph {
        /// Entity id.
        id: String,
        /// How many hops to follow (1 to 3).
        #[arg(long, default_value_t = 1)]
        depth: u64,
        /// Only follow edges with this relation name, e.g. dependsOn (default: every relation).
        #[arg(long)]
        relation: Option<String>,
        /// Follow outgoing edges, incoming edges or both.
        #[arg(long, default_value = "both", value_parser = ["in", "out", "both"])]
        direction: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// Who owns an entity, and why where CODEOWNERS files are read.
    #[cfg(feature = "client")]
    Owner {
        /// Entity id.
        id: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// Why a field has its value (--field) or why a rule passes or fails (--rule scorecard/rule).
    #[cfg(feature = "client")]
    Explain {
        /// Entity id.
        id: String,
        /// Field to explain.
        #[arg(long)]
        field: Option<String>,
        /// Rule to explain, as <scorecard>/<rule>.
        #[arg(long)]
        rule: Option<String>,
        #[command(flatten)]
        remote: Remote,
    },
    /// Scorecard levels and rule outcomes for one entity.
    #[cfg(feature = "client")]
    Score {
        /// Entity id.
        id: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// One scorecard across every entity: level counts, failing rules and evidence (a work list).
    /// Without a name, lists the scorecards.
    #[cfg(feature = "client")]
    Scorecard {
        /// Scorecard name.
        name: Option<String>,
        /// Explain whether this entity falls within the scorecard's scope.
        #[arg(long, requires = "name", conflicts_with_all = ["rule", "outcome", "level"])]
        entity: Option<String>,
        /// Only entities where this rule has --outcome (default fail).
        #[arg(long)]
        rule: Option<String>,
        /// Outcome to match for --rule: fail, pass or unknown.
        #[arg(long)]
        outcome: Option<String>,
        /// Only entities at this level.
        #[arg(long)]
        level: Option<String>,
        #[command(flatten)]
        remote: Remote,
    },
    /// One campaign's progress over existing scorecards (entities still missing the goal).
    /// Without a name, lists the campaigns.
    #[cfg(feature = "client")]
    Campaign {
        /// Campaign name.
        name: Option<String>,
        /// Run this portal locally instead of asking a server (a repo portal: no server needed).
        #[arg(long)]
        #[cfg(feature = "local")]
        portal: Option<PathBuf>,
        /// With --portal: the baseline whose recorded campaign starts the paydown is counted from.
        #[arg(long, requires = "portal")]
        #[cfg(feature = "local")]
        baseline: Option<PathBuf>,
        /// With --portal: connectors not to run (comma-separated).
        #[arg(long, value_delimiter = ',', requires = "portal")]
        #[cfg(feature = "local")]
        skip: Vec<String>,
        #[command(flatten)]
        remote: Remote,
    },
    /// Ask the connectors behind an entity to re-read it, and wait for the fresh snapshot.
    #[cfg(feature = "client")]
    Refresh {
        /// Entity id.
        id: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// Actions available on an entity.
    #[cfg(feature = "client")]
    Actions {
        /// Entity id.
        id: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// Your inbox in the portal: approvals waiting on you, how your runs ended, and what
    /// connectors sent you.
    #[cfg(feature = "client")]
    Notifications {
        /// Include what you have already read.
        #[arg(long)]
        all: bool,
        /// Maximum number of results.
        #[arg(long)]
        limit: Option<u8>,
        #[command(flatten)]
        remote: Remote,
    },
    /// A stdio MCP server bridging to the portal's /mcp endpoint.
    #[cfg(feature = "client")]
    Mcp {
        #[command(flatten)]
        remote: Remote,
    },
    /// Connector tools.
    #[cfg(feature = "local")]
    Connector {
        #[command(subcommand)]
        command: ConnectorCommand,
    },
    /// Manage personal access tokens.
    #[cfg(feature = "server")]
    Token {
        #[command(subcommand)]
        command: TokenCommand,
    },
    /// Recompute derived state from fixtures and print a summary, or write the reference-format
    /// files (expected/*.json, authz/tuples.expected.json) to --out.
    #[cfg(feature = "local")]
    Derive {
        /// A portal directory (containing seikika.yaml) or a manifest file.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Directory to write the reference-format files to.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Resolve files to their language, the units that own them and what checks them, from the
    /// portal's `languages` section and the checkout alone (no connector runs). Paths may not
    /// exist yet. With --records, print the whole checkout as the `language` and `unit` records
    /// (NDJSON) that feed the reserved Language and Unit kinds.
    /// For a repository inventory and combined language shares, use `seikika tools overview`.
    #[cfg(feature = "local")]
    Resolve(resolve::Options),
    /// Print Seikika's own interfaces (CLI commands and built-in MCP tools) as connector record
    /// messages (NDJSON), for contract snapshots and the Seikika-for-Seikika portal; or, with
    /// `scorecards`, a portal's scorecards and rules.
    #[cfg_attr(
        not(feature = "server"),
        command(about = "Print the installed CLI commands as NDJSON")
    )]
    #[cfg_attr(
        all(feature = "server", not(feature = "local")),
        command(about = "Print the installed CLI commands and MCP tools as NDJSON")
    )]
    Describe {
        #[command(subcommand)]
        #[cfg(feature = "local")]
        what: Option<DescribeWhat>,
    },
    /// Agent assessments: brief your coding agent on an entity, check the assessment files it
    /// writes, or push them to a server. Seikika calls no model; your agent does the judging.
    #[cfg(feature = "local")]
    Assess {
        #[command(subcommand)]
        what: Box<AssessWhat>,
    },
    /// Fetch the portal's packages (`github:` from git, `oci://` from a registry with your Docker
    /// credentials, or `github:` from SEIKIKA_PACKAGE_MIRROR) and its released executable
    /// connectors for this platform, verify them against seikika.lock (pinning them the first
    /// time, and renewing a package pin in the old format), and unpack them into the cache. It also fetches the first-party connectors this
    /// machine lacks from the release of this CLI, and the OpenFGA server when the portal has
    /// permissions.
    #[cfg(feature = "packages")]
    Install {
        /// A portal directory (containing seikika.yaml) or a manifest file.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Fail instead of pinning packages or connectors that seikika.lock doesn't list yet (for
        /// CI).
        #[arg(long)]
        frozen: bool,
    },
    /// Copy a package into the portal (`<portal>/packages/<name>`, without its tests) so the portal
    /// needs no network: from a directory, or a `github:` or `oci://` package `seikika install`
    /// cached.
    #[cfg(feature = "packages")]
    Vendor {
        /// A package directory, `github:owner/repo[/subdir]@version` or
        /// `oci://registry/repository:tag`.
        spec: String,
        /// The portal to vendor it into (a directory containing seikika.yaml).
        #[arg(long, default_value = ".")]
        portal: PathBuf,
    },
    /// Print the identity this portal's reports would carry if published from here: the claim its
    /// `portal.identity` provider makes in this environment, as JSON. Exit 1 when the manifest
    /// declares an identity but its provider's environment is absent (outside its CI, say), and
    /// 2 when the claim fails, such as a forge token that does not verify.
    #[cfg(feature = "local")]
    Identity {
        /// A portal directory (containing seikika.yaml) or a manifest file.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Schema contracts for a database that several clients share: `check` a contract file (with
    /// `--against REV`, that it is a compatible change), `migrate` a Postgres database, `verify` that
    /// a client may use it, and `guard` SQL for a client's own transaction. Exit 1 refuses.
    #[cfg(any(feature = "local", feature = "server"))]
    Contract {
        #[command(subcommand)]
        command: contract::Command,
    },
    /// Bring Backstage software templates to a portal.
    #[cfg(feature = "packages")]
    Template {
        #[command(subcommand)]
        command: template::Command,
    },
    /// Inventory checkouts and review their tools, or install the tools pinned by a portal.
    #[cfg(feature = "local")]
    Tools {
        #[command(subcommand)]
        command: ToolsCommand,
    },
    /// Check that every in-image connector resolves and finds its prerequisites (a runner job's
    /// `check`), whether this host would confine it (Landlock), and that every declared tool is at
    /// its pinned version; exit 1 when something is missing.
    #[cfg(feature = "local")]
    Doctor {
        /// A portal directory (containing seikika.yaml) or a manifest file.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Print the mise `[tools]` section that installs the declared tools instead.
        #[arg(long)]
        mise: bool,
    },
}

#[cfg(feature = "local")]
#[derive(Subcommand)]
enum AssessWhat {
    /// What to judge an entity on: the rubric's criteria, the entity's facts, its subject hash, and
    /// a template and file path for the assessment.
    Brief(assess::Brief),
    /// Validate the portal's assessments/ files and list, per rubric, which entities are assessed
    /// (fresh), assessed against an older version (stale), or not assessed (missing).
    Check(assess::Check),
    /// What a rubric edit does to the assessments made with it: each criterion's change against a
    /// base portal (added, removed, renamed, revised, reworded) and how many assessments become
    /// due. Reworded criteria keep their verdicts; review that they still ask the same thing.
    Impact(assess::Impact),
    /// The open findings of the portal's assessments (each fail or unsure verdict, with a stable
    /// id), who owns each and whether it awaits a fresh pass; with --changed-since, how each
    /// finding closed since the base, failing when one closed without a fresh pass.
    Findings(assess::Findings),
    /// Whether an assessor can be trusted on a rubric: with --brief, the rubric's calibration
    /// cases without their expected verdicts; otherwise each assessor's runs scored for agreement
    /// (Gwet's AC1), fail recall and stability against the rubric's bars.
    Calibrate(assess::Calibrate),
    /// Re-pin an existing assessment to the entity's current version after you re-read the
    /// sources and every verdict still holds: updates subjectHash, rubricHash and `at`, and adds
    /// you to `contributors`. Edit the verdicts instead when one no longer holds.
    Refresh {
        /// Entity id, e.g. crate:seikika-api.
        entity: String,
        /// Who re-checked the verdicts (added to `contributors`), e.g. claude-code.
        #[arg(long)]
        by: String,
        /// Rubric name (default: the only rubric for the entity's kind).
        #[arg(long)]
        rubric: Option<String>,
        /// A portal directory (containing seikika.yaml) or a manifest file.
        #[arg(long, default_value = ".")]
        portal: PathBuf,
        /// Use the portal's fixtures instead of running its connectors.
        #[arg(long)]
        fixtures: bool,
        /// Connectors not to run (comma-separated), e.g. a slow runner.
        #[arg(long, value_delimiter = ',')]
        skip: Vec<String>,
    },
    /// Validate assessment files and push them to a running server as `assessment` records of a
    /// remote connector (for portals whose assessments live in Postgres, not in a repository).
    Submit {
        /// Assessment files (YAML or JSON).
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// The portal whose rubrics the files must match.
        #[arg(long, default_value = ".")]
        portal: PathBuf,
        /// The running server.
        #[arg(long, env = "SEIKIKA_URL", default_value = "http://127.0.0.1:8080")]
        url: String,
        /// The connector the records belong to (dev servers, without a token): by default the
        /// core's, which feeds the reserved `Assessment` kind.
        #[arg(long, default_value = "seikika-assessments")]
        connector: String,
        /// That connector's token.
        #[arg(long, env = "SEIKIKA_CONNECTOR_TOKEN", hide_env_values = true)]
        token: Option<String>,
    },
}

#[cfg(feature = "local")]
#[derive(Subcommand)]
enum DescribeWhat {
    /// Every part of portals as records — `kind`, `field`, `connector`, `scorecard`, `rule`: manifest
    /// facts, content hashes, usage, CEL size and loops, test coverage, outcomes over fixtures and
    /// (with --results) on real data.
    #[command(alias = "scorecards")]
    Portal {
        /// Portal directories to describe.
        #[arg(required = true)]
        portals: Vec<PathBuf>,
        /// A portal's results file for live outcomes, as PORTAL=FILE (repeatable).
        #[arg(long)]
        results: Vec<String>,
    },
}

/// CLI read commands and the MCP tool each one calls (they share one authorization path, D61).
#[cfg(not(feature = "client"))]
const CLI_MCP_TOOLS: &[(&str, &str)] = &[];

#[cfg(feature = "client")]
const CLI_MCP_TOOLS: &[(&str, &str)] = &[
    ("get", "get"),
    ("query", "query"),
    ("collection", "catalog_collection"),
    ("search", "search"),
    ("graph", "graph"),
    ("owner", "owner_of"),
    ("explain", "explain"),
    ("score", "scorecard_status"),
    ("scorecard", "scorecard_report"),
    ("campaign", "campaign_report"),
    ("refresh", "refresh_entity"),
    ("actions", "list_actions"),
    ("notifications", "list_notifications"),
];

#[cfg(feature = "client")]
#[derive(clap::Args, Clone)]
struct Remote {
    /// Portal URL.
    #[arg(long, env = "SEIKIKA_URL", default_value = "http://127.0.0.1:8080")]
    url: String,
    /// Personal access token.
    #[arg(long, env = "SEIKIKA_TOKEN", hide_env_values = true)]
    token: Option<String>,
    /// Dev servers only: act as this user.
    #[arg(long = "as", env = "SEIKIKA_AS")]
    as_user: Option<String>,
    /// Output: md (default), json or yaml.
    #[arg(short = 'o', long, default_value = "md")]
    output: String,
}

#[cfg(feature = "client")]
impl Remote {
    fn target(&self) -> client::Target {
        client::Target {
            url: self.url.trim_end_matches('/').to_owned(),
            token: self.token.clone(),
            as_user: self.as_user.clone(),
        }
    }
}

#[cfg(feature = "local")]
#[derive(Subcommand)]
enum ConnectorCommand {
    /// Run the conformance kit against a connector binary in in-image (stdio) mode. Its config
    /// comes from the portal manifest (with --config overriding it as JSON). With --all, start
    /// every in-image connector instance and surface of the portal instead.
    Test {
        /// The connector's name in the manifest.
        #[arg(long, required_unless_present = "all")]
        name: Option<String>,
        /// Start every in-image connector instance in the portal with its own config, and check
        /// only its `register` message: that its capabilities name just that instance's `records`
        /// kinds. Start every surface with its own config too, and check that it says where it
        /// listens. Each program is found as `serve` finds it. Runs no resync.
        #[arg(long, conflicts_with_all = ["name", "config", "program"])]
        all: bool,
        /// Portal directory or manifest.
        #[arg(long, default_value = ".")]
        portal: PathBuf,
        /// JSON merged over the manifest's connector config (e.g. an apiUrl for a mock).
        #[arg(long)]
        config: Option<String>,
        /// The connector program and its arguments.
        #[arg(required_unless_present = "all", last = true)]
        program: Vec<String>,
    },
    /// Read one kind of a portal's connector in full now, as an administrator. The portal keeps the
    /// records when a read leaves out nearly all of a kind; --accept-removals lets that read
    /// remove them.
    Resync {
        /// The connector's name in the manifest.
        name: String,
        /// The record kind to read.
        #[arg(long)]
        kind: String,
        /// Remove the records that the source no longer has, up to this many. Take the number
        /// from what this command says is kept, after you have checked the source.
        #[arg(long, value_name = "COUNT")]
        accept_removals: Option<usize>,
        #[command(flatten)]
        remote: Remote,
    },
    /// Run one resync of a portal's connector and print its records (NDJSON): what a tool
    /// reported before any rule reads it. Lint records carry `command`, which reproduces their
    /// findings with the tool alone.
    Records {
        /// The connector's name in the manifest.
        #[arg(long)]
        name: String,
        /// Portal directory or manifest.
        #[arg(long, default_value = ".")]
        portal: PathBuf,
        /// Exit with 1 after printing the records when the connector logs an error, such as a file
        /// that it cannot read. For a check in CI.
        #[arg(long)]
        strict: bool,
    },
    /// Drive a connector binary over stdio: one `resync` of the named kinds, print each `record`
    /// as NDJSON (`kind`, `externalId`, `data`). No portal required — for local dumps while
    /// authoring. Pass config with --config (JSON) or rely on SEIKIKA_CONNECTOR_CONFIG in the
    /// environment. Use `--format catalog` to emit harness-shaped `{kind,id,data}` lines (catalog
    /// `id` = `externalId` with a leading `{kind}:` stripped) and `--out` to write a file.
    Drive {
        /// Record kinds to resync (comma-separated), e.g. project,issue.
        #[arg(long, value_delimiter = ',')]
        kinds: Vec<String>,
        /// JSON object set as SEIKIKA_CONNECTOR_CONFIG for the child.
        #[arg(long)]
        config: Option<String>,
        /// Output shape: `records` (default) or `catalog` (`kind`/`id`/`data`, sorted).
        #[arg(long, default_value = "records", value_parser = ["records", "catalog"])]
        format: String,
        /// Write NDJSON to this path instead of stdout (parent dirs must exist).
        #[arg(long)]
        out: Option<PathBuf>,
        /// The connector program and its arguments.
        #[arg(required = true, last = true)]
        program: Vec<String>,
    },
}

#[cfg(feature = "local")]
#[derive(Subcommand)]
enum ToolsCommand {
    /// Summarize languages, packages and standards evidence across Git checkouts.
    Overview(coverage::standards::overview::Options),
    /// Review file types, scorecard coverage, or team check runs.
    Coverage(coverage::standards::Options),
    /// Install every tool the portal pins that isn't already on the PATH at its version, by
    /// running an installer: mise, uv, pipx or pip (auto: the first available that the tool
    /// declares an id for). Then run `seikika doctor`.
    Install {
        /// A portal directory (containing seikika.yaml) or a manifest file.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// The installer: auto, mise, uv, pipx or pip (aqua installs from `tools config --for aqua`).
        #[arg(long, default_value = "auto")]
        via: String,
        /// Print the install commands without running them.
        #[arg(long)]
        dry_run: bool,
    },
    /// Print an installer's input from the portal's pins: a mise `[tools]` table, an aqua.yaml
    /// package list, or PyPI requirements (for uv, pipx or pip).
    Config {
        /// A portal directory (containing seikika.yaml) or a manifest file.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Installer format: mise, aqua or pypi.
        #[arg(long = "for")]
        installer: String,
    },
}

#[cfg(feature = "local")]
#[derive(Subcommand)]
enum CatalogCommand {
    /// Draft a `catalog-info.yaml` for each repository from its CODEOWNERS, and one file with the
    /// groups and users from a list of memberships. A file that exists is never changed.
    Draft(init::catalog_draft::Options),
    /// Check a change to a repository's catalog files before it is merged. Exits with 1 when the
    /// merge would remove or freeze an entity, or give it to somebody by mistake, and says in
    /// which file. In a pull request on GitHub or a merge request on GitLab it needs no options.
    Check(catalog_check::Options),
}

#[cfg(feature = "server")]
#[derive(Subcommand)]
enum TokenCommand {
    /// Create a token for a user (the subject: a login or an email) and print it once.
    Create {
        /// The token's subject: a login or an email.
        #[arg(long)]
        user: String,
        /// A note to recognise the token by.
        #[arg(long)]
        label: Option<String>,
        /// Narrow the token to one scope: `report:read` lets it read the report and nothing
        /// else (a parent portal's reader token); `read` lets it read `/v1`, ask for
        /// refreshes and use surfaces, such as the Backstage-compatible API, and write nothing.
        #[arg(long)]
        scope: Option<String>,
        /// Refuse the token after this long: a whole number and s, m, h or d (`90d`).
        #[arg(long)]
        expires_in: Option<String>,
        /// The portal's Postgres, where token hashes are stored.
        #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
        database_url: String,
    },
    /// List the tokens in the database: whose they are, and whether they still work.
    List {
        /// Only this subject's tokens.
        #[arg(long)]
        user: Option<String>,
        /// The portal's Postgres, where token hashes are stored.
        #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
        database_url: String,
    },
    /// Revoke tokens, from the next request on: some by id, or all of one user's.
    Revoke {
        /// Ids that `seikika token list` prints.
        #[arg(required_unless_present = "user", conflicts_with = "user")]
        ids: Vec<String>,
        /// Revoke every token of this subject. A person can hold one under a login and another
        /// under an email.
        #[arg(long)]
        user: Option<String>,
        /// The portal's Postgres, where token hashes are stored.
        #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
        database_url: String,
    },
}

#[cfg(feature = "local")]
#[derive(Clone, Copy, ValueEnum)]
enum PlanFormat {
    Md,
    Json,
}

#[cfg(any(feature = "local", feature = "packages"))]
#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Format {
    Text,
    Json,
}

/// A reader that closed the pipe (`seikika describe portal . | head`) ends the command quietly,
/// with the status a process killed by SIGPIPE has, instead of a panic and a backtrace.
fn quiet_on_closed_pipe() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info
            .payload()
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| info.payload().downcast_ref::<&str>().copied())
            .unwrap_or("");
        if msg.starts_with("failed printing to stdout") && msg.contains("Broken pipe") {
            std::process::exit(141);
        }
        default(info);
    }));
}

/// The read commands: each is one MCP tool call against a server or a local portal.
#[cfg(feature = "client")]
fn read_call(c: &Command) -> Option<(&Remote, &'static str, serde_json::Value)> {
    use serde_json::json;
    Some(match c {
        Command::Get { id, fields, remote } => (remote, "get", json!({"id": id, "fields": fields})),
        Command::Query {
            kind,
            filter,
            fields,
            remote,
        } => (
            remote,
            "query",
            json!({"kind": kind, "filter": filter, "fields": fields}),
        ),
        Command::Search { query, remote } => (remote, "search", json!({"query": query})),
        Command::Collection {
            name,
            after,
            snapshot,
            limit,
            remote,
        } => (
            remote,
            "catalog_collection",
            json!({"name": name, "after": after, "snapshot": snapshot, "limit": limit}),
        ),
        Command::Graph {
            id,
            depth,
            relation,
            direction,
            remote,
        } => (
            remote,
            "graph",
            json!({"id": id, "depth": depth, "relation": relation, "direction": direction}),
        ),
        Command::Owner { id, remote } => (remote, "owner_of", json!({"id": id})),
        Command::Explain {
            id,
            field,
            rule,
            remote,
        } => (
            remote,
            "explain",
            json!({"id": id, "field": field, "rule": rule}),
        ),
        Command::Score { id, remote } => (remote, "scorecard_status", json!({"id": id})),
        Command::Scorecard {
            name,
            entity,
            rule,
            outcome,
            level,
            remote,
        } => (
            remote,
            "scorecard_report",
            json!({"scorecard": name, "entity": entity, "rule": rule, "outcome": outcome, "level": level}),
        ),
        Command::Campaign {
            name,
            #[cfg(feature = "local")]
                portal: None,
            remote,
            ..
        } => (remote, "campaign_report", json!({"campaign": name})),
        Command::Refresh { id, remote } => (remote, "refresh_entity", json!({"id": id})),
        Command::Actions { id, remote } => (remote, "list_actions", json!({"id": id})),
        Command::Notifications { all, limit, remote } => (
            remote,
            "list_notifications",
            json!({"all": all, "limit": limit}),
        ),
        _ => return None,
    })
}

/// Review checkout evidence or install a portal's pinned tools.
#[cfg(feature = "local")]
fn tools_command(command: ToolsCommand) -> ExitCode {
    match command {
        ToolsCommand::Overview(opts) => {
            coverage::standards::overview::run(opts).unwrap_or_else(fail)
        }
        ToolsCommand::Coverage(opts) => coverage::standards::run(opts),
        ToolsCommand::Install { path, via, dry_run } => tools::install(&path, &via, dry_run),
        ToolsCommand::Config { path, installer } => tools::config(&path, &installer),
    }
}

#[cfg(feature = "local")]
fn campaign_command(
    portal: &std::path::Path,
    name: Option<String>,
    baseline: Option<std::path::PathBuf>,
    skip: &[String],
    remote: &Remote,
) -> ExitCode {
    report::campaign_local(
        portal,
        name.as_deref(),
        baseline.as_deref(),
        skip,
        &remote.output,
    )
}

#[cfg(feature = "server")]
fn serve_command(o: ServeArgs) -> ExitCode {
    let listen = server::listen_addr(o.listen.as_deref(), std::env::var("PORT").ok().as_deref());
    #[cfg(unix)]
    if o.stop {
        return detach::stop(&o.path);
    } else if o.detach {
        return detach::start(
            &o.path,
            &listen,
            o.database_url,
            o.store_command,
            o.fixtures,
        );
    } else if o.keep {
        return detach::keep(&o.path, &listen, o.fixtures);
    }
    #[cfg(not(unix))]
    if o.stop || o.detach {
        return fail("--detach and --stop need a Unix host; use a service manager");
    }
    server::serve(
        &o.path,
        &listen,
        o.database_url,
        o.store_command,
        o.fixtures,
    )
}

#[cfg(feature = "server")]
#[derive(clap::Args)]
struct ServeArgs {
    /// A portal directory (containing seikika.yaml) or a manifest file.
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Address to listen on. `SEIKIKA_LISTEN` and `--listen` win. Otherwise, when
    /// `PORT` is set, the server binds `0.0.0.0:$PORT` (the Cloud Run contract).
    /// With neither, it binds `127.0.0.1:8080`.
    #[arg(long, env = "SEIKIKA_LISTEN")]
    listen: Option<String>,
    /// Postgres URL; without it the store is in memory and lost on exit.
    #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
    database_url: Option<String>,
    /// A store adapter to keep the inputs in instead: a command speaking store protocol 1 on
    /// stdin and stdout, split on whitespace (for example `python3 sqlite_store.py inputs.db`).
    #[arg(
        long,
        env = "SEIKIKA_STORE_COMMAND",
        hide_env_values = true,
        conflicts_with = "database_url"
    )]
    store_command: Option<String>,
    /// In-memory mode only: load the portal's fixtures at start.
    #[arg(long)]
    fixtures: bool,
    /// Start in the background and return once it answers. The pid and log are kept in
    /// `served/<portal>/` under the state directory, so it survives the shell that started it.
    /// A server that crashes is started again. After a reboot, start it yourself or let the
    /// system's service manager run `seikika serve` without this option.
    #[arg(long, conflicts_with = "stop")]
    detach: bool,
    /// What `--detach` runs: keep a server running.
    #[arg(long, hide = true, conflicts_with_all = ["stop", "detach"])]
    keep: bool,
    /// Stop the server `--detach` started for this portal, and wait for it to exit.
    #[arg(long)]
    stop: bool,
}

/// `seikika identity`: the publisher claim a report built here would carry.
#[cfg(feature = "local")]
fn identity(path: &std::path::Path) -> ExitCode {
    let (root, m) = match install::manifest(path) {
        Ok(x) => x,
        Err(e) => return fail(e),
    };
    let Some(declared) = &m.portal.identity else {
        eprintln!("{} declares no portal.identity", m.portal.name);
        return ExitCode::from(1);
    };
    match seikika_api::identity::claim(&m, &root) {
        Ok(Some(claim)) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&claim).unwrap_or_default()
            );
            ExitCode::SUCCESS
        }
        Ok(None) => {
            eprintln!(
                "the {} identity provider found no environment of its own here; reports built \
                 here carry no publisher",
                declared.provider
            );
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    quiet_on_closed_pipe();
    #[cfg(feature = "client")]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("sql")) {
        let SqlCommand::Sql(options) = SqlCli::parse().command;
        return sql::run(*options);
    }
    #[cfg(feature = "portal")]
    let command = Cli::parse().command;
    #[cfg(not(feature = "portal"))]
    let command = Cli::try_parse()
        .unwrap_or_else(|error| {
            if error.kind() == clap::error::ErrorKind::InvalidSubcommand {
                eprintln!(
                    "Use seikika --help to see installed commands. Standard includes all commands."
                );
            }
            error.exit()
        })
        .command;
    // Telemetry for serve/mcp is installed in those entrypoints (Tokio runtime first).
    // Other subcommands stay quiet so stdout JSON (describe, report) stays clean.
    #[cfg(feature = "client")]
    if let Some((remote, tool, args)) = read_call(&command) {
        return client::tool(&remote.target(), tool, args, &remote.output);
    }
    match command {
        #[cfg(feature = "client")]
        Command::Sql(SqlCommand::Sql(o)) => sql::run(*o),
        #[cfg(feature = "client")]
        Command::Mcp { remote } => client::bridge(&remote.target()),
        #[cfg(feature = "server")]
        Command::Serve(o) => serve_command(*o),
        command => dispatch(command),
    }
}

fn dispatch(command: Command) -> ExitCode {
    match command {
        #[cfg(feature = "local")]
        Command::Init {
            path,
            yes,
            ratchet_sarif,
            catalog,
        } => init::run(&path, yes, ratchet_sarif.as_deref(), &catalog)
            .map(|()| ExitCode::SUCCESS)
            .unwrap_or_else(fail),
        #[cfg(feature = "local")]
        Command::Catalog { command } => catalog(&command),
        #[cfg(feature = "local")]
        Command::Validate { path, format, tree } => validate(&path, format, tree),
        #[cfg(feature = "local")]
        Command::Test {
            path,
            format,
            mutations,
        } => test(&path, format, mutations),
        #[cfg(feature = "local")]
        Command::Plan(o) => plan::run(&o),
        #[cfg(feature = "local")]
        Command::Verify(o) => verify::run(&o),
        #[cfg(feature = "local")]
        Command::Derive { path, out } => derive(&path, out.as_deref()),
        #[cfg(feature = "local")]
        Command::Resolve(o) => resolve::run(o).unwrap_or_else(fail),
        #[cfg(not(feature = "local"))]
        Command::Describe {} => describe(),
        #[cfg(feature = "local")]
        Command::Describe { what } => describe_command(what),
        #[cfg(feature = "local")]
        Command::Assess { what } => assess_command(*what),
        #[cfg(feature = "packages")]
        Command::Install { path, frozen } => install::install(&path, frozen),
        #[cfg(feature = "local")]
        Command::Doctor { path, mise } => install::doctor(&path, mise),
        #[cfg(feature = "local")]
        Command::Tools { command } => tools_command(command),
        #[cfg(any(feature = "local", feature = "server"))]
        Command::Contract { command } => contract::run(command),
        #[cfg(feature = "packages")]
        Command::Template { command } => template::command(command).unwrap_or_else(fail),
        #[cfg(feature = "local")]
        Command::Identity { path } => identity(&path),
        #[cfg(feature = "packages")]
        Command::Vendor { spec, portal } => install::vendor(&spec, &portal),
        #[cfg(feature = "server")]
        Command::Push { path, url } => server::push(&path, &url),
        #[cfg(feature = "local")]
        Command::Campaign {
            name,
            portal: Some(portal),
            baseline,
            skip,
            remote,
        } => campaign_command(&portal, name, baseline, &skip, &remote),
        #[cfg(feature = "local")]
        Command::Skills(o) => authoring::run(o),
        #[cfg(feature = "local")]
        Command::Display(o) => display::run(&o),
        #[cfg(feature = "local")]
        Command::Rebellion(o) => rebellion::run(o),
        #[cfg(feature = "local")]
        Command::Lifecycle { what } => lifecycle::run(what),
        #[cfg(feature = "local")]
        Command::Report(o) => report::run(&o),
        #[cfg(feature = "local")]
        Command::Run(o) => run::run(&o),
        #[cfg(feature = "local")]
        Command::Connector { command } => connector_command(command),
        #[cfg(feature = "server")]
        Command::Token { command } => token_command(command),
        #[cfg(any(feature = "server", feature = "client"))]
        _ => unreachable!("command already handled by main"),
    }
}

#[cfg(feature = "local")]
fn describe_command(what: Option<DescribeWhat>) -> ExitCode {
    match what {
        None => describe(),
        Some(DescribeWhat::Portal { portals, results }) => meta::describe(&portals, &results)
            .map(|()| ExitCode::SUCCESS)
            .unwrap_or_else(fail),
    }
}

#[cfg(feature = "local")]
fn connector_command(command: ConnectorCommand) -> ExitCode {
    match command {
        ConnectorCommand::Test {
            all: true, portal, ..
        } => connector_test_all(&portal),
        ConnectorCommand::Test {
            name,
            portal,
            config,
            program,
            ..
        } => connector_test(
            name.as_deref().unwrap_or_default(),
            &portal,
            config.as_deref(),
            &program,
        ),
        ConnectorCommand::Resync {
            name,
            kind,
            accept_removals,
            remote,
        } => resync::run(
            &remote.target(),
            &name,
            &kind,
            accept_removals,
            &remote.output,
        ),
        ConnectorCommand::Records {
            name,
            portal,
            strict,
        } => report::connector_records(&portal, &name, strict),
        ConnectorCommand::Drive {
            kinds,
            config,
            format,
            out,
            program,
        } => connector_drive(&kinds, config.as_deref(), &format, out.as_deref(), &program),
    }
}

#[cfg(feature = "server")]
fn token_command(command: TokenCommand) -> ExitCode {
    match command {
        TokenCommand::Create {
            user,
            label,
            scope,
            expires_in,
            database_url,
        } => server::create_token(
            &user,
            label.as_deref(),
            scope.as_deref(),
            expires_in.as_deref(),
            &database_url,
        ),
        TokenCommand::List { user, database_url } => {
            server::list_tokens(user.as_deref(), &database_url)
        }
        TokenCommand::Revoke {
            ids,
            user,
            database_url,
        } => server::revoke_tokens(&ids, user.as_deref(), &database_url),
    }
}

#[cfg(feature = "local")]
fn catalog(command: &CatalogCommand) -> ExitCode {
    match command {
        CatalogCommand::Draft(options) => init::catalog_draft::run(options)
            .map(|()| ExitCode::SUCCESS)
            .unwrap_or_else(fail),
        CatalogCommand::Check(options) => catalog_check::run(options),
    }
}

#[cfg(any(
    feature = "client",
    feature = "packages",
    all(feature = "server", not(unix))
))]
fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("{msg}");
    ExitCode::from(2)
}

#[cfg(feature = "local")]
fn test(path: &std::path::Path, format: Format, mutations: bool) -> ExitCode {
    let local = match portal::load(path) {
        Ok(l) => l,
        Err(e) => return fail(e),
    };
    let (mut results, diagnostics) = match fixture_sets::run(&local) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    match action_tests::run(path, &local.root, &local.manifest.tests) {
        Ok(r) => results.extend(r),
        Err(e) => return fail(e),
    }
    let authz_tests = local
        .manifest
        .authz
        .as_ref()
        .map(|a| a.tests.clone())
        .unwrap_or_default();
    let failed = results.iter().filter(|r| !r.passed).count();
    if format != Format::Json {
        print_baseline(path, &local, &results, &diagnostics, failed);
    }
    let empty_suite = empty_test_suite(&local, &results, &authz_tests);
    let authz_failed = authz_failures(&local.root, &authz_tests, format);
    let passed = failed == 0 && authz_failed == 0 && !empty_suite;
    let trials = if mutations && passed {
        match mutations::run(&local) {
            Ok(rows) => Some(rows),
            Err(e) => return fail(e),
        }
    } else {
        None
    };
    if format == Format::Json {
        let mut v = serde_json::json!({"results": results, "failed": failed, "diagnostics": diagnostics,
                                   "authz_tests": authz_tests});
        if mutations {
            v["mutations"] = serde_json::json!(trials);
        }
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
    } else if let Some(rows) = trials {
        mutations::print(&rows);
    }
    if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

#[cfg(feature = "local")]
fn empty_test_suite(
    local: &portal::Local,
    results: &[seikika_derive::testing::TestResult],
    authz_tests: &[String],
) -> bool {
    if !results.is_empty() || !authz_tests.is_empty() {
        return false;
    }
    if local.manifest.tests.is_empty() {
        eprintln!("no tests: list test files under `tests` or `authz.tests` in the manifest");
        return false;
    }
    eprintln!("the files under `tests` in the manifest hold no test");
    true
}

#[cfg(feature = "local")]
fn print_baseline(
    path: &std::path::Path,
    local: &portal::Local,
    results: &[seikika_derive::testing::TestResult],
    diagnostics: &[seikika_derive::Diagnostic],
    failed: usize,
) {
    let source = seikika_model::load::load(path).ok();
    for d in diagnostics {
        let defined = source
            .as_ref()
            .and_then(|src| computed_field_file(src, &local.manifest, &local.derived, d))
            .unwrap_or_default();
        println!("WARN  {}: {}{defined} [{}]", d.location, d.message, d.code);
    }
    for r in results {
        let err = r
            .error
            .as_ref()
            .map(|e| format!("  ({e})"))
            .unwrap_or_default();
        let file = if r.passed {
            String::new()
        } else {
            format!("  [{}]", r.file)
        };
        println!(
            "{}  {}: {}{err}{file}",
            if r.passed { "PASS" } else { "FAIL" },
            r.suite,
            r.name
        );
    }
    println!("{} passed, {failed} failed", results.len() - failed);
}

/// For a computed field that failed on an entity (`<id>.<field>`), where that field is declared:
/// ` (Kind.field in <file>)`, so the reader knows which portal file to edit.
#[cfg(feature = "local")]
fn computed_field_file(
    src: &seikika_model::load::Source,
    manifest: &seikika_model::Manifest,
    derived: &seikika_derive::Derived,
    d: &seikika_derive::Diagnostic,
) -> Option<String> {
    if d.code != "computed.error" {
        return None;
    }
    let (id, field) = d.location.rsplit_once('.')?;
    let kind = &derived.entities.get(id)?.kind;
    let index = manifest.kinds.iter().position(|k| &k.name == kind)?;
    let (file, _) = src.locate(&format!("/kinds/{index}/fields/{field}"));
    Some(format!(" ({kind}.{field} in {file})"))
}

/// Run the `.fga.yaml` files through the Authorizer, printing each; how many failed.
#[cfg(feature = "local")]
fn authz_failures(root: &std::path::Path, tests: &[String], format: Format) -> usize {
    // Preserve machine-readable stdout when a fixture portal also has OpenFGA tests.
    let emit = |line: String| match format {
        Format::Json => eprintln!("{line}"),
        _ => println!("{line}"),
    };
    let mut authz_failed = 0;
    if !tests.is_empty() {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        for t in tests {
            match rt.block_on(seikika_authz::fgatest::run_file(&root.join(t))) {
                Ok(r) => {
                    for f in &r.failures {
                        emit(format!(
                            "FAIL  {t}: {}: {} (expected {}, got {})",
                            f.test, f.assertion, f.expected, f.got
                        ));
                    }
                    emit(format!(
                        "{}  {t}: tests {}/{}, checks {}/{}, list_objects {}/{}",
                        if r.ok() { "PASS" } else { "FAIL" },
                        r.tests_passed,
                        r.tests,
                        r.checks_passed,
                        r.checks,
                        r.list_objects_passed,
                        r.list_objects
                    ));
                    authz_failed += usize::from(!r.ok());
                }
                Err(e) => {
                    emit(format!("FAIL  {t}: {e}"));
                    authz_failed += 1;
                }
            }
        }
    }
    authz_failed
}

#[cfg(feature = "local")]
fn derive(path: &std::path::Path, out: Option<&std::path::Path>) -> ExitCode {
    let local = match portal::load(path) {
        Ok(l) => l,
        Err(e) => return fail(e),
    };
    let d = &local.derived;
    if let Some(dir) = out {
        for (rel, text) in d.reference_files() {
            let target = dir.join(rel);
            if let Some(parent) = target.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(e) = std::fs::write(&target, text) {
                return fail(format!("{}: {e}", target.display()));
            }
        }
    }
    let scored: usize = d.scores.values().map(|m| m.len()).sum();
    println!(
        "snapshot {}: {} entities, {} scorecard results, {} tuples, {} orphans, {} diagnostics",
        d.snapshot,
        d.entities.len(),
        scored,
        d.tuples.len(),
        d.orphans.len(),
        d.diagnostics.len()
    );
    for diag in &d.diagnostics {
        println!("WARN  {}: {} [{}]", diag.location, diag.message, diag.code);
    }
    ExitCode::SUCCESS
}

#[cfg(feature = "local")]
fn validate(path: &std::path::Path, format: Format, tree: bool) -> ExitCode {
    if tree {
        return report::tree::validate(path, format);
    }
    let report = match portal::with_schema(|| seikika_model::validate_portal(path)) {
        Ok(r) => r,
        Err(e) => {
            match format {
                Format::Text => eprintln!("error: {e}"),
                Format::Json => println!(
                    "{}",
                    serde_json::json!({ "ok": false, "load_error": e.to_string() })
                ),
            }
            return ExitCode::from(2);
        }
    };
    match format {
        Format::Text => {
            for d in &report.errors {
                println!("ERROR {d}");
            }
            for d in &report.warnings {
                println!("WARNING {d}");
            }
            let included = if report.included.is_empty() {
                String::new()
            } else {
                format!(" (+ {} included file(s))", report.included.len())
            };
            println!(
                "validated {}{} + {} fixture message(s): {} error(s)",
                report.manifest,
                included,
                report.messages,
                report.errors.len()
            );
        }
        Format::Json => {
            let mut v = serde_json::to_value(&report).expect("report serialises");
            v["ok"] = report.ok().into();
            println!("{}", serde_json::to_string_pretty(&v).expect("json"));
        }
    }
    if report.ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// Catalog entity id from a connector `externalId`: strip a leading `{kind}:` when present.
#[cfg(feature = "local")]
fn catalog_id_from_external(kind: &str, external_id: &str) -> String {
    let prefix = format!("{kind}:");
    external_id
        .strip_prefix(&prefix)
        .unwrap_or(external_id)
        .to_owned()
}

/// Prefer `{project}:{name}` from record data when the stripped externalId is a bare
/// numeric token (common mistake for SaaS components whose upstream id is numeric).
#[cfg(feature = "local")]
fn catalog_id(kind: &str, external_id: &str, data: &serde_json::Value) -> String {
    let stripped = catalog_id_from_external(kind, external_id);
    let bare_numeric = !stripped.is_empty() && stripped.bytes().all(|b| b.is_ascii_digit());
    if bare_numeric
        && let (Some(project), Some(name)) = (data["project"].as_str(), data["name"].as_str())
        && !project.is_empty()
        && !name.is_empty()
    {
        return format!("{project}:{name}");
    }
    stripped
}

#[cfg(feature = "local")]
fn drive_output_lines(format: &str, msgs: &[serde_json::Value]) -> Result<Vec<String>, String> {
    match format {
        "records" => Ok(msgs
            .iter()
            .filter(|m| m["type"] == "record")
            .map(|m| {
                serde_json::json!({
                    "kind": m["kind"],
                    "externalId": m["externalId"],
                    "data": m["data"],
                })
                .to_string()
            })
            .collect()),
        "catalog" => {
            let mut ents: Vec<serde_json::Value> = msgs
                .iter()
                .filter(|m| m["type"] == "record")
                .map(|m| {
                    let kind = m["kind"].as_str().unwrap_or("");
                    let ext = m["externalId"].as_str().unwrap_or("");
                    serde_json::json!({
                        "kind": kind,
                        "id": catalog_id(kind, ext, &m["data"]),
                        "data": m["data"].clone(),
                    })
                })
                .collect();
            ents.sort_by(|a, b| {
                (
                    a["kind"].as_str().unwrap_or(""),
                    a["id"].as_str().unwrap_or(""),
                )
                    .cmp(&(
                        b["kind"].as_str().unwrap_or(""),
                        b["id"].as_str().unwrap_or(""),
                    ))
            });
            Ok(ents.into_iter().map(|e| e.to_string()).collect())
        }
        other => Err(format!("unknown --format {other}")),
    }
}

#[cfg(feature = "local")]
fn connector_drive(
    kinds: &[String],
    config: Option<&str>,
    format: &str,
    out: Option<&std::path::Path>,
    program: &[String],
) -> ExitCode {
    if kinds.is_empty() {
        return fail("--kinds needs at least one record kind");
    }
    if program.is_empty() {
        return fail("pass the connector program after --");
    }
    let mut envs = Vec::new();
    if let Some(cfg) = config {
        if serde_json::from_str::<serde_json::Value>(cfg).is_err() {
            return fail("--config must be JSON");
        }
        envs.push(("SEIKIKA_CONNECTOR_CONFIG".to_owned(), cfg.to_owned()));
    }
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    match rt.block_on(seikika_connect::conformance::drive_resync(
        &program[0],
        &program[1..],
        &envs,
        kinds,
    )) {
        Ok(msgs) => {
            let mut snapshot = connector_snapshot::Snapshot::new(kinds);
            let mut complete = false;
            for message in &msgs {
                match snapshot.observe(message) {
                    Ok(done) => complete = done,
                    Err(e) => return fail(e),
                }
            }
            if !complete {
                return fail("resync did not complete successfully");
            }
            let lines = match drive_output_lines(format, &msgs) {
                Ok(lines) => lines,
                Err(e) => return fail(e),
            };
            let body = lines.join("\n") + if lines.is_empty() { "" } else { "\n" };
            if let Some(path) = out {
                if let Err(e) = std::fs::write(path, &body) {
                    return fail(format!("cannot write {}: {e}", path.display()));
                }
            } else {
                print!("{body}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}

#[cfg(feature = "local")]
fn connector_test(
    name: &str,
    portal: &std::path::Path,
    config: Option<&str>,
    program: &[String],
) -> ExitCode {
    let src = match seikika_model::load::load(portal) {
        Ok(s) => s,
        Err(e) => return fail(e),
    };
    let manifest = match portal::manifest_from(&src) {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    let Some(c) = manifest.connectors.iter().find(|c| c.name == name) else {
        return fail(format!("no connector {name} in the manifest"));
    };
    let mut cfg = kit_config(&c.name, c.config.as_ref());
    if let Some(extra) = config {
        match serde_json::from_str::<serde_json::Value>(extra) {
            Ok(serde_json::Value::Object(m)) => cfg.as_object_mut().unwrap().extend(m),
            _ => return fail("--config must be a JSON object"),
        }
    }
    let envs = vec![("SEIKIKA_CONNECTOR_CONFIG".to_owned(), cfg.to_string())];
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let results = rt.block_on(seikika_connect::conformance::run(
        &program[0],
        &program[1..],
        &envs,
        &c.records,
    ));
    let failed = results.iter().filter(|r| !r.passed).count();
    for r in &results {
        let detail = if r.detail.is_empty() {
            String::new()
        } else {
            format!("  ({})", r.detail)
        };
        println!(
            "{}  {}{detail}",
            if r.passed { "PASS" } else { "FAIL" },
            r.name
        );
    }
    println!("{name}: {} passed, {failed} failed", results.len() - failed);
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// The config of a connector or surface for a kit run. `${env:…}` and `${secret:…}` resolve as `serve` resolves
/// them; when they can't (a kit run against a mock, say), the connector gets the references as
/// written.
#[cfg(feature = "local")]
fn kit_config(name: &str, config: Option<&serde_json::Value>) -> serde_json::Value {
    let written = config.cloned().unwrap_or(serde_json::json!({}));
    let cfg = seikika_api::connectors::resolve_config(name, &written);
    if cfg.as_object().is_some_and(|m| m.is_empty()) {
        written
    } else {
        cfg
    }
}

/// `seikika connector test --all`: every in-image instance's registration against its own
/// `records:`, so a package's second instance of a connector is checked too (#424), and every
/// surface's start, which alone reads its config.
#[cfg(feature = "local")]
fn connector_test_all(portal: &std::path::Path) -> ExitCode {
    let manifest = match seikika_model::load::load(portal)
        .map_err(|e| e.to_string())
        .and_then(|src| portal::manifest_from(&src))
    {
        Ok(m) => m,
        Err(e) => return fail(e),
    };
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let (mut instances, mut failed) = (0, 0);
    for c in manifest
        .connectors
        .iter()
        .filter(|c| c.runtime == "in-image")
    {
        instances += 1;
        let program = seikika_api::connectors::connector_program(c);
        let envs = vec![(
            "SEIKIKA_CONNECTOR_CONFIG".to_owned(),
            kit_config(&c.name, c.config.as_ref()).to_string(),
        )];
        let results = rt.block_on(seikika_connect::conformance::register(
            &program,
            &[],
            &envs,
            &c.records,
        ));
        let bad: Vec<_> = results.iter().filter(|r| !r.passed).collect();
        if bad.is_empty() {
            println!("PASS  {} ({})", c.name, c.package);
        } else {
            failed += 1;
            for r in bad {
                println!(
                    "FAIL  {} ({}): {}  ({})",
                    c.name, c.package, r.name, r.detail
                );
            }
        }
    }
    println!(
        "{} of {instances} in-image connector instances registered as declared",
        instances - failed
    );
    failed += surfaces_that_fail(&manifest, &rt);
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// Start each surface with its config; how many do not say where they listen.
#[cfg(feature = "local")]
fn surfaces_that_fail(manifest: &seikika_model::Manifest, rt: &tokio::runtime::Runtime) -> usize {
    let surfaces = &manifest.surfaces;
    let mut failed = 0;
    for s in surfaces {
        let program = seikika_api::surfaces::program_of(s);
        let config = kit_config(&s.name, s.config.as_ref());
        match rt.block_on(seikika_api::surfaces::check(&program, &config)) {
            Ok(()) => println!("PASS  surface {} ({})", s.name, s.package),
            Err(e) => {
                failed += 1;
                println!("FAIL  surface {} ({}): {e}", s.name, s.package);
            }
        }
    }
    if !surfaces.is_empty() {
        println!(
            "{} of {} surfaces started",
            surfaces.len() - failed,
            surfaces.len()
        );
    }
    failed
}

/// Dispatch `seikika assess …`.
#[cfg(feature = "local")]
fn assess_command(what: AssessWhat) -> ExitCode {
    match what {
        AssessWhat::Brief(options) => assess::brief(&options),
        AssessWhat::Check(options) => assess::check(options),
        AssessWhat::Impact(options) => assess::impact(&options),
        AssessWhat::Findings(options) => assess::findings(&options),
        AssessWhat::Calibrate(options) => assess::calibrate(&options),
        AssessWhat::Refresh {
            entity,
            by,
            rubric,
            portal,
            fixtures,
            skip,
        } => assess::refresh(&assess::Refresh {
            portal,
            entity,
            rubric,
            by,
            fixtures,
            skip,
        }),
        AssessWhat::Submit {
            files,
            portal,
            url,
            connector,
            token,
        } => assess::submit(&assess::Submit {
            portal,
            files,
            url,
            connector,
            token,
        }),
    }
}

#[cfg(feature = "server")]
fn undescribed_mcp_inputs(properties: &serde_json::Map<String, serde_json::Value>) -> Vec<&str> {
    properties
        .iter()
        .filter(|(_, property)| {
            property["description"]
                .as_str()
                .is_none_or(|s| s.trim().is_empty())
        })
        .map(|(name, _)| name.as_str())
        .collect()
}

/// One `command` record per CLI (sub)command and one `mcp-tool` record per built-in MCP tool.
fn describe() -> ExitCode {
    use serde_json::{Value, json};
    fn walk(cmd: &clap::Command, prefix: &str, out: &mut Vec<Value>) {
        for sub in cmd.get_subcommands().filter(|s| s.get_name() != "help") {
            let name = format!("{prefix}{}", sub.get_name()).trim().to_owned();
            if sub.has_subcommands() {
                walk(sub, &format!("{name} "), out);
                continue;
            }
            let args: Vec<Value> = sub
                .get_arguments()
                .filter(|a| !a.is_hide_set() && !matches!(a.get_id().as_str(), "help" | "version"))
                .map(|a| {
                    json!({"name": a.get_id().as_str(), "long": a.get_long(), "positional": a.is_positional(),
                           "described": a.get_help().is_some()})
                })
                .collect();
            let undocumented: Vec<&str> = args
                .iter()
                .filter(|a| a["described"] == false)
                .filter_map(|a| a["name"].as_str())
                .collect();
            let json_output = sub
                .get_arguments()
                .any(|a| matches!(a.get_long(), Some("output" | "format")));
            let tool = CLI_MCP_TOOLS
                .iter()
                .find(|(c, _)| *c == name)
                .map(|(_, t)| *t);
            out.push(json!({"type": "record", "kind": "command", "externalId": format!("cli:{}", name.replace(' ', "-")),
                "data": {"name": name, "slug": name.replace(' ', "-"), "about": sub.get_about().map(|s| s.to_string()),
                         "args": args, "undocumentedArgs": undocumented, "structuredOutput": json_output,
                         "mcpTool": tool}}));
        }
    }
    let mut out = Vec::new();
    walk(&Cli::command(), "", &mut out);
    #[cfg(feature = "server")]
    for t in seikika_api::mcp::builtin_tools(&server::capabilities())
        .as_array()
        .into_iter()
        .flatten()
    {
        let props = t["inputSchema"]["properties"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        let undescribed = undescribed_mcp_inputs(&props);
        let name = t["name"].as_str().unwrap_or_default();
        let cli: Vec<&str> = CLI_MCP_TOOLS
            .iter()
            .filter(|(_, tool)| *tool == name)
            .map(|(c, _)| *c)
            .collect();
        out.push(json!({"type": "record", "kind": "mcp-tool", "externalId": format!("mcp:{name}"),
            "data": {"name": name, "description": t["description"], "annotations": t["annotations"],
                     "inputSchema": t["inputSchema"],
                     "properties": props.keys().collect::<Vec<_>>(), "required": t["inputSchema"]["required"],
                     "undescribedProperties": undescribed, "cliCommands": cli}}));
    }
    for line in out {
        println!("{line}");
    }
    ExitCode::SUCCESS
}

#[cfg(all(test, feature = "server"))]
#[test]
fn mcp_input_descriptions_must_contain_text() {
    let props = serde_json::json!({
        "blank": {"description": "  "},
        "missing": {},
        "number": {"description": 42},
        "valid": {"description": "Entity identifier"}
    });
    assert_eq!(
        undescribed_mcp_inputs(props.as_object().unwrap()),
        ["blank", "missing", "number"]
    );
}

/// Help text is pasted into issues and logs, so it must not show what a secret variable holds.
#[cfg(test)]
#[test]
fn help_hides_the_values_of_secret_variables() {
    fn shown(command: &clap::Command, found: &mut Vec<String>) {
        for arg in command.get_arguments() {
            let name = arg.get_env().and_then(|v| v.to_str()).unwrap_or_default();
            let secret = name.ends_with("_TOKEN")
                || matches!(name, "DATABASE_URL" | "SEIKIKA_STORE_COMMAND");
            if secret && !arg.is_hide_env_values_set() {
                found.push(format!("{} {name}", command.get_name()));
            }
        }
        for sub in command.get_subcommands() {
            shown(sub, found);
        }
    }
    let mut found = Vec::new();
    shown(&<Cli as clap::CommandFactory>::command(), &mut found);
    assert!(found.is_empty(), "{found:?}");
}

#[cfg(all(test, feature = "local"))]
mod drive_catalog_tests {
    use super::{catalog_id, catalog_id_from_external};
    use serde_json::json;

    #[test]
    fn strips_kind_prefix() {
        assert_eq!(
            catalog_id_from_external("project", "project:ALPHA"),
            "ALPHA"
        );
        assert_eq!(
            catalog_id_from_external("issue", "issue:ALPHA-1"),
            "ALPHA-1"
        );
        assert_eq!(
            catalog_id_from_external("component", "component:ALPHA:api"),
            "ALPHA:api"
        );
    }

    #[test]
    fn leaves_bare_external_id() {
        assert_eq!(catalog_id_from_external("project", "ALPHA"), "ALPHA");
    }

    #[test]
    fn prefers_project_name_when_external_id_is_numeric() {
        let data = json!({"id": "1", "name": "api", "project": "ALPHA"});
        assert_eq!(catalog_id("component", "component:1", &data), "ALPHA:api");
        assert_eq!(
            catalog_id("component", "component:ALPHA:api", &data),
            "ALPHA:api"
        );
    }
}

#[cfg(all(test, feature = "client"))]
mod read_call_tests {
    use super::{Cli, read_call};
    use clap::Parser;
    use serde_json::json;

    #[test]
    fn every_client_command_resolves_to_its_advertised_tool() {
        let cases = [
            ("get", "service:web"),
            ("query", "--kind service"),
            ("search", "web"),
            ("collection", ""),
            ("graph", "service:web"),
            ("owner", "service:web"),
            ("explain", "service:web"),
            ("score", "service:web"),
            ("scorecard", ""),
            ("campaign", ""),
            ("refresh", "service:web"),
            ("actions", "service:web"),
            ("notifications", ""),
        ];
        assert_eq!(cases.len(), super::CLI_MCP_TOOLS.len());
        let mut advertised =
            std::collections::BTreeMap::from_iter(super::CLI_MCP_TOOLS.iter().copied());
        for (cmd, args) in cases {
            let tool = advertised
                .remove(cmd)
                .expect("missing or duplicate command");
            let cli =
                Cli::try_parse_from(["seikika", cmd].into_iter().chain(args.split_whitespace()))
                    .unwrap();
            let (_, actual, _) = read_call(&cli.command).unwrap();
            assert_eq!(actual, tool, "{cmd}");
        }
    }

    #[test]
    fn graph_passes_relation_and_direction() {
        let cli = Cli::try_parse_from([
            "seikika",
            "graph",
            "crate:codex-tools",
            "--relation",
            "dependsOn",
            "--direction",
            "in",
            "--depth",
            "3",
        ])
        .unwrap();
        let (_, tool, args) = read_call(&cli.command).unwrap();
        assert_eq!(tool, "graph");
        assert_eq!(
            args,
            json!({"id": "crate:codex-tools", "depth": 3, "relation": "dependsOn", "direction": "in"})
        );
    }

    #[test]
    fn graph_defaults_to_every_relation_both_ways() {
        let cli = Cli::try_parse_from(["seikika", "graph", "crate:x"]).unwrap();
        let (_, _, args) = read_call(&cli.command).unwrap();
        assert_eq!(
            args,
            json!({"id": "crate:x", "depth": 1, "relation": null, "direction": "both"})
        );
    }

    #[test]
    fn graph_rejects_an_unknown_direction() {
        assert!(Cli::try_parse_from(["seikika", "graph", "crate:x", "--direction", "up"]).is_err());
    }
}
