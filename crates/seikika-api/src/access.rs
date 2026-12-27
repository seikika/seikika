//! The one policy enforcement point (docs/v1-spec.md §6.5, §9): who the caller is, what they may
//! see, and facet shaping with redaction markers. Every read path goes through here.

use crate::routes::{problem, unanswered};
use crate::state::{AppState, Published};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use seikika_authz::authn::AuthError;
use seikika_authz::fga_dsl;
use seikika_derive::Derived;
use serde_json::{Map, Value, json};

/// An authenticated caller, mapped to a catalog user.
#[derive(Debug, Clone)]
pub struct Caller {
    /// `user:<login>`
    pub user: String,
    pub subject: String,
    pub method: &'static str,
    pub admin: bool,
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
    pub(crate) fn allows_facet(self, admin: bool, facet: Option<&str>) -> bool {
        self.view
            && match facet {
                None | Some("public") => true,
                Some("operator") => admin,
                Some(_) => self.details,
            }
    }
}

pub(crate) fn score_facet<'a>(card: &'a seikika_model::manifest::Scorecard, part: &str) -> &'a str {
    card.facet(part)
}

impl AppState {
    /// Authenticate the request and map the subject to a `user:` entity (by email for email
    /// subjects, else by login).
    pub async fn caller(&self, headers: &HeaderMap) -> Result<Caller, Response> {
        let get = |name: &str| crate::signin::header(headers, name);
        let id = match self.authn.authenticate(get).await {
            Ok(id) => id,
            Err(AuthError::Missing) if self.authn.sign_in().is_some() => {
                return Err(crate::signin::required());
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
        // A browser sends a session's cookie by itself, so a request that may change something must
        // also prove that one of the portal's own pages made it.
        if id.method == "session"
            && !crate::scope::reads_only()
            && !crate::signin::from_this_portal(&self.authn, headers)
        {
            return Err(crate::signin::forged());
        }
        self.caller_for_identity(id).await
    }

    /// Resolve an authenticated identity and enforce the portal's access configuration.
    pub(crate) async fn caller_for_identity(
        &self,
        id: seikika_authz::authn::Identity,
    ) -> Result<Caller, Response> {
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
        let (user, subject) = self.user_for(&id).ok_or_else(|| {
            problem(
                StatusCode::FORBIDDEN,
                "identity-unmapped",
                "the authenticated subject needs one matching catalog identity",
            )
        })?;
        let admin = self.is_admin(&user).await;
        Ok(Caller {
            user,
            subject,
            method: id.method,
            admin,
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

    pub(crate) async fn is_admin(&self, user: &str) -> bool {
        let Some(authz) = &self.authz else {
            return true;
        };
        if !fga_dsl::has_relation(authz.model(), "portal", "admin") {
            return false;
        }
        self.decide(&[(user.to_owned(), "admin".to_owned(), self.portal_object())])
            .await
            .map(|r| r[0])
            .unwrap_or(false)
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

    /// Which of `groups` the caller belongs to, by this portal's own model (`member` on
    /// `group:<id>`). Without authorization every group is granted, as every entity is visible;
    /// a model without `group#member` grants none.
    pub async fn member_groups(
        &self,
        caller: &Caller,
        groups: &[String],
    ) -> Result<std::collections::BTreeSet<String>, Response> {
        let Some(authz) = &self.authz else {
            return Ok(groups.iter().cloned().collect());
        };
        if groups.is_empty() || !fga_dsl::has_relation(authz.model(), "group", "member") {
            return Ok(Default::default());
        }
        let checks: Vec<_> = groups
            .iter()
            .map(|g| {
                (
                    caller.user.clone(),
                    "member".to_owned(),
                    format!("group:{g}"),
                )
            })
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
            let details = slot("can_view_details", caller.admin);
            plan.push((view, details));
        }
        let results = self.decide(&checks).await.map_err(|e| unanswered(&e))?;
        let pick = |s: &Result<usize, bool>| match s {
            Ok(i) => results[*i],
            Err(f) => *f,
        };
        Ok(plan
            .iter()
            .map(|(v, d)| Visibility {
                view: pick(v),
                details: pick(d) || caller.admin,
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
        if !fga_dsl::has_relation(authz.model(), ty, relation) {
            return Ok(false);
        }
        let check = (caller.user.clone(), relation.to_owned(), object.to_owned());
        match self.decide(&[check]).await.map(|r| r[0]) {
            Ok(ok) => Ok(ok),
            Err(e) => Err(unanswered(&e)),
        }
    }
}

/// The marker that replaces a hidden facet: which relation is needed and who holds it.
pub(crate) fn redacted(d: &Derived, id: &str, requires: &str) -> Value {
    let owner = d
        .entities
        .get(id)
        .and_then(|e| e.fields.get("ownership"))
        .and_then(|o| o.get("owner"))
        .and_then(Value::as_str);
    let visible_to = match (requires, owner) {
        ("admin", _) | (_, None) => "portal admins".to_owned(),
        (_, Some(o)) => format!("members of {o} and portal admins"),
    };
    json!({"redacted": true, "requires": requires, "visible_to": visible_to})
}

/// Facet level for a facet name: `public`, `operator`, or owner-only (any other name, e.g. `contact`).
pub(crate) fn facet_needs(facet: Option<&str>) -> Option<&'static str> {
    match facet {
        None | Some("public") => None,
        Some("operator") => Some("admin"),
        Some(_) => Some("can_view_details"),
    }
}

/// Extension declarations use dotted names while observations live under a namespace object.
/// Apply each child field's own visibility and keep its public siblings available.
pub(crate) fn protect_extension_fields(
    fields: &mut serde_json::Map<String, Value>,
    definitions: &std::collections::BTreeMap<String, seikika_model::manifest::Field>,
    visible: impl Fn(&str) -> bool,
    mask: impl Fn(&str) -> Option<Value>,
) {
    for (name, definition) in definitions {
        let Some(facet) = definition.facet.as_deref() else {
            continue;
        };
        let Some(needs) = facet_needs(Some(facet)) else {
            continue;
        };
        let Some((namespace, child)) = name.split_once('.') else {
            continue;
        };
        let Some(values) = fields.get_mut(namespace).and_then(Value::as_object_mut) else {
            continue;
        };
        if !visible(facet) && values.contains_key(child) {
            if let Some(marker) = mask(needs) {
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
            let needs = facet_needs(kind.fields.get(name).and_then(|f| f.facet.as_deref()));
            let ok = match needs {
                None => true,
                Some("admin") => caller.admin,
                Some(_) => vis.details,
            };
            out.insert(
                name.clone(),
                if ok {
                    value.clone()
                } else {
                    redacted(&p.derived, id, needs.unwrap())
                },
            );
        }
        protect_extension_fields(
            &mut out,
            &kind.fields,
            |facet| vis.allows_facet(caller.admin, Some(facet)),
            |needs| Some(redacted(&p.derived, id, needs)),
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
        let mut out = serde_json::Map::new();
        for sc in &self.manifest.scorecards {
            let Some(score) = p.derived.scores.get(&sc.name).and_then(|m| m.get(id)) else {
                continue;
            };
            let summary = score_facet(sc, "summary");
            let show_summary = vis.allows_facet(caller.admin, Some(summary));
            let level = if show_summary {
                json!(score.level)
            } else {
                redacted(
                    &p.derived,
                    id,
                    if summary == "operator" {
                        "admin"
                    } else {
                        "can_view_details"
                    },
                )
            };
            let mut card = json!({"level": level});
            if sc.target_trait.is_some() && !show_summary {
                // An empty rules map on skipped subjects would reveal a protected applicability
                // decision through the presence of the rules key.
                out.insert(sc.name.clone(), card);
                continue;
            }
            if let Some(rules) = &score.rules {
                let details = score_facet(sc, "details");
                card["rules"] = if vis.allows_facet(caller.admin, Some(details)) {
                    let fixes: serde_json::Map<String, Value> = sc
                        .rules
                        .iter()
                        .filter_map(|r| r.fix.as_ref().map(|f| (r.name.clone(), json!(f))))
                        .collect();
                    let detailed: serde_json::Map<String, Value> = rules
                        .iter()
                        .map(|(name, outcome)| {
                            let mut o = json!({"outcome": outcome, "fix": if outcome == "pass" { Value::Null } else { fixes.get(name).cloned().unwrap_or(Value::Null) }});
                            if let Some(ev) = score.evidence.get(name) {
                                o["evidence"] = ev.clone();
                            }
                            (name.clone(), o)
                        })
                        .collect();
                    Value::Object(detailed)
                } else {
                    redacted(
                        &p.derived,
                        id,
                        if details == "operator" {
                            "admin"
                        } else {
                            "can_view_details"
                        },
                    )
                };
            }
            out.insert(sc.name.clone(), card);
        }
        out
    }
}
