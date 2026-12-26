//! Relationship checks answered from one published set of tuples, without a call to OpenFGA.
//!
//! OpenFGA defines what a model means. [`TupleGraph`] gives the same answer or none: every
//! [`Undecided`] check goes to OpenFGA (or, in a checkout with no server, is refused), so an
//! input this module does not cover costs time rather than changing who sees what.
//!
//! It decides relations built from direct types, usersets, wildcards, `or`, `and`, `but not`,
//! computed relations and `from`, except an `and` or `but not` with a cycle in the tuples below
//! it, which OpenFGA may refuse whatever the rest of the rule says. As OpenFGA does, it ignores a tuple whose user the relation's direct types don't admit,
//! and a parent whose type lacks the relation asked of it. `tests/graph.rs` compares the two over
//! random models and tuples.

use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// Relations resolved below the one asked for. OpenFGA fails a check at 25, so stop short of that
/// and let it say so.
const MAX_DEPTH: usize = 20;

/// Longer names are left to OpenFGA, which has its own limits on them.
const MAX_NAME: usize = 256;

/// An object or user no tuple names. It matches nothing but a wildcard.
const UNSEEN: u32 = u32::MAX;

/// Why a check was left to OpenFGA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undecided {
    /// The model has no such type or relation.
    Undefined { ty: String, relation: String },
    /// The relation uses a condition, or something else this module doesn't read.
    Unsupported { ty: String, relation: String },
    /// The user or object of the check, or of a tuple it depends on, is not a plain `type:id`.
    Name,
    /// The check goes deeper than this module follows.
    Depth,
    /// Something an `and` or `but not` asks about depends on itself.
    Cycle,
}

impl std::fmt::Display for Undecided {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Undecided::Undefined { ty, relation } => {
                write!(f, "the model defines no relation {relation} on type {ty}")
            }
            Undecided::Unsupported { ty, relation } => write!(
                f,
                "{relation} on {ty} uses a condition, which only the server's OpenFGA checks: serve the portal"
            ),
            Undecided::Name => f.write_str("a user or object is not a plain `type:id`"),
            Undecided::Cycle => f.write_str(
                "an `and` or `but not` asks about a relation that depends on itself, which only the server's OpenFGA resolves: serve the portal",
            ),
            Undecided::Depth => write!(f, "resolving it went deeper than {MAX_DEPTH} relations"),
        }
    }
}

/// How a relation is computed, with relations as indexes into [`TupleGraph::relations`].
#[derive(Debug)]
enum Rewrite {
    Direct,
    Computed(usize),
    /// `relation from tupleset`: the relation to ask of a parent, by the parent's type.
    From {
        tupleset: usize,
        relation: HashMap<u32, usize>,
    },
    AnyOf(Vec<Rewrite>),
    AllOf(Vec<Rewrite>),
    ButNot(Box<[Rewrite; 2]>),
    Unsupported,
}

/// The users a relation may name directly.
#[derive(Debug, Default)]
struct Admits {
    plain: HashSet<u32>,
    wildcard: HashSet<u32>,
    usersets: HashSet<usize>,
}

#[derive(Debug)]
struct Relation {
    ty: String,
    name: String,
    rewrite: Rewrite,
    admits: Admits,
}

/// Who one tuple gives its relation to. Ordered so that a relation's plain users come first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Subject {
    Plain(u32),
    /// Every user of a type, `<type>:*`.
    Wildcard(u32),
    /// Whoever has the relation on the object.
    Userset(u32, usize),
    /// A user this module does not read.
    Unread,
}

/// An authorization model and one set of tuples, indexed for checks.
#[derive(Debug, Default)]
pub struct TupleGraph {
    types: HashMap<String, u32>,
    relations: Vec<Relation>,
    /// Relation indexes by type, then name.
    defined: HashMap<String, HashMap<String, usize>>,
    /// Every well-formed object and plain user the tuples name.
    nodes: HashMap<String, u32>,
    /// The type of each node.
    node_types: Vec<u32>,
    /// Who has each relation of each object directly, in order.
    subjects: HashMap<(u32, usize), Vec<Subject>>,
}

/// The type of a plain `type:id`, or `None` for anything OpenFGA might read another way.
fn plain_type(name: &str) -> Option<&str> {
    let (ty, id) = name.split_once(':')?;
    let odd = |c: char| matches!(c, ':' | '#' | '*') || c.is_whitespace() || c.is_control();
    let well_formed = |s: &str| !s.is_empty() && !s.contains(odd);
    (name.len() <= MAX_NAME && well_formed(ty) && well_formed(id)).then_some(ty)
}

/// A tuple's user, relation and object. A missing one is empty, as the stores hold it.
fn parts(tuple: &Value) -> [&str; 3] {
    ["user", "relation", "object"].map(|part| tuple[part].as_str().unwrap_or_default())
}

impl TupleGraph {
    /// Index `tuples` (`{user, relation, object}` objects) under a model in its JSON form.
    pub fn new(model: &Value, tuples: &[Value]) -> Self {
        let mut graph = Self::default();
        graph.define(model);
        for [user, relation, object] in tuples.iter().map(parts) {
            graph.add(user, relation, object);
        }
        for subjects in graph.subjects.values_mut() {
            subjects.sort_unstable();
            subjects.shrink_to_fit();
        }
        graph
    }

    fn define(&mut self, model: &Value) {
        let definitions: Vec<&Value> = model["type_definitions"]
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        for (i, definition) in definitions.iter().enumerate() {
            let ty = definition["type"].as_str().unwrap_or_default();
            self.types.insert(ty.to_owned(), i as u32);
            for (name, _) in definition["relations"].as_object().into_iter().flatten() {
                self.defined
                    .entry(ty.to_owned())
                    .or_default()
                    .insert(name.clone(), self.relations.len());
                self.relations.push(Relation {
                    ty: ty.to_owned(),
                    name: name.clone(),
                    rewrite: Rewrite::Unsupported,
                    admits: Admits::default(),
                });
            }
        }
        // Rewrites name other relations, so they are read once every relation has its index.
        for definition in definitions {
            let ty = definition["type"].as_str().unwrap_or_default();
            for (name, rewrite) in definition["relations"].as_object().into_iter().flatten() {
                let direct =
                    &definition["metadata"]["relations"][name]["directly_related_user_types"];
                let index = self.defined[ty][name];
                // A direct type this module can't read (a condition) leaves the relation undecided.
                if let Some(admits) = self.admits(direct) {
                    self.relations[index].rewrite = self.rewrite(ty, rewrite);
                    self.relations[index].admits = admits;
                }
            }
        }
    }

    fn admits(&self, direct: &Value) -> Option<Admits> {
        let mut admits = Admits::default();
        for user_type in direct.as_array().into_iter().flatten() {
            if user_type["condition"]
                .as_str()
                .is_some_and(|c| !c.is_empty())
            {
                return None;
            }
            let ty = user_type["type"].as_str()?;
            let index = *self.types.get(ty)?;
            if let Some(relation) = user_type["relation"].as_str().filter(|r| !r.is_empty()) {
                admits.usersets.insert(self.relation(ty, relation)?);
            } else if user_type.get("wildcard").is_some() {
                admits.wildcard.insert(index);
            } else {
                admits.plain.insert(index);
            }
        }
        Some(admits)
    }

    fn rewrite(&self, ty: &str, rewrite: &Value) -> Rewrite {
        let named = |r: &Value| r["relation"].as_str().and_then(|r| self.relation(ty, r));
        let read = || {
            if rewrite.get("this").is_some() {
                return Some(Rewrite::Direct);
            }
            if let Some(computed) = rewrite.get("computedUserset") {
                return named(computed).map(Rewrite::Computed);
            }
            if let Some(from) = rewrite.get("tupleToUserset") {
                let asked = from["computedUserset"]["relation"].as_str()?;
                return Some(Rewrite::From {
                    tupleset: named(&from["tupleset"])?,
                    relation: self
                        .types
                        .iter()
                        .filter_map(|(ty, index)| Some((*index, self.relation(ty, asked)?)))
                        .collect(),
                });
            }
            let each = |children: &[Value]| children.iter().map(|c| self.rewrite(ty, c)).collect();
            if let Some(all) = rewrite["intersection"]["child"].as_array() {
                return Some(Rewrite::AllOf(each(all)));
            }
            if let Some(difference) = rewrite.get("difference") {
                let side = |side| self.rewrite(ty, &difference[side]);
                return Some(Rewrite::ButNot(Box::new([side("base"), side("subtract")])));
            }
            Some(Rewrite::AnyOf(each(rewrite["union"]["child"].as_array()?)))
        };
        read().unwrap_or(Rewrite::Unsupported)
    }

    fn relation(&self, ty: &str, name: &str) -> Option<usize> {
        self.defined.get(ty)?.get(name).copied()
    }

    /// The index of a plain `type:id` whose type the model defines.
    fn node(&mut self, name: &str) -> Option<u32> {
        if let Some(node) = self.nodes.get(name) {
            return Some(*node);
        }
        let ty = *self.types.get(plain_type(name)?)?;
        let node = self.node_types.len() as u32;
        self.node_types.push(ty);
        self.nodes.insert(name.to_owned(), node);
        Some(node)
    }

    fn add(&mut self, user: &str, relation: &str, object: &str) {
        // Only a check of the same object reads this tuple, and that check is undecided too when
        // the object is not a plain name or the model doesn't define the relation.
        let Some(relation) = plain_type(object).and_then(|ty| self.relation(ty, relation)) else {
            return;
        };
        let Some(object) = self.node(object) else {
            return;
        };
        if let Some(subject) = self.subject(user, relation) {
            let subjects = self.subjects.entry((object, relation)).or_default();
            subjects.push(subject);
        }
    }

    /// The subject a tuple of `relation` names, or `None` if the relation doesn't admit it.
    fn subject(&mut self, user: &str, relation: usize) -> Option<Subject> {
        let admits = &self.relations[relation].admits;
        if let Some(ty) = user.strip_suffix(":*") {
            let Some(ty) = self.types.get(ty) else {
                return Some(Subject::Unread);
            };
            return admits
                .wildcard
                .contains(ty)
                .then_some(Subject::Wildcard(*ty));
        }
        let (name, member) = match user.split_once('#') {
            Some((set, member)) => (set, Some(member)),
            None => (user, None),
        };
        let Some(ty) = plain_type(name) else {
            return Some(Subject::Unread);
        };
        if let Some(member) = member {
            let member = self.relation(ty, member)?;
            let admitted = admits.usersets.contains(&member);
            return admitted.then(|| {
                self.node(name)
                    .map_or(Subject::Unread, |set| Subject::Userset(set, member))
            });
        }
        let admitted = admits.plain.contains(self.types.get(ty)?);
        admitted.then(|| self.node(name).map_or(Subject::Unread, Subject::Plain))
    }

    /// Whether `user` has `relation` on `object`, when this module can tell.
    pub fn check(&self, user: &str, relation: &str, object: &str) -> Result<bool, Undecided> {
        let user_type = plain_type(user).ok_or(Undecided::Name)?;
        let ty = plain_type(object).ok_or(Undecided::Name)?;
        let undefined = |ty: &str| Undecided::Undefined {
            ty: ty.to_owned(),
            relation: relation.to_owned(),
        };
        let mut walk = Walk {
            graph: self,
            user: self.nodes.get(user).copied().unwrap_or(UNSEEN),
            user_type: *self
                .types
                .get(user_type)
                .ok_or_else(|| undefined(user_type))?,
            path: HashSet::new(),
            seen: HashMap::new(),
            settled: HashMap::new(),
        };
        let relation = self.relation(ty, relation).ok_or_else(|| undefined(ty))?;
        let object = self.nodes.get(object).copied().unwrap_or(UNSEEN);
        match walk.relation(relation, object, 0) {
            Ok(answer) => Ok(answer),
            Err(Open::Loop) => Ok(false),
            Err(Open::Left(why)) => Err(why),
        }
    }
}

/// Why part of a check gave no answer.
#[derive(Debug, Clone)]
enum Open {
    /// It came back to a relation being resolved. Among rules that only add users that adds
    /// nothing, so it is a denial unless an `and` or `but not` asked.
    Loop,
    /// OpenFGA has to answer.
    Left(Undecided),
}

impl From<Undecided> for Open {
    fn from(why: Undecided) -> Self {
        Open::Left(why)
    }
}

/// An answer and the depth it was worked out at.
type Settled = (usize, Result<bool, Open>);

/// One check in progress.
struct Walk<'a> {
    graph: &'a TupleGraph,
    user: u32,
    user_type: u32,
    /// Relations being resolved, from the one asked for down to here.
    path: HashSet<(u32, usize)>,
    /// Relations already followed since the nearest `and` or `but not` above. All that lies
    /// between only ever adds users, so meeting one again by another path can add nothing: its
    /// answer is already in the result. Kept with the depth it was followed at: from deeper down,
    /// it may reach too deep for OpenFGA, so it is followed again to find out.
    seen: HashMap<(u32, usize), usize>,
    /// The answer of each `and` and `but not` already resolved, by object, with its depth as above.
    settled: HashMap<(u32, *const Rewrite), Settled>,
}

/// True if any answer is true. Otherwise open if any is, since that one might have been true, and
/// left to OpenFGA before a loop.
fn any(answers: impl IntoIterator<Item = Result<bool, Open>>) -> Result<bool, Open> {
    let mut open = None;
    for answer in answers {
        match answer {
            Ok(true) => return Ok(true),
            Ok(false) => {}
            Err(why) => {
                if !matches!(open, Some(Open::Left(_))) {
                    open = Some(why);
                }
            }
        }
    }
    open.map_or(Ok(false), Err)
}

impl<'a> Walk<'a> {
    fn relation(&mut self, relation: usize, object: u32, depth: usize) -> Result<bool, Open> {
        if depth > MAX_DEPTH {
            return Err(Undecided::Depth.into());
        }
        if self.path.contains(&(object, relation)) {
            return Err(Open::Loop);
        }
        let before = self.seen.insert((object, relation), depth);
        if let Some(before) = before.filter(|before| *before >= depth) {
            self.seen.insert((object, relation), before);
            return Ok(false);
        }
        self.path.insert((object, relation));
        let graph: &'a TupleGraph = self.graph;
        let answer = self.rewrite(&graph.relations[relation].rewrite, relation, object, depth);
        self.path.remove(&(object, relation));
        answer
    }

    /// The answer of an `and` or `but not`: whether each operand is as `wanted`. Every operand is
    /// resolved even when one already settles the rule, because OpenFGA resolves them at once and
    /// denies if it meets a loop first, and that denial can turn around under another `but not`.
    fn every(
        &mut self,
        rule: &'a Rewrite,
        wanted: impl IntoIterator<Item = (&'a Rewrite, bool)>,
        relation: usize,
        object: u32,
        depth: usize,
    ) -> Result<bool, Open> {
        let key = (object, std::ptr::from_ref(rule));
        if let Some((before, answer)) = self.settled.get(&key)
            && *before >= depth
        {
            return answer.clone();
        }
        // What was seen above, or by another operand, says nothing about an operand's own answer.
        let above = std::mem::take(&mut self.seen);
        let mut answer = Ok(true);
        for (operand, wanted) in wanted {
            self.seen.clear();
            match self.rewrite(operand, relation, object, depth) {
                Ok(has) => answer = answer.map(|so_far| so_far && has == wanted),
                Err(Open::Loop) => answer = Err(Undecided::Cycle.into()),
                Err(left) => answer = Err(left),
            }
        }
        self.seen = above;
        self.settled.insert(key, (depth, answer.clone()));
        answer
    }

    fn rewrite(
        &mut self,
        rewrite: &'a Rewrite,
        relation: usize,
        object: u32,
        depth: usize,
    ) -> Result<bool, Open> {
        match rewrite {
            Rewrite::Direct => self.direct(relation, object, depth),
            Rewrite::Computed(computed) => self.relation(*computed, object, depth + 1),
            Rewrite::From {
                tupleset,
                relation: asked,
            } => {
                let graph = self.graph;
                let Some(parents) = graph.subjects.get(&(object, *tupleset)) else {
                    return Ok(false);
                };
                any(parents.iter().filter_map(|parent| match parent {
                    Subject::Plain(parent) => {
                        let asked = asked.get(&graph.node_types[*parent as usize])?;
                        Some(self.relation(*asked, *parent, depth + 1))
                    }
                    Subject::Unread => Some(Err(Undecided::Name.into())),
                    // OpenFGA's models admit only plain users where `from` looks for a parent.
                    Subject::Wildcard(_) | Subject::Userset(..) => None,
                }))
            }
            Rewrite::AnyOf(children) => any(children
                .iter()
                .map(|child| self.rewrite(child, relation, object, depth))),
            Rewrite::AllOf(children) => {
                let wanted = children.iter().map(|child| (child, true));
                self.every(rewrite, wanted, relation, object, depth)
            }
            Rewrite::ButNot(sides) => {
                let [base, subtract] = &**sides;
                let wanted = [(base, true), (subtract, false)];
                self.every(rewrite, wanted, relation, object, depth)
            }
            Rewrite::Unsupported => {
                let Relation { ty, name, .. } = &self.graph.relations[relation];
                Err(Open::Left(Undecided::Unsupported {
                    ty: ty.clone(),
                    relation: name.clone(),
                }))
            }
        }
    }

    fn direct(&mut self, relation: usize, object: u32, depth: usize) -> Result<bool, Open> {
        let Some(subjects) = self.graph.subjects.get(&(object, relation)) else {
            return Ok(false);
        };
        if subjects.binary_search(&Subject::Plain(self.user)).is_ok() {
            return Ok(true);
        }
        let others = subjects.partition_point(|s| matches!(s, Subject::Plain(_)));
        any(subjects[others..].iter().map(|subject| match subject {
            Subject::Plain(_) => Ok(false),
            Subject::Wildcard(ty) => Ok(*ty == self.user_type),
            Subject::Userset(set, member) => self.relation(*member, *set, depth + 1),
            Subject::Unread => Err(Undecided::Name.into()),
        }))
    }
}
