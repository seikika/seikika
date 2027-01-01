//! The one policy enforcement point (docs/v1-spec.md §6.5, §9): who the caller is, what they may
//! see, and facet shaping with redaction markers. Every read path goes through here.

use crate::routes::{problem, unanswered};
use crate::state::{AppState, Published};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use seikika_authz::authn::AuthError;
use seikika_authz::fga_dsl;
use seikika_derive::{Derived, Diagnostic, Entity, Score};
use seikika_model::extend;
use seikika_model::manifest::{Field, Kind, Manifest, Scorecard};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Who sent a request, mapped to a catalog user. Knowing it asks for no permission.
#[derive(Debug, Clone)]
pub(crate) struct Person {
    /// `user:<login>`
    pub user: String,
    pub subject: String,
    pub method: &'static str,
    /// What the token is limited to, such as `read`. None for whatever the person may do.
    pub scope: Option<&'static str>,
}

/// An authenticated caller, and what they may read by who they are.
#[derive(Debug, Clone)]
pub struct Caller {
    /// `user:<login>`
    pub user: String,
    pub subject: String,
    pub method: &'static str,
    pub reader: Reader,
}

/// What a person may read by who they are, whichever entity they look at.
#[derive(Debug, Clone, Default)]
pub struct Reader {
    pub admin: bool,
    /// Those of the groups named under `authz.readers` that they are a member of.
    pub(crate) groups: BTreeSet<String>,
}

/// Who may read a restricted part of an entity: those its facet admits, and the members of the
/// groups that `authz.readers` names for it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Guard<'a> {
    facet: Option<&'a str>,
    readers: &'a [String],
}

impl<'a> Guard<'a> {
    /// A field of an entity. One that is not declared is open.
    pub fn field(field: Option<&'a Field>) -> Self {
        field.map_or_else(Self::default, |f| Self {
            facet: f.facet.as_deref(),
            readers: &f.readers,
        })
    }

    /// The `summary` or the `details` of a scorecard.
    pub(crate) fn score(card: &'a Scorecard, part: &str) -> Self {
        Self {
            facet: Some(card.facet(part)),
            readers: card.readers.get(part).map_or(&[], Vec::as_slice),
        }
    }

    /// A document, panel or workload rule, whose facet alone decides.
    pub fn rule(facet: Option<&'a str>) -> Self {
        Self {
            facet,
            readers: &[],
        }
    }

    /// The relation that a restricted part needs. The facet `operator` is for portal admins,
    /// `public` or none is open, and any other name, such as `contact`, is for owners.
    pub(crate) fn needs(self) -> Option<&'static str> {
        match self.facet {
            None | Some("public") => None,
            Some("operator") => Some("admin"),
            Some(_) => Some("can_view_details"),
        }
    }

    /// Whether not everyone who sees the entity may read it.
    pub fn restricted(self) -> bool {
        self.needs().is_some()
    }
}

/// Entities whose id disagrees with the type that the permission model has for their kind. OpenFGA
/// knows an entity by its id alone, so it cannot decide about these, and nobody sees them.
///
/// A kind's own type is the one with its name, as `component` for `Component`. An id of that kind
/// with another prefix is hidden, unless the mapping itself writes the prefix of a type that the
/// model restricts too. For a kind that no type is named after, the types its mappings write stand
/// in for it, and only a prefix that they don't write is hidden. Where neither names a type, nothing
/// is hidden.
pub(crate) fn misfiled(
    manifest: &Manifest,
    model: &Value,
    entities: &BTreeMap<String, Entity>,
) -> BTreeSet<String> {
    let plain = |name: &str| name.replace(['-', '_'], "").to_ascii_lowercase();
    let types = model["type_definitions"].as_array().into_iter().flatten();
    let restricted: BTreeSet<&str> = types
        .filter_map(|t| t["type"].as_str())
        .filter(|ty| fga_dsl::has_relation(model, ty, "can_view"))
        .collect();
    let named_after = |kind: &str| -> Vec<&str> {
        let kind = plain(kind);
        let types = restricted.iter().copied();
        types.filter(|ty| plain(ty) == kind).collect()
    };
    let kinds: BTreeMap<&str, (&Kind, Vec<&str>)> = (manifest.kinds.iter())
        .map(|kind| (kind.name.as_str(), (kind, named_after(&kind.name))))
        .collect();
    let strays = |id: &str, entity: &Entity| {
        let Some((kind, own)) = kinds.get(entity.kind.as_str()) else {
            return false;
        };
        let prefix = id.split(':').next().unwrap_or_default();
        if own.contains(&prefix) {
            return false;
        }
        let covered = restricted.contains(prefix);
        let writes = |ty: &str| {
            let (single, double) = (format!("'{ty}:"), format!("\"{ty}:"));
            let mut ids = kind.map.iter().map(|rule| &rule.id);
            ids.any(|id| id.contains(&single) || id.contains(&double))
        };
        if own.is_empty() {
            !covered && !writes(prefix) && restricted.iter().any(|ty| writes(ty))
        } else {
            !(covered && writes(prefix))
        }
    };
    (entities.iter())
        .filter(|(id, entity)| strays(id, entity))
        .map(|(id, _)| id.clone())
        .collect()
}

/// What administrators read about the [`misfiled`] entities.
pub(crate) fn wrong_prefix(misfiled: &BTreeSet<String>) -> Option<Diagnostic> {
    let first = misfiled.first()?;
    Some(Diagnostic {
        code: "map.id-wrong-prefix",
        location: "entities".into(),
        message: format!(
            "{} id(s) have another prefix than the permission model's type for their kind, so they \
             are hidden (e.g. {}); correct the id in the mapping",
            misfiled.len(),
            first.chars().take(100).collect::<String>()
        ),
    })
}

tokio::task_local! {
    /// The snapshot (id and permission generation) a read is made against, and is checked against
    /// before its answer is served (`routes::coherent_read`). In a portal that shares Postgres,
    /// the publication head only moves forward, so every authorization answer in a read that is
    /// served is one that snapshot's permissions give, and only such a read may use or keep the
    /// snapshot's decisions. A read that raced a newer publication may keep a newer answer under
    /// the old snapshot, but no read of that snapshot can be served again.
    pub(crate) static FENCE: (String, i64);
}

/// Why a read whose [`FENCE`] no longer holds gets no permissions. Its caller never sees this.
pub(crate) const MOVED: &str = "a newer snapshot was published during this read";

/// What a caller may see of one entity.
#[derive(Debug, Clone, Copy, Default)]
pub struct Visibility {
    pub view: bool,
    pub details: bool,
}

impl Visibility {
    /// Being named as a reader opens this one part and never the entity itself.
    pub fn allows(self, reader: &Reader, guard: Guard<'_>) -> bool {
        self.view
            && (match guard.needs() {
                None => true,
                Some("admin") => reader.admin,
                Some(_) => self.details,
            } || guard.readers.iter().any(|g| reader.groups.contains(g)))
    }

    /// A restricted summary counts as hidden, including for skipped trait subjects.
    pub(crate) fn score_level<'a>(
        self,
        reader: &Reader,
        sc: &Scorecard,
        score: &'a Score,
    ) -> Option<&'a str> {
        self.allows(reader, Guard::score(sc, "summary"))
            .then_some(score.level.as_str())
    }
}

impl AppState {
    /// The [`Self::person`] who sent the request, with what they may read by who they are. While
    /// permissions cannot be checked this refuses, so a request that needs only the person asks
    /// for that.
    pub async fn caller(&self, headers: &HeaderMap) -> Result<Caller, Response> {
        let Person {
            user,
            subject,
            method,
            scope: _,
        } = self.person(headers).await?;
        let reader = self.reader(&user).await?;
        Ok(Caller {
            user,
            subject,
            method,
            reader,
        })
    }

    /// Authenticate the request and map the subject to a `user:` entity (by email for email
    /// subjects, else by login).
    pub(crate) async fn person(&self, headers: &HeaderMap) -> Result<Person, Response> {
        let get = |name: &str| crate::signin::header(headers, name);
        crate::audit::presented(headers);
        let id = match self.authn.authenticate(get).await {
            Ok(id) => id,
            Err(AuthError::Missing) if self.authn.sign_in().is_some() => {
                return Err(crate::signin::required());
            }
            Err(AuthError::Missing) if self.authn.only_tokens() => {
                return Err(crate::signin::token_needed());
            }
            Err(AuthError::Missing) => {
                return Err(problem(
                    StatusCode::UNAUTHORIZED,
                    "unauthenticated",
                    "sign in through the identity-aware proxy, an OIDC token or a personal access token",
                ));
            }
            Err(AuthError::Invalid(_)) => {
                return Err(problem(
                    StatusCode::UNAUTHORIZED,
                    "invalid-credentials",
                    "the supplied credentials are invalid",
                ));
            }
            Err(AuthError::Expired(m)) => {
                return Err(problem(StatusCode::UNAUTHORIZED, "token-expired", m));
            }
            // Not a refusal: a parent that read 401 here would withdraw a child's publication.
            Err(AuthError::Unavailable(m)) => {
                tracing::warn!(error = %m, "credentials could not be checked");
                return Err(problem(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "credentials-unavailable",
                    "the credential provider is unavailable; try again",
                ));
            }
        };
        crate::audit::identified(&id);
        // A browser sends a session's cookie by itself, so a request that may change something must
        // also prove that one of the portal's own pages made it.
        if id.method == "session"
            && !crate::scope::reads_only()
            && !crate::signin::from_this_portal(&self.authn, headers)
        {
            return Err(crate::signin::forged());
        }
        self.person_for_identity(&id)
    }

    /// Resolve an authenticated identity and enforce the portal's access configuration.
    #[allow(clippy::result_large_err)]
    pub(crate) fn person_for_identity(
        &self,
        id: &seikika_authz::authn::Identity,
    ) -> Result<Person, Response> {
        let mapped = self.user_for(id);
        if let Some((user, _)) = &mapped {
            crate::audit::mapped(user);
        }
        if !crate::scope::permits(&id.limits) {
            let scope = id.limits.scope.map_or("", |s| s.name());
            return Err(problem(
                StatusCode::FORBIDDEN,
                "insufficient-scope",
                format!("this token is limited to {scope}"),
            ));
        }
        if self.authz.is_none()
            && !self.config.allow_unrestricted
            && (self.config.auth_mode != "dev"
                || self.authn.config.mode != seikika_authz::authn::Mode::Dev)
        {
            return Err(problem(
                StatusCode::SERVICE_UNAVAILABLE,
                "missing-authorization-model",
                "shared access requires an authorization model",
            ));
        }
        let (user, subject) = mapped.ok_or_else(|| {
            problem(
                StatusCode::FORBIDDEN,
                "identity-unmapped",
                "the authenticated subject needs one matching catalog identity",
            )
        })?;
        Ok(Person {
            user,
            subject,
            method: id.method,
            scope: id.limits.scope.map(seikika_authz::authn::Scope::name),
        })
    }

    /// The catalog user an identity maps to, and the subject to know them by.
    ///
    /// An email matches in any ASCII case, since a provider may return it as the person typed it
    /// (#839), and the subject takes the catalog's spelling: policies and hearings tell people
    /// apart by it, so one person must not have two. An exact match stands, which keeps users
    /// whose emails differ only in case apart. Unicode case does not fold, because that can turn
    /// one address into another person's.
    fn user_for(&self, id: &seikika_authz::authn::Identity) -> Option<(String, String)> {
        let subject = id.subject.as_str();
        // Core resolved this user when it minted the credential (crate::surfaces).
        if id.method == "surface" {
            return subject
                .starts_with("user:")
                .then(|| (subject.to_owned(), subject.to_owned()));
        }
        if let Some(holder) = &id.holder {
            return self.user_of(holder, subject);
        }
        let github = self.authn.config.mode == seikika_authz::authn::Mode::GitHub;
        if id.method == "session" && github {
            // The subject is the account's ids, never empty ones.
            return self.user_holding(subject, |held| subject.split(' ').any(|id| id == held));
        }
        let external = matches!(id.method, "iap" | "oidc" | "session");
        if external && self.authn.config.subject_external_id.is_some() {
            return self.user_holding(subject, |held| held == subject);
        }
        let email = if external {
            self.authn.config.subject_claim == "email"
        } else {
            subject.contains('@')
        };
        if email {
            return self.user_with_email(subject);
        }
        let login = if external {
            subject
        } else {
            subject.strip_prefix("user:").unwrap_or(subject)
        };
        if login.is_empty() || login.contains(':') || login.trim() != login {
            return None;
        }
        let user = format!("user:{login}");
        if external && self.snapshot()?.derived.entities.get(&user)?.kind != "User" {
            return None;
        }
        Some((user, subject.to_owned()))
    }

    /// The person a token belongs to, as long as the catalog has them, and the subject to know
    /// them by. Whoever has the token's name now does not count.
    fn user_of(
        &self,
        holder: &seikika_authz::authn::Holder,
        name: &str,
    ) -> Option<(String, String)> {
        let user = if holder.ids.is_empty() {
            holder.user.clone()
        } else {
            let (user, _) =
                self.user_holding(name, |held| holder.ids.iter().any(|id| id == held))?;
            user
        };
        let snapshot = self.snapshot()?;
        let entity = snapshot.derived.entities.get(&user)?;
        let email = entity.fields.get("email").and_then(Value::as_str);
        let subject = match email.filter(|email| !email.is_empty() && name.contains('@')) {
            Some(email) => email,
            None if name.starts_with("user:") => &user,
            None => user.strip_prefix("user:").unwrap_or(&user),
        };
        (entity.kind == "User").then(|| (user.clone(), subject.to_owned()))
    }

    /// Gives the stored tokens to the people who have their names in the snapshot served now. It
    /// has to happen before a snapshot without one of these people replaces it. Returns whether
    /// it was done.
    pub(crate) async fn hold_tokens(&self) -> bool {
        let Some(snapshot) = self.snapshot() else {
            return true;
        };
        let person = |subject: &str| {
            let (user, _) = self.user_for(&seikika_authz::authn::Identity {
                subject: subject.to_owned(),
                method: "pat",
                limits: seikika_authz::authn::Limits::default(),
                holder: None,
            })?;
            let entity = snapshot.derived.entities.get(&user)?;
            let ids = entity.fields.get("externalIds").and_then(Value::as_array);
            let ids = ids.into_iter().flatten().filter_map(Value::as_str);
            (entity.kind == "User").then(|| seikika_authz::authn::Holder {
                ids: ids.map(str::to_owned).collect(),
                user: user.clone(),
            })
        };
        let held = self.authn.hold_tokens(person).await;
        if let Err(error) = &held {
            tracing::error!(%error, "cannot record who the access tokens belong to");
        }
        held.is_ok()
    }

    /// The one catalog `User` with this email, and the catalog's spelling of it.
    fn user_with_email(&self, subject: &str) -> Option<(String, String)> {
        let snapshot = self.snapshot()?;
        let entities = snapshot.derived.entities.iter();
        let held: Vec<(&String, &str)> = entities
            .filter(|(_, entity)| entity.kind == "User")
            .filter_map(|(user, entity)| Some((user, entity.fields.get("email")?.as_str()?)))
            .filter(|(_, email)| email.eq_ignore_ascii_case(subject))
            .collect();
        let exact: Vec<_> = held.iter().filter(|(_, e)| *e == subject).collect();
        let (user, email) = match (exact.as_slice(), held.as_slice()) {
            ([one], _) => **one,
            ([], [one]) => *one,
            _ => return None,
        };
        Some((user.clone(), email.to_owned()))
    }

    /// The one catalog `User` with an external id that `wanted` accepts, and their subject.
    fn user_holding(
        &self,
        subject: &str,
        wanted: impl Fn(&str) -> bool,
    ) -> Option<(String, String)> {
        let user = self.only_user(|fields| {
            let ids = fields.get("externalIds").and_then(Value::as_array);
            let mut ids = ids.into_iter().flatten().filter_map(Value::as_str);
            ids.any(&wanted)
        })?;
        Some((user, subject.to_owned()))
    }

    /// The one catalog `User` whose fields match. Two that do are nobody: guessing between them
    /// could sign a person in as someone else.
    fn only_user(&self, matches: impl Fn(&Map<String, Value>) -> bool) -> Option<String> {
        let snapshot = self.snapshot()?;
        let mut users = snapshot
            .derived
            .entities
            .iter()
            .filter(|(_, entity)| entity.kind == "User" && matches(&entity.fields));
        let (user, _) = users.next()?;
        users.next().is_none().then(|| user.clone())
    }

    /// The OpenFGA object for this portal, `portal:<name>`.
    pub fn portal_object(&self) -> String {
        format!("portal:{}", self.manifest.portal.name)
    }

    /// Whether `user` administers the portal, or the answer to a request that cannot tell.
    pub(crate) async fn is_admin(&self, user: &str) -> Result<bool, Response> {
        let Some(authz) = &self.authz else {
            return Ok(true);
        };
        if !fga_dsl::has_relation(authz.model(), "portal", "admin") {
            return Ok(false);
        }
        self.decide(&[(user.to_owned(), "admin".to_owned(), self.portal_object())])
            .await
            .map(|r| r[0])
            .map_err(|e| unanswered(&e))
    }

    /// What `user` reads by who they are, or the answer to a request that cannot tell.
    pub(crate) async fn reader(&self, user: &str) -> Result<Reader, Response> {
        let named = self.manifest.authz.iter().flat_map(|a| &a.readers);
        let named: BTreeSet<&str> = named
            .flat_map(|grant| &grant.groups)
            .filter_map(|group| group.strip_prefix("group:"))
            .collect();
        let named: Vec<String> = named.into_iter().map(str::to_owned).collect();
        let groups = self.member_groups(user, &named).await?;
        Ok(Reader {
            admin: self.is_admin(user).await?,
            groups: groups.iter().map(|g| format!("group:{g}")).collect(),
        })
    }

    /// Ask the authorizer, through the current snapshot's decisions when it keeps them. A
    /// portal that shares Postgres uses them only inside a read fenced to that same snapshot
    /// ([`FENCE`]): its permissions can move on under it, and only the fence proves they had not.
    /// A read outside a fence asks OpenFGA, which reads the permissions as they are now. One whose
    /// fence no longer holds is not answered at all: it is discarded and made again, so asking
    /// about thousands of entities first would only hold it up.
    pub(crate) async fn decide(
        &self,
        checks: &[seikika_authz::Tuple],
    ) -> Result<Vec<bool>, String> {
        let answers = self.answer(checks).await?;
        let allowed = answers.iter().filter(|allowed| **allowed).count();
        seikika_telemetry::catalog::record_authz(allowed as u64, (answers.len() - allowed) as u64);
        Ok(answers)
    }

    async fn answer(&self, checks: &[seikika_authz::Tuple]) -> Result<Vec<bool>, String> {
        let Some(authz) = &self.authz else {
            return Ok(vec![true; checks.len()]);
        };
        let p = self
            .snapshot()
            .ok_or("permission publication unavailable")?;
        let fence = FENCE.try_with(|(id, generation)| {
            *id == p.snapshot_id && *generation == p.permission_generation
        });
        if fence == Ok(false) {
            return Err(MOVED.into());
        }
        let Some(cache) = p
            .decisions
            .as_ref()
            .filter(|_| self.pg.is_none() || fence.is_ok())
        else {
            return authz.batch_check(checks).await;
        };
        cache.decide(checks, authz.as_ref()).await
    }

    /// Which of `groups` the user belongs to, by this portal's own model (`member` on
    /// `group:<id>`). Without authorization every group is granted, as every entity is visible;
    /// a model without `group#member` grants none.
    pub async fn member_groups(
        &self,
        user: &str,
        groups: &[String],
    ) -> Result<BTreeSet<String>, Response> {
        let Some(authz) = &self.authz else {
            return Ok(groups.iter().cloned().collect());
        };
        if groups.is_empty() || !fga_dsl::has_relation(authz.model(), "group", "member") {
            return Ok(Default::default());
        }
        let checks: Vec<_> = groups
            .iter()
            .map(|g| (user.to_owned(), "member".to_owned(), format!("group:{g}")))
            .collect();
        let answers = self.decide(&checks).await.map_err(|e| unanswered(&e))?;
        Ok(groups
            .iter()
            .zip(answers)
            .filter(|(_, member)| *member)
            .map(|(g, _)| g.clone())
            .collect())
    }

    /// Visibility of many entities for one caller (batched OpenFGA checks).
    pub async fn visibility(
        &self,
        caller: &Caller,
        ids: &[&str],
    ) -> Result<Vec<Visibility>, Response> {
        let Some(authz) = &self.authz else {
            return Ok(vec![
                Visibility {
                    view: true,
                    details: true
                };
                ids.len()
            ]);
        };
        let model = authz.model();
        let snapshot = self.snapshot();
        // Without a snapshot nothing says which are, so nobody sees any.
        let misfiled = |id: &str| (snapshot.as_ref()).is_none_or(|p| p.misfiled.contains(id));
        let mut checks = Vec::new();
        let mut plan = Vec::with_capacity(ids.len()); // per id: (view check index or fixed, details check index or fixed)
        for id in ids {
            let ty = id.split(':').next().unwrap_or_default();
            let mut slot = |rel: &str, fallback: bool| -> Result<usize, bool> {
                if fga_dsl::has_relation(model, ty, rel) {
                    checks.push((caller.user.clone(), rel.to_owned(), id.to_string()));
                    Ok(checks.len() - 1)
                } else {
                    Err(fallback)
                }
            };
            // Public by default (D15): types the model doesn't cover are visible to signed-in users;
            // their owner-only facets are visible to portal admins.
            let view = slot("can_view", true);
            let details = slot("can_view_details", caller.reader.admin);
            plan.push((view, details));
        }
        let results = self.decide(&checks).await.map_err(|e| unanswered(&e))?;
        let pick = |s: &Result<usize, bool>| match s {
            Ok(i) => results[*i],
            Err(f) => *f,
        };
        Ok(plan
            .iter()
            .zip(ids)
            .map(|((v, d), id)| {
                let hidden = misfiled(id);
                Visibility {
                    view: !hidden && pick(v),
                    details: !hidden && (pick(d) || caller.reader.admin),
                }
            })
            .collect())
    }

    /// Check one relation; `Ok(false)` when the model doesn't define it.
    pub async fn allowed(
        &self,
        caller: &Caller,
        relation: &str,
        object: &str,
    ) -> Result<bool, Response> {
        let Some(authz) = &self.authz else {
            return Ok(true);
        };
        let ty = object.split(':').next().unwrap_or_default();
        if !fga_dsl::has_relation(authz.model(), ty, relation)
            || (self.snapshot()).is_none_or(|p| p.misfiled.contains(object))
        {
            return Ok(false);
        }
        let check = (caller.user.clone(), relation.to_owned(), object.to_owned());
        match self.decide(&[check]).await.map(|r| r[0]) {
            Ok(ok) => Ok(ok),
            Err(e) => Err(unanswered(&e)),
        }
    }
}

/// The marker that replaces a hidden part: which relation is needed and who holds it. It says that
/// groups were named as readers, not which: the reader may not be allowed to see those.
pub fn redacted(d: &Derived, id: &str, guard: Guard<'_>) -> Value {
    let requires = guard.needs().unwrap_or("can_view_details");
    let ownership = d
        .entities
        .get(id)
        .and_then(|e| e.fields.get("ownership"))
        .filter(|o| !o.is_null());
    let owner = ownership
        .and_then(|o| o.get("owner"))
        .and_then(Value::as_str);
    let mut visible_to = match (requires, owner) {
        ("admin", _) => "portal admins".to_owned(),
        (_, Some(o)) => format!("members of {o} and portal admins"),
        // A claim that nobody verified gives its owner nothing yet.
        (_, None) if ownership.is_some() => "portal admins".to_owned(),
        (_, None) => "its owners and portal admins".to_owned(),
    };
    if !guard.readers.is_empty() {
        visible_to.push_str(", and the groups that the portal names as readers");
    }
    json!({"redacted": true, "requires": requires, "visible_to": visible_to})
}

/// The guard that keeps `reader` from what a rule finds: the rule's own, or that of a field its
/// `select` reads, since what it finds would tell them the field's value. A `select` that uses
/// `entity` as a whole, as `entity['name']` does, may read any field, and one that uses an
/// extension's namespace may read any field of it.
pub fn withheld<'a>(
    kind: &'a Kind,
    select: &str,
    facet: Option<&'a str>,
    reader: &Reader,
    vis: Visibility,
) -> Option<Guard<'a>> {
    let hidden = |guard: Guard<'a>| (!vis.allows(reader, guard)).then_some(guard);
    let named = seikika_expr::analysis::analyse(select)
        .ok()
        .filter(|a| !a.value_identifiers.contains("entity"))
        .map(|a| a.fields);
    let reads = |name: &String| {
        let root = name
            .split_once(extend::SEPARATOR)
            .map_or(name.as_str(), |(namespace, _)| namespace);
        named
            .as_ref()
            .is_none_or(|fields| fields.iter().any(|f| f == name || f == root))
    };
    hidden(Guard::rule(facet)).or_else(|| {
        kind.fields
            .iter()
            .filter(|(name, _)| reads(name))
            .find_map(|(_, field)| hidden(Guard::field(Some(field))))
    })
}

/// Extension declarations use dotted names while observations live under a namespace object.
/// Apply each child field's own visibility and keep its public siblings available.
pub(crate) fn protect_extension_fields(
    fields: &mut serde_json::Map<String, Value>,
    definitions: &std::collections::BTreeMap<String, Field>,
    visible: impl Fn(Guard<'_>) -> bool,
    mask: impl Fn(Guard<'_>) -> Option<Value>,
) {
    for (name, definition) in definitions {
        let guard = Guard::field(Some(definition));
        if !guard.restricted() {
            continue;
        }
        let Some((namespace, child)) = name.split_once('.') else {
            continue;
        };
        let Some(values) = fields.get_mut(namespace).and_then(Value::as_object_mut) else {
            continue;
        };
        if !visible(guard) && values.contains_key(child) {
            if let Some(marker) = mask(guard) {
                values.insert(child.into(), marker);
            } else {
                values.remove(child);
            }
        }
    }
}

impl AppState {
    /// An entity as `caller` may see it (fields with hidden facets replaced by markers).
    pub fn shape_entity(
        &self,
        p: &Published,
        caller: &Caller,
        id: &str,
        vis: Visibility,
        fields: Option<&[&str]>,
    ) -> Option<Value> {
        let e = p.derived.entities.get(id)?;
        let out = self.visible_fields(p, caller, id, vis, fields)?;
        Some(json!({"id": id, "kind": e.kind, "fields": out, "provenance": e.provenance}))
    }

    /// An entity's fields as `caller` may see them (hidden facets replaced by markers).
    pub fn visible_fields(
        &self,
        p: &Published,
        caller: &Caller,
        id: &str,
        vis: Visibility,
        fields: Option<&[&str]>,
    ) -> Option<serde_json::Map<String, Value>> {
        let e = p.derived.entities.get(id)?;
        let kind = self.manifest.kinds.iter().find(|k| k.name == e.kind)?;
        let mut out = serde_json::Map::new();
        for (name, value) in &e.fields {
            if fields.is_some_and(|fs| !fs.contains(&name.as_str())) {
                continue;
            }
            let guard = Guard::field(kind.fields.get(name));
            out.insert(
                name.clone(),
                if !guard.restricted() || vis.allows(&caller.reader, guard) {
                    value.clone()
                } else {
                    redacted(&p.derived, id, guard)
                },
            );
        }
        protect_extension_fields(
            &mut out,
            &kind.fields,
            |guard| vis.allows(&caller.reader, guard),
            |guard| Some(redacted(&p.derived, id, guard)),
        );
        Some(out)
    }

    /// Scorecard results for one entity as `caller` may see them.
    pub fn shape_scores(
        &self,
        p: &Published,
        caller: &Caller,
        id: &str,
        vis: Visibility,
    ) -> serde_json::Map<String, Value> {
        self.manifest
            .scorecards
            .iter()
            .filter_map(|sc| {
                let score = p.derived.scores.get(&sc.name)?.get(id)?;
                Some((
                    sc.name.clone(),
                    shape_score(&p.derived, caller, id, vis, sc, score),
                ))
            })
            .collect()
    }
}

/// Shape one already selected score using the same policy as the entity response.
pub(crate) fn shape_score(
    derived: &Derived,
    caller: &Caller,
    id: &str,
    vis: Visibility,
    sc: &Scorecard,
    score: &Score,
) -> Value {
    let hidden = |part| redacted(derived, id, Guard::score(sc, part));
    let level = vis.score_level(&caller.reader, sc, score);
    let mut card = json!({"level": level.map_or_else(|| hidden("summary"), Value::from)});
    // The presence of rules would disclose a protected trait's applicability.
    if sc.target_trait.is_some() && level.is_none() {
        return card;
    }
    let Some(rules) = &score.rules else {
        return card;
    };
    if !vis.allows(&caller.reader, Guard::score(sc, "details")) {
        card["rules"] = hidden("details");
        return card;
    }

    let fixes: std::collections::BTreeMap<_, _> = sc
        .rules
        .iter()
        .filter_map(|r| r.fix.as_ref().map(|fix| (&r.name, fix)))
        .collect();
    card["rules"] = Value::Object(
        rules
            .iter()
            .map(|(name, outcome)| {
                let fix = if outcome == "pass" {
                    None
                } else {
                    fixes.get(name)
                };
                let mut item = json!({"outcome": outcome, "fix": fix});
                if let Some(evidence) = score.evidence.get(name) {
                    item["evidence"] = evidence.clone();
                }
                (name.clone(), item)
            })
            .collect(),
    );
    card
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Arc;

    /// An authorizer that allows whatever it is asked, so only the portal itself refuses.
    struct Allow(Value);

    #[async_trait::async_trait]
    impl seikika_authz::Authorizer for Allow {
        async fn check(&self, _: &str, _: &str, _: &str) -> Result<bool, String> {
            Ok(true)
        }
        async fn batch_check(&self, checks: &[seikika_authz::Tuple]) -> Result<Vec<bool>, String> {
            Ok(vec![true; checks.len()])
        }
        async fn list_objects(&self, _: &str, _: &str, _: &str) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
        fn model(&self) -> &Value {
            &self.0
        }
        async fn sync_tuples(
            &self,
            _: &[seikika_authz::Tuple],
            _: &[seikika_authz::Tuple],
        ) -> Result<(), String> {
            Ok(())
        }
    }

    /// A portal without a snapshot, whose model lets everyone view and retire components and APIs.
    pub(crate) fn allowing() -> Arc<AppState> {
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:x", "seikika": "0.2"},
            "kinds": [],
        });
        let may = "  relations\n    define can_view: [user]\n    define can_view_details: [user]\n    define can_retire: [user]\n";
        let model = format!("model\n  schema 1.1\ntype user\ntype component\n{may}type api\n{may}");
        crate::app_state_with(
            serde_json::from_value(document.clone()).unwrap(),
            &document,
            Arc::new(seikika_store::SharedMem(Default::default())),
            None,
            Default::default(),
            seikika_authz::authn::Authenticator::new(
                seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
                None,
            ),
            Some(Arc::new(Allow(fga_dsl::to_json(&model).unwrap()))),
        )
    }

    /// A snapshot of components with these ids, of which `misfiled` are hidden.
    pub(crate) fn snapshot(id: &str, ids: &[&str], misfiled: &[&str]) -> Arc<Published> {
        let entity = Entity {
            kind: "Component".into(),
            fields: Map::new(),
            provenance: BTreeMap::new(),
            inbound: BTreeMap::new(),
            records: Vec::new(),
        };
        let entities = ids.iter().map(|id| ((*id).to_owned(), entity.clone()));
        Arc::new(Published {
            misfiled: misfiled.iter().map(|id| (*id).to_owned()).collect(),
            snapshot_id: id.into(),
            permission_generation: 0,
            derived: Arc::new(Derived {
                entities: entities.collect(),
                ..Default::default()
            }),
            input_version: 1,
            recompute: Default::default(),
            published_at: std::time::SystemTime::now(),
            epoch: String::new(),
            store: "memory",
            as_of: None,
            decisions: None,
            by_field: Default::default(),
            parts: Default::default(),
        })
    }

    #[tokio::test]
    async fn no_answer_of_the_model_opens_a_misfiled_entity() {
        let state = allowing();
        let caller = Caller {
            user: "user:ann".into(),
            subject: "ann".into(),
            method: "dev",
            reader: Reader {
                admin: true,
                groups: BTreeSet::new(),
            },
        };
        let ids = ["component:a", "api:a", "cmp:a"];
        let retire = async |id: &str| state.allowed(&caller, "can_retire", id).await.unwrap();
        // Nothing says yet which entities are misfiled.
        assert!(!retire("component:a").await);
        assert!(state.visibility(&caller, &ids).await.is_err());

        let published = snapshot("1.a", &ids, &["api:a", "cmp:a"]);
        state.current.send_replace(Some(published));
        assert!(retire("component:a").await && !retire("api:a").await);
        let seen = state.visibility(&caller, &ids).await.unwrap();
        let seen: Vec<_> = seen.iter().map(|v| (v.view, v.details)).collect();
        assert_eq!(seen, [(true, true), (false, false), (false, false)]);
    }

    /// Which of `ids`, all of `kind`, are hidden where the model restricts components, APIs and
    /// `svc`, and has no rule about who may view a group.
    fn hidden(kind: &str, map: &str, ids: &[&str]) -> Vec<String> {
        let manifest = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "ids", "owner": "group:x", "seikika": "0.1"},
            "connectors": [{"name": "git", "package": "builtin:git-files", "runtime": "remote",
                            "records": ["file"]}],
            "kinds": [{"name": kind, "identityFrom": ["connector:git"],
                       "sources": {"default": ["connector:git"]},
                       "fields": {"title": {"type": "string"}},
                       "map": [{"from": "git/file", "id": map, "set": "{'title': 'x'}"}]}],
        });
        let (manifest, problems) = seikika_model::validate_manifest(&manifest, "seikika.yaml");
        let manifest = manifest.unwrap_or_else(|| panic!("{problems:#?}"));
        let view = "define can_view: [user]\n";
        let model = format!(
            "model\n  schema 1.1\ntype user\ntype component\n  relations\n    {view}type api\n  relations\n    {view}type svc\n  relations\n    {view}type group\n  relations\n    define member: [user]\n"
        );
        let model = fga_dsl::to_json(&model).unwrap();
        let entity = Entity {
            kind: kind.into(),
            fields: Map::new(),
            provenance: BTreeMap::new(),
            inbound: BTreeMap::new(),
            records: Vec::new(),
        };
        let entities = ids.iter().map(|id| ((*id).to_owned(), entity.clone()));
        let hidden = misfiled(&manifest, &model, &entities.collect());
        hidden.into_iter().collect()
    }

    #[test]
    fn a_kind_keeps_to_the_type_named_after_it() {
        let ids = [
            "Component:a",
            "api:a",
            "cmp:a",
            "component:a",
            "group:a",
            "odd",
        ];
        assert_eq!(
            hidden("Component", "record.id", &ids),
            ["Component:a", "api:a", "cmp:a", "group:a", "odd"]
        );
        // The mapping may choose another restricted type, and never an open one.
        let map = "record.api ? 'api:' + record.id : 'cmp:' + record.id";
        assert_eq!(hidden("Component", map, &["api:a", "cmp:a"]), ["cmp:a"]);
    }

    #[test]
    fn a_kind_without_its_own_type_keeps_to_what_its_mapping_writes() {
        let map = "has(record.id) ? record.id : 'svc:' + record.name";
        let ids = ["Service:a", "api:a", "svc:a"];
        assert_eq!(hidden("Service", map, &ids), ["Service:a"]);
        let map = "record.plan ? 'plan:' + record.name : 'svc:' + record.name";
        assert!(hidden("Service", map, &["plan:a", "svc:a"]).is_empty());
    }

    #[test]
    fn a_kind_whose_type_nothing_names_is_not_judged() {
        // Going by its other items would let one stray id hide all of a kind that is open.
        assert!(hidden("Service", "record.id", &["svc:a", "Service:b"]).is_empty());
    }

    #[test]
    fn a_kind_the_model_does_not_restrict_stays_open() {
        assert!(hidden("Domain", "record.id", &["domain:a", "x:a", "component:a"]).is_empty());
        assert!(hidden("Group", "'group:' + record.id", &["group:a"]).is_empty());
    }
}
