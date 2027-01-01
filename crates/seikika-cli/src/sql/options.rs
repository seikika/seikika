use std::path::PathBuf;

#[derive(clap::Args)]
pub(crate) struct Options {
    /// Select a query engine. DataFusion requires a build with datafusion-engine.
    #[arg(long, value_enum, env = "SEIKIKA_SQL_ENGINE", default_value = "sqlite")]
    pub(super) engine: Engine,
    /// Absolute path to a trusted v1 execution adapter. Requires --engine process.
    #[arg(long, conflicts_with_all=["replay","from","migrate","preview_action"])]
    pub(super) engine_command: Option<PathBuf>,
    /// List installed engines, local portal support and the adapter protocol.
    #[arg(long, exclusive = true)]
    pub(super) engines: bool,
    /// One SELECT or WITH statement. Use --tables for relation names.
    #[arg(required_unless_present_any=["engines","tables","replay","batch","checks"])]
    pub(super) query: Option<String>,
    /// YAML standard with a scope query and 1 to 31 named rules. Missing subjects stay unknown.
    #[arg(long, conflicts_with_all=["query","tables","batch","replay","standard","preview_action","migrate"])]
    pub(super) checks: Option<PathBuf>,
    /// JSON file with 1 to 32 read queries sharing one snapshot and HTTP budget.
    #[arg(long, conflicts_with_all=["query","tables","replay","standard","capture","preview_action"])]
    pub(super) batch: Option<PathBuf>,
    /// Print one redacted JSON timing and usage event to stderr.
    #[arg(long)]
    pub(super) metrics: bool,
    /// Shared deadline in seconds for requests, external commands and query execution.
    #[arg(long, default_value_t=60, value_parser=clap::value_parser!(u64).range(1..=600))]
    pub(super) timeout: u64,
    /// Print available relations and columns without running source commands.
    #[arg(long, conflicts_with_all=["query","replay"])]
    pub(super) tables: bool,
    /// Expose a trusted Zero ETL command as byo.NAME via NAME=FILE.json (repeatable).
    #[arg(long, conflicts_with_all=["from","replay"])]
    pub(super) source: Vec<String>,
    /// Read the local portal's fixtures.
    #[arg(long)]
    pub(super) portal: Option<PathBuf>,
    /// Run the trusted local portal's connectors instead of using fixtures.
    #[arg(long, requires = "portal")]
    pub(super) live: bool,
    /// Git checkout whose tracked files to list.
    #[arg(long)]
    pub(super) workspace: Option<PathBuf>,
    /// GitHub owner/repo to expose (repeatable). Uses GITHUB_TOKEN at api.github.com.
    #[arg(long)]
    pub(super) github: Vec<String>,
    /// Map Repository ids of the form repository:slug to owner/slug and enable these GitHub keys.
    #[arg(long, requires = "portal")]
    pub(super) github_org: Option<String>,
    /// Private directory for successful direct provider observations. Requires --ttl.
    #[arg(long,requires="ttl",conflicts_with_all=["replay","from","preview_action"])]
    pub(super) cache: Option<PathBuf>,
    /// Maximum cached observation age in seconds.
    #[arg(long, requires = "cache")]
    pub(super) ttl: Option<u64>,
    /// Argo CD application name (repeatable). Set ARGOCD_URL and optionally ARGOCD_TOKEN.
    #[arg(long)]
    pub(super) argocd: Vec<String>,
    /// Served portal NAME=URL (repeatable). Uses SEIKIKA_SQL_NAME_TOKEN if set.
    #[arg(long)]
    pub(super) child: Vec<String>,
    /// Dev servers only. Act as this user on loopback child portals.
    #[arg(long, requires = "child")]
    pub(super) dev_user: Option<String>,
    /// Push a kind restriction down to every child entity list.
    #[arg(long, requires = "child")]
    pub(super) kind: Option<String>,
    /// Push a CEL filter down to every child entity list.
    #[arg(long, requires = "child")]
    pub(super) filter: Option<String>,
    /// Scorecard to request from children for federation.assessments and federation.levels.
    #[arg(long, requires = "child")]
    pub(super) scorecard: Option<String>,
    /// Read a child portal panel as ENTITY=NAME (repeatable).
    #[arg(long, requires = "child")]
    pub(super) panel: Vec<String>,
    /// Maximum HTTP reads across direct providers and child portals.
    #[arg(long, default_value_t = 50, value_parser=clap::value_parser!(u32).range(0..=10000))]
    pub(super) budget: u32,
    /// Show source dependencies and query plan without reading any source.
    #[arg(long,conflicts_with_all=["capture","replay","preview_action","tables"])]
    pub(super) explain: bool,
    /// Evaluate a named standard. Return unique subject and passed (1, 0 or NULL) columns.
    #[arg(long)]
    pub(super) standard: Option<String>,
    /// Save query, observations and result digest in a new private JSON file.
    #[arg(long, conflicts_with = "tables")]
    pub(super) capture: Option<PathBuf>,
    /// Rerun a captured query offline and check its result.
    #[arg(long,conflicts_with_all=["query","capture","standard","from","preview_action","portal","child","workspace","github","argocd"])]
    pub(super) replay: Option<PathBuf>,
    /// Verify replacement SQL against old evidence offline. Write a new --capture only on an exact match.
    #[arg(long,requires_all=["query","capture"],conflicts_with_all=["replay","standard","from","portal","child","workspace","github","argocd","source","cache"])]
    pub(super) migrate: Option<PathBuf>,
    /// Query only the materialized inputs of a previous capture, offline.
    #[arg(long,conflicts_with_all=["portal","child","workspace","github","argocd","preview_action","tables"])]
    pub(super) from: Option<PathBuf>,
    /// Preview an action for one subject. For a child also select its portal alias.
    #[arg(long,requires="query",conflicts_with_all=["standard","capture"])]
    pub(super) preview_action: Option<String>,
    /// Action inputs as one JSON object.
    #[arg(long, requires = "preview_action")]
    pub(super) inputs: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Engine {
    Sqlite,
    Datafusion,
    Process,
}
impl Options {
    pub(super) fn check_engine(&self) -> super::Result<()> {
        if (self.engine == Engine::Process) != self.engine_command.is_some() {
            return Err("supply both --engine process and --engine-command /absolute/path".into());
        }
        if let Some(path) = &self.engine_command
            && (!path.is_absolute() || !path.is_file())
        {
            return Err("expected an absolute path to an installed engine executable".into());
        }
        if self.engine == Engine::Datafusion && !cfg!(feature = "datafusion-engine") {
            return Err("DataFusion is unavailable in this build. Install the complete CLI (--features datafusion-engine) or choose --engine sqlite".into());
        }
        Ok(())
    }
}
