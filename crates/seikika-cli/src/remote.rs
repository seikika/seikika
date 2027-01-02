//! Shared command definitions for the portal CLI and remote client.
use crate::client;
#[cfg(feature = "portal")]
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(clap::Subcommand)]
pub(crate) enum Command {
    /// Read one entity (fields and where each came from).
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
    Search {
        /// Text to find in entity ids and titles.
        query: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// List named catalog collections or page through the visible entities in one collection.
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
    Owner {
        /// Entity id.
        id: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// Why a field has its value (--field) or why a rule passes or fails (--rule scorecard/rule).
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
    Score {
        /// Entity id.
        id: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// One scorecard across every entity: level counts, failing rules and evidence (a work list).
    /// Without a name, lists the scorecards.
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
    Campaign {
        /// Campaign name.
        name: Option<String>,
        #[cfg(feature = "portal")]
        /// Run this portal locally instead of asking a server (a repo portal: no server needed).
        #[arg(long)]
        portal: Option<PathBuf>,
        #[cfg(feature = "portal")]
        /// With --portal: the baseline whose recorded campaign starts the paydown is counted from.
        #[arg(long, requires = "portal")]
        baseline: Option<PathBuf>,
        #[cfg(feature = "portal")]
        /// With --portal: connectors not to run (comma-separated).
        #[arg(long, value_delimiter = ',', requires = "portal")]
        skip: Vec<String>,
        #[command(flatten)]
        remote: Remote,
    },
    /// Ask the connectors behind an entity to re-read it, and wait for the fresh snapshot.
    Refresh {
        /// Entity id.
        id: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// Actions available on an entity.
    Actions {
        /// Entity id.
        id: String,
        #[command(flatten)]
        remote: Remote,
    },
    /// Your inbox in the portal: approvals waiting on you, how your runs ended, and what
    /// connectors sent you.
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
    Mcp {
        #[command(flatten)]
        remote: Remote,
    },
}
/// CLI read commands and the MCP tool each one calls (they share one authorization path, D61).
pub(crate) const CLI_MCP_TOOLS: &[(&str, &str)] = &[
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

#[derive(clap::Args, Clone)]
pub(crate) struct Remote {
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
    pub(crate) output: String,
}

impl Remote {
    pub(crate) fn target(&self) -> client::Target {
        client::Target {
            url: self.url.trim_end_matches('/').to_owned(),
            token: self.token.clone(),
            as_user: self.as_user.clone(),
        }
    }
}

pub(crate) fn run(command: Command) -> ExitCode {
    match command {
        Command::Mcp { remote } => client::bridge(&remote.target()),
        #[cfg(feature = "portal")]
        Command::Campaign {
            name,
            portal: Some(portal),
            baseline,
            skip,
            remote,
        } => crate::report::campaign_local(
            &portal,
            name.as_deref(),
            baseline.as_deref(),
            &skip,
            &remote.output,
        ),
        command => {
            let (remote, tool, args) = read_call(&command).expect("remote command");
            client::tool(&remote.target(), tool, args, &remote.output)
        }
    }
}

/// The read commands: each is one MCP tool call against a server or a local portal.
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
        #[cfg(feature = "portal")]
        Command::Campaign {
            portal: Some(_), ..
        } => return None,
        Command::Campaign { name, remote, .. } => {
            (remote, "campaign_report", json!({"campaign": name}))
        }
        Command::Refresh { id, remote } => (remote, "refresh_entity", json!({"id": id})),
        Command::Actions { id, remote } => (remote, "list_actions", json!({"id": id})),
        Command::Notifications { all, limit, remote } => (
            remote,
            "list_notifications",
            json!({"all": all, "limit": limit}),
        ),
        Command::Mcp { .. } => return None,
    })
}

/// Describe the commands exposed by this parser, including their MCP mappings.
pub(crate) fn describe(root: &clap::Command) {
    use serde_json::{Value, json};
    fn walk(cmd: &clap::Command, prefix: &str) {
        for sub in cmd.get_subcommands().filter(|s| s.get_name() != "help") {
            let name = format!("{prefix}{}", sub.get_name()).trim().to_owned();
            if sub.has_subcommands() {
                walk(sub, &format!("{name} "));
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
            println!(
                "{}",
                json!({"type": "record", "kind": "command", "externalId": format!("cli:{}", name.replace(' ', "-")),
                "data": {"name": name, "slug": name.replace(' ', "-"), "about": sub.get_about().map(|s| s.to_string()),
                         "args": args, "undocumentedArgs": undocumented, "structuredOutput": json_output,
                         "mcpTool": tool}})
            );
        }
    }
    walk(root, "");
}

/// A reader that closed the pipe (`seikika describe portal . | head`) ends the command quietly,
/// with the status a process killed by SIGPIPE has, instead of a panic and a backtrace.
pub(crate) fn quiet_on_closed_pipe() {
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

#[cfg(test)]
mod read_call_tests {
    use super::read_call;
    use crate::{Cli, Command};
    fn call(command: &Command) -> Option<(&super::Remote, &'static str, serde_json::Value)> {
        let Command::Remote(remote) = command else {
            return None;
        };
        read_call(remote)
    }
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
            let (_, actual, _) = call(&cli.command).unwrap();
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
        let (_, tool, args) = call(&cli.command).unwrap();
        assert_eq!(tool, "graph");
        assert_eq!(
            args,
            json!({"id": "crate:codex-tools", "depth": 3, "relation": "dependsOn", "direction": "in"})
        );
    }

    #[test]
    fn graph_defaults_to_every_relation_both_ways() {
        let cli = Cli::try_parse_from(["seikika", "graph", "crate:x"]).unwrap();
        let (_, _, args) = call(&cli.command).unwrap();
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
