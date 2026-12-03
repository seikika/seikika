//! Federation without a root (docs/design/federation-evolution.md §3): portals that link to each
//! other as peers, discover the rest by reading each other's publications, and each compose
//! their own view. Nothing here needs a coordinator.
//!
//! The model, round by round:
//! - A portal **links** to the peers it chooses to read. Linking is one-sided; **federating** is
//!   mutual: two portals compose each other only along a chain of links made in both directions,
//!   so nobody is pulled into a view they didn't agree to.
//! - Every round, each portal that is up publishes a roster: every member it has heard of, with
//!   that member's links and the newest *heartbeat* it has seen (the member's own round counter).
//!   It then reads the rosters of the peers it links to and can reach, keeping the newer entry
//!   for each member. That is gossip over publications: what one peer knows reaches the next
//!   one round later.
//! - A member whose heartbeat stops rising is **suspect** after [`SUSPECT_AFTER`] rounds and
//!   dropped after [`DEAD_AFTER`], as in SWIM, so a portal that leaves disappears from every view
//!   without anyone announcing it.
//! - A **partition** splits the portals into groups that can't read each other; healing it lets
//!   the rosters merge again.
//!
//! Each portal's view is then a real organization: that portal as the root, the members it
//! federates as its children, evaluated by [`crate::evaluate`]. There is no single answer, but
//! portals that federate the same members compose the same view.

use crate::scenario::Scenario;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Rounds without a newer heartbeat before a member is suspect.
pub const SUSPECT_AFTER: u64 = 3;
/// Rounds without a newer heartbeat before a member is dropped.
pub const DEAD_AFTER: u64 = 6;

/// Something that happens to the network before a round.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Event {
    /// `from` starts reading `to`.
    Link {
        /// The reader.
        from: String,
        /// The portal it reads.
        to: String,
    },
    /// `from` stops reading `to`.
    Unlink {
        /// The reader.
        from: String,
        /// The portal it stops reading.
        to: String,
    },
    /// `node` stops publishing (it left, or its server is down).
    Leave {
        /// The portal that stops.
        node: String,
    },
    /// `node` publishes again.
    Return {
        /// The portal that comes back.
        node: String,
    },
    /// Portals in different groups can't read each other; a portal in no group is alone.
    Partition {
        /// The groups; a portal may be in at most one.
        groups: Vec<Vec<String>>,
    },
    /// Everyone can read everyone again.
    Heal,
}

/// An event and the round before which it happens.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Scheduled {
    /// The round it happens before (1 is the first).
    pub round: u64,
    /// What happens.
    #[serde(flatten)]
    pub event: Event,
}

/// What one portal knows of one member.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    heartbeat: u64,
    links: BTreeSet<String>,
    /// The round this portal last saw the heartbeat rise.
    fresh: u64,
}

/// The network: each portal's own links, whether it publishes, and what it knows.
#[derive(Debug, Clone)]
pub struct Network {
    links: BTreeMap<String, BTreeSet<String>>,
    up: BTreeSet<String>,
    group: BTreeMap<String, usize>,
    known: BTreeMap<String, BTreeMap<String, Entry>>,
    /// Members each portal dropped, with the last heartbeat it saw: an older report of a member
    /// that left doesn't bring it back (a tombstone).
    dropped: BTreeMap<String, BTreeMap<String, u64>>,
    round: u64,
}

impl Network {
    /// Portals and who each links to; every portal starts knowing only itself.
    pub fn new(links: BTreeMap<String, BTreeSet<String>>) -> Network {
        let known = links
            .iter()
            .map(|(k, l)| {
                let me = Entry {
                    heartbeat: 0,
                    links: l.clone(),
                    fresh: 0,
                };
                (k.clone(), BTreeMap::from([(k.clone(), me)]))
            })
            .collect();
        Network {
            up: links.keys().cloned().collect(),
            dropped: links.keys().map(|k| (k.clone(), BTreeMap::new())).collect(),
            links,
            group: BTreeMap::new(),
            known,
            round: 0,
        }
    }

    /// The links an organization's chart suggests, made mutual: each portal and its parent, and
    /// portals whose teams interact. Leaving out `without` (a root that never joined) is how a
    /// federation without a top-level authority starts.
    pub fn from_scenario(s: &Scenario, without: &[String]) -> Network {
        let mut links: BTreeMap<String, BTreeSet<String>> = s
            .portals
            .keys()
            .filter(|k| !without.contains(k))
            .map(|k| (k.clone(), BTreeSet::new()))
            .collect();
        let mut both = |a: &str, b: &str| {
            if links.contains_key(a) && links.contains_key(b) && a != b {
                links.get_mut(a).expect("a portal").insert(b.to_owned());
                links.get_mut(b).expect("a portal").insert(a.to_owned());
            }
        };
        for (k, p) in &s.portals {
            if let Some(parent) = &p.parent {
                both(k, parent);
            }
        }
        let owned_by = |team: &str| -> Vec<&String> {
            s.portals
                .iter()
                .filter(|(_, p)| p.owner == team)
                .map(|(k, _)| k)
                .collect()
        };
        for team in &s.teams {
            for i in &team.interactions {
                for a in owned_by(&team.id) {
                    for b in owned_by(&i.with) {
                        both(a, b);
                    }
                }
            }
        }
        Network::new(links)
    }

    fn apply(&mut self, e: &Event) -> Result<(), String> {
        let known = |n: &Network, k: &str| {
            n.links
                .contains_key(k)
                .then_some(())
                .ok_or_else(|| format!("no portal {k}"))
        };
        match e {
            Event::Link { from, to } | Event::Unlink { from, to } => {
                known(self, from)?;
                known(self, to)?;
                let l = self.links.get_mut(from).expect("checked");
                if matches!(e, Event::Link { .. }) && from != to {
                    l.insert(to.clone());
                } else {
                    l.remove(to);
                }
            }
            Event::Leave { node } => {
                known(self, node)?;
                self.up.remove(node);
            }
            Event::Return { node } => {
                known(self, node)?;
                self.up.insert(node.clone());
            }
            Event::Partition { groups } => {
                self.group.clear();
                for (i, g) in groups.iter().enumerate() {
                    for n in g {
                        known(self, n)?;
                        if self.group.insert(n.clone(), i + 1).is_some() {
                            self.group.clear();
                            return Err(format!("{n} is in two groups of one partition"));
                        }
                    }
                }
            }
            Event::Heal => self.group.clear(),
        }
        Ok(())
    }

    /// Whether `a` can read `b`'s publication this round.
    fn reachable(&self, a: &str, b: &str) -> bool {
        self.up.contains(b)
            && (self.group.is_empty()
                || self
                    .group
                    .get(a)
                    .is_some_and(|g| self.group.get(b) == Some(g)))
    }

    /// One round: everyone up beats and publishes, then reads the peers it links to.
    fn step(&mut self) -> Vec<(String, String)> {
        self.round += 1;
        let round = self.round;
        for n in &self.up {
            let me = self
                .known
                .get_mut(n)
                .expect("a portal")
                .get_mut(n)
                .expect("itself");
            me.heartbeat = round;
            me.links = self.links[n].clone();
            me.fresh = round;
        }
        let published = self.known.clone();
        let reads: Vec<(String, String)> = self
            .links
            .iter()
            .filter(|(reader, _)| self.up.contains(*reader))
            .flat_map(|(reader, links)| {
                links
                    .iter()
                    .filter(|p| self.reachable(reader, p))
                    .map(|p| (reader.clone(), p.clone()))
            })
            .collect();
        for (reader, peer) in &reads {
            let mine = self.known.get_mut(reader).expect("a portal");
            let tombs = &self.dropped[reader];
            for (member, theirs) in &published[peer] {
                let newer = mine
                    .get(member)
                    .is_none_or(|m| theirs.heartbeat > m.heartbeat)
                    && tombs.get(member).is_none_or(|h| theirs.heartbeat > *h);
                if newer && member != reader {
                    mine.insert(
                        member.clone(),
                        Entry {
                            fresh: round,
                            ..theirs.clone()
                        },
                    );
                }
            }
        }
        for (n, mine) in &mut self.known {
            let tombs = self.dropped.get_mut(n).expect("a portal");
            mine.retain(|member, e| {
                let keep = member == n || round - e.fresh < DEAD_AFTER;
                if !keep {
                    tombs.insert(member.clone(), e.heartbeat);
                }
                keep
            });
        }
        reads
    }

    /// The members `node` federates with: those joined to it by a chain of mutual links, as
    /// `node` knows them.
    pub fn federated(&self, node: &str) -> BTreeSet<String> {
        let known = &self.known[node];
        let mutual = |a: &str, b: &str| {
            known.get(a).is_some_and(|e| e.links.contains(b))
                && known.get(b).is_some_and(|e| e.links.contains(a))
        };
        let mut seen = BTreeSet::from([node.to_owned()]);
        let mut pending = vec![node.to_owned()];
        while let Some(a) = pending.pop() {
            for b in known.keys() {
                if !seen.contains(b) && mutual(&a, b) {
                    seen.insert(b.clone());
                    pending.push(b.clone());
                }
            }
        }
        seen
    }

    fn view(&self, node: &str) -> Value {
        let known = &self.known[node];
        let suspect: Vec<&String> = known
            .iter()
            .filter(|(m, e)| *m != node && self.round - e.fresh >= SUSPECT_AFTER)
            .map(|(m, _)| m)
            .collect();
        json!({
            "up": self.up.contains(node), "links": self.links[node],
            "known": known.keys().collect::<Vec<_>>(), "federated": self.federated(node),
            "suspect": suspect,
        })
    }
}

/// Run `rounds` rounds of gossip from the links an organization's chart suggests, without the
/// portals in `without`, with `events` before the rounds they name. Each round lists who read
/// whom and what every portal knows; the last round adds each portal's view, evaluated.
pub fn simulate(
    s: &Scenario,
    without: &[String],
    events: &[Scheduled],
    rounds: u64,
) -> Result<Value, String> {
    let mut net = Network::from_scenario(s, without);
    let mut trace = Vec::new();
    for r in 1..=rounds {
        let happened: Vec<&Scheduled> = events.iter().filter(|e| e.round == r).collect();
        for e in &happened {
            net.apply(&e.event)?;
        }
        let reads = net.step();
        let nodes: BTreeMap<&String, Value> = net.links.keys().map(|k| (k, net.view(k))).collect();
        trace.push(json!({"round": r, "events": happened, "reads": reads, "nodes": nodes}));
    }
    let views: BTreeMap<&String, Value> = net
        .links
        .keys()
        .filter(|k| net.up.contains(*k))
        .map(|k| (k, view_result(s, k, &net.federated(k))))
        .collect();
    Ok(
        json!({"rounds": trace, "views": views, "suspectAfter": SUSPECT_AFTER, "deadAfter": DEAD_AFTER}),
    )
}

/// `node`'s own view: an organization with `node` as the root, evaluated. A peer composes what
/// the other side publishes, and that includes the other side's own children, so a member keeps
/// its parent when the parent is a member too; the rest hang below `node`. Removing `node`'s own
/// parent from a forest leaves a forest, so the view has no cycle. Path-based declarations
/// (terms, aliases) belong to the hierarchy they were written for, so a peer view starts
/// without them: what collides is what the peers would have to agree on between themselves.
pub fn view(s: &Scenario, node: &str, members: &BTreeSet<String>) -> Scenario {
    let mut v = s.clone();
    v.portals.retain(|k, _| members.contains(k));
    for (k, p) in &mut v.portals {
        p.parent = if k == node {
            None
        } else if p
            .parent
            .as_ref()
            .is_some_and(|parent| members.contains(parent))
        {
            p.parent.clone()
        } else {
            Some(node.to_owned())
        };
        p.terms.clear();
        p.aliases.clear();
    }
    v.assertions.clear();
    v
}

fn view_result(s: &Scenario, node: &str, members: &BTreeSet<String>) -> Value {
    let result = crate::evaluate(&view(s, node, members));
    let findings: Vec<Value> = result["views"][node]["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| json!({"severity": f["severity"], "code": f["code"], "term": f["term"]}))
        .collect();
    let invalid: Vec<&String> = result["portals"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, x)| x["valid"] == false)
        .map(|(k, _)| k)
        .collect();
    json!({"members": members, "valid": invalid.is_empty(), "invalid": invalid, "findings": findings})
}

#[cfg(test)]
mod tests;
