//! `seikika validate` (docs/v1-spec.md §5): schema, cross-references, form subset, CEL, files and
//! fixtures. The cross-reference and form-subset checks mirror
//! `examples/reference-portal/tools/validate.py`; the CEL, duplicate-name,
//! authority and file checks are additional.

mod collections;
mod form;

mod traits;

use crate::diagnostics::{Diagnostic, Report};
use crate::load::{self, LoadError, Source};
use crate::manifest::{Manifest, TupleDerivation};
use crate::{messages, schema};
use seikika_expr::Site;
use seikika_expr::types::{Ty, Want};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Load and validate the portal at `path` (a manifest file or a portal directory).
pub fn validate_portal(path: &Path) -> Result<Report, LoadError> {
    let src = load::load(path)?;
    let mut report = Report {
        manifest: src.manifest_file.clone(),
        included: src.included.clone(),
        warnings: src.warnings.clone(),
        ..Report::default()
    };
    let (manifest, mut errors) = validate_source(&src);
    if let Some(m) = &manifest {
        let mut warnings = deprecated_reads(m, &src.manifest_file);
        warnings.extend(null_comparisons(m, &src.manifest_file));
        warnings.extend(impossible_types(m, &src.manifest_file));
        warnings.extend(optional_evidence(m, &src.manifest_file));
        warnings.extend(approvers_by_login(m, &src.manifest_file));
        warnings.extend(without_effect(m, &src.manifest_file));
        warnings.extend(left_out_of_the_ui(m, &src.manifest_file));
        as_written(m, &mut warnings);
        src.relocate(&mut warnings);
        report.warnings.extend(warnings);
        let mut file_errors = check_files(&src.root, &src.manifest_file, m);
        as_written(m, &mut file_errors);
        src.relocate(&mut file_errors);
        errors.extend(file_errors);
    }
    let (count, fixture_errors) = messages::validate_fixtures(&src.root, manifest.as_ref());
    report.messages = count;
    errors.extend(fixture_errors);
    if let Some(m) = &manifest {
        match messages::fixture_sets(&src.root, &m.tests) {
            Err(e) => errors.push(e),
            Ok(sets) => {
                for name in sets.keys().filter(|s| !s.is_empty()) {
                    let prefix = format!("fixture-sets/{name}");
                    let (count, diagnostics) =
                        messages::validate_fixtures(&src.root.join(&prefix), Some(m));
                    report.messages += count;
                    errors.extend(diagnostics.into_iter().map(|mut d| {
                        d.file = format!("{prefix}/{}", d.file);
                        d
                    }));
                }
            }
        }
    }
    report.errors = errors;
    Ok(report)
}

/// Rules and computed fields that read a reserved kind's deprecated field
/// (`reserved.deprecated`, D01M91JBYV2Z4TGTJ6YQ1XVXJ61): they still work, and break when a major
/// release removes the field. `file` labels the diagnostics.
pub fn deprecated_reads(m: &Manifest, file: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (ki, k) in m.kinds.iter().enumerate().filter(|(_, k)| k.reserved) {
        let gone: Vec<(&String, &String)> = k
            .fields
            .iter()
            .filter_map(|(f, d)| d.deprecated.as_ref().map(|why| (f, why)))
            .collect();
        let mut check = |cel: &str, path: String| {
            for (f, why) in &gone {
                let read = format!("entity.{f}");
                let reads = cel.match_indices(&read).any(|(i, _)| {
                    let before = cel[..i].chars().next_back();
                    let after = cel[i + read.len()..].chars().next();
                    !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
                        && !after.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
                });
                if reads {
                    out.push(Diagnostic {
                        code: "reserved.deprecated",
                        file: file.to_owned(),
                        path: path.clone(),
                        message: format!(
                            "reads {}.{f}, which is deprecated: {why}. A major release removes it",
                            k.name
                        ),
                    });
                }
            }
        };
        if gone.is_empty() {
            continue;
        }
        for (si, sc) in m.scorecards.iter().enumerate() {
            if !sc.targets_kind(k) {
                continue;
            }
            for (ri, r) in sc.rules.iter().enumerate() {
                let exprs = [
                    Some(&r.check),
                    r.evidence.as_ref(),
                    r.measure.as_ref(),
                    r.value.as_ref(),
                ];
                for cel in exprs.into_iter().flatten() {
                    check(cel, format!("/scorecards/{si}/rules/{ri}"));
                }
            }
        }
        for (f, d) in &k.fields {
            if let Some(cel) = &d.computed {
                check(cel, format!("/kinds/{ki}/fields/{f}"));
            }
        }
    }
    out
}

/// Settings that the schema accepts and nothing reads yet (`setting.no-effect`). `file` labels the
/// diagnostics.
pub fn without_effect(m: &Manifest, file: &str) -> Vec<Diagnostic> {
    let mut paths: Vec<(String, &str)> = Vec::new();
    for (i, bundle) in m.ui.iter().flat_map(|ui| ui.bundles.iter().enumerate()) {
        for (j, mount) in bundle.mounts.iter().enumerate() {
            if !mount.slot.starts_with("page:") {
                paths.push((format!("/ui/bundles/{i}/mounts/{j}/slot"), "This slot"));
            }
        }
    }
    for (i, kind) in m.kinds.iter().enumerate() {
        if !kind.write_back.is_empty() {
            paths.push((format!("/kinds/{i}/writeBack"), "writeBack"));
        }
    }
    for (i, action) in m.actions.iter().enumerate() {
        let promoted = action.mcp.as_ref().and_then(|v| v.get("promote"));
        if promoted.is_some() {
            paths.push((format!("/actions/{i}/mcp/promote"), "mcp.promote"));
        }
        if names_an_unknown_widget(&action.inputs) {
            paths.push((format!("/actions/{i}/inputs"), "x-seikika-widget"));
        }
    }
    paths
        .into_iter()
        .map(|(path, setting)| Diagnostic {
            code: "setting.no-effect",
            file: file.to_owned(),
            path,
            message: format!("{setting} has no effect in this release"),
        })
        .collect()
}

/// Bundles and pages that the portal does not serve (`ui.left-out`). They are warnings because 0.20
/// accepted these manifests, when nothing read them. `file` labels the diagnostics.
pub fn left_out_of_the_ui(m: &Manifest, file: &str) -> Vec<Diagnostic> {
    let Some(ui) = &m.ui else {
        return Vec::new();
    };
    let mut found: Vec<(String, String)> = Vec::new();
    for (i, bundle) in ui.bundles.iter().enumerate() {
        if !bundle.entry_is_servable() {
            found.push((
                format!("/ui/bundles/{i}/entry"),
                format!("{:?} is not a .js or .mjs file below path", bundle.entry),
            ));
        }
    }
    for (i, bundle) in ui.bundles.iter().enumerate() {
        if bundle.leaves_its_package() {
            found.push((
                format!("/ui/bundles/{i}/path"),
                "the package names hidden files or files outside its own directory".into(),
            ));
        }
    }
    found.extend(ui.pages().1);
    found
        .into_iter()
        .map(|(path, reason)| Diagnostic {
            code: "ui.left-out",
            file: file.to_owned(),
            path,
            message: format!("The portal leaves this out: {reason}"),
        })
        .collect()
}

/// Whether an input schema names a widget anywhere that no form knows. `textarea` is known.
fn names_an_unknown_widget(schema: &Value) -> bool {
    match schema {
        Value::Object(o) => {
            o.get("x-seikika-widget").is_some_and(|w| w != "textarea")
                || o.values().any(names_an_unknown_widget)
        }
        Value::Array(items) => items.iter().any(names_an_unknown_widget),
        _ => false,
    }
}

/// A forge that says who people are (`identity: true`) but lists no approvers' account ids
/// (`users`): approvals then go by login, which a forge can give to another account after a
/// rename or deletion (`identity.approvers-by-login`). `file` labels the diagnostics.
pub fn approvers_by_login(m: &Manifest, file: &str) -> Vec<Diagnostic> {
    m.forges
        .iter()
        .enumerate()
        .filter(|(_, f)| f.identity && f.users.is_empty())
        .map(|(i, f)| Diagnostic {
            code: "identity.approvers-by-login",
            file: file.to_owned(),
            path: format!("/forges/{i}"),
            message: format!(
                "forge {} says who approvers are, but lists no account ids, so a login it gives \
                 to someone else after a rename can approve: list them under users, \
                 login: id from the forge's GET /user",
                f.url
            ),
        })
        .collect()
}

/// Publisher pins with a verifier that still accept a publication without evidence
/// (`evidence: optional`, the default): whoever can write the source strips the evidence and the
/// publication passes (`identity.evidence-optional`). `file` labels the diagnostics.
pub fn optional_evidence(m: &Manifest, file: &str) -> Vec<Diagnostic> {
    let Some(federation) = &m.federation else {
        return Vec::new();
    };
    federation
        .report_sources
        .iter()
        .filter_map(|(key, source)| {
            let pin = source.publisher.as_ref()?;
            let verifier = pin.verifier_name();
            (pin.evidence.as_deref() != Some("required")
                && federation.identity_providers.contains_key(verifier))
            .then(|| Diagnostic {
                code: "identity.evidence-optional",
                file: file.to_owned(),
                path: format!(
                    "/federation/reportSources/{}/publisher",
                    key.replace('/', "~1")
                ),
                message: format!(
                    "{verifier} verifies evidence for this source, but evidence is optional, so a \
                     publication with its evidence removed is still accepted: set evidence: required"
                ),
            })
        })
        .collect()
}

/// What a rule check that errors on an absent field does to the entity's score.
const UNKNOWN_CHECK: &str =
    "the rule scores unknown rather than fail, and its level can still be granted";

/// Scorecard rules, `appliesTo` filters and computed fields that compare an `entity` field with
/// `null` without testing it with `has()` (`cel.null-compare`, issue #434). Reading an absent
/// field is an error, so on an entity without the field the comparison is unknown, not `false`:
/// a rule like `entity.system != null` scores unknown there, not fail, so its level can still be
/// granted; an `appliesTo` still applies and a computed field is left unset. `file` labels the
/// diagnostics.
pub fn null_comparisons(m: &Manifest, file: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut check = |cel: &str, path: String, so: &str| {
        for field in seikika_expr::analysis::unguarded_null_comparisons(cel) {
            out.push(Diagnostic {
                code: "cel.null-compare",
                file: file.to_owned(),
                path: path.clone(),
                message: format!(
                    "compares entity.{field} with null: on an entity without the field this is \
                     unknown, not false, so {so}. Use has(entity.{field}) (or \
                     !has(entity.{field}))"
                ),
            });
        }
    };
    for (si, sc) in m.scorecards.iter().enumerate() {
        if let Some(cel) = &sc.applies_to {
            check(
                cel,
                format!("/scorecards/{si}/appliesTo"),
                "the scorecard still scores the entity",
            );
        }
        for (ri, r) in sc.rules.iter().enumerate() {
            let exprs = [
                ("check", Some(&r.check)),
                ("evidence", r.evidence.as_ref()),
                ("measure", r.measure.as_ref()),
                ("value", r.value.as_ref()),
            ];
            for (key, cel) in exprs {
                let Some(cel) = cel else { continue };
                let so = match key {
                    "check" => UNKNOWN_CHECK.to_owned(),
                    _ => format!("the rule's {key} is unknown"),
                };
                check(cel, format!("/scorecards/{si}/rules/{ri}/{key}"), &so);
            }
        }
    }
    for (ki, k) in m.kinds.iter().enumerate() {
        for (f, d) in &k.fields {
            if let Some(cel) = &d.computed {
                check(
                    cel,
                    format!("/kinds/{ki}/fields/{f}/computed"),
                    "the field is left unset",
                );
            }
        }
    }
    out
}

/// The type of an entity of `kind`, as its fields are declared. A field that is not set is no
/// problem here: reading one is unknown, which a rule may rely on.
fn entity_type(kind: &crate::manifest::Kind) -> Ty {
    let mut fields = BTreeMap::from([("id".to_owned(), Ty::String)]);
    for (name, field) in &kind.fields {
        let named = |ty: &str| match ty {
            "string" | "ref" => Ty::String,
            "boolean" => Ty::Bool,
            "integer" => Ty::Int,
            "number" => Ty::Number,
            "object" => Ty::Map(BTreeMap::new()),
            _ => Ty::Any,
        };
        let ty = match field.ty.as_str() {
            "enum" => Ty::OneOf(field.values.iter().flatten().cloned().collect()),
            "list" => Ty::List(Box::new(field.items.as_deref().map_or(Ty::Any, named))),
            other => named(other),
        };
        match name.split_once('.') {
            Some((namespace, name)) if field.namespace.as_deref() == Some(namespace) => {
                let extension = fields
                    .entry(namespace.to_owned())
                    .or_insert_with(|| Ty::Map(BTreeMap::new()));
                if let Ty::Map(extension) = extension {
                    extension.insert(name.to_owned(), ty);
                }
            }
            _ => {
                fields.insert(name.clone(), ty);
            }
        }
    }
    Ty::Map(fields)
}

/// Rules, `appliesTo` filters and computed fields that cannot work with values of the types their
/// kind declares (`cel.type`): a check that answers no boolean, a comparison that is never true,
/// or an operator that does not take its operands. A failed evaluation makes a rule unknown, and
/// an unknown rule does not hold a level back, so none of them reports itself.
pub fn impossible_types(m: &Manifest, file: &str) -> Vec<Diagnostic> {
    let policy = Ty::of(&serde_json::json!(m.policies));
    let types: BTreeMap<&str, Ty> = m
        .kinds
        .iter()
        .map(|k| (k.name.as_str(), entity_type(k)))
        .collect();
    let mut out: Vec<Diagnostic> = Vec::new();
    for (path, expr, kind) in entity_expressions(m) {
        let Some(entity) = types.get(kind) else {
            continue;
        };
        let want = match path.rsplit('/').next() {
            Some("check" | "appliesTo") => Want::Bool,
            Some("measure" | "value") => Want::Number,
            _ => Want::Anything,
        };
        let vars = [("entity", entity.clone()), ("policy", policy.clone())];
        for message in seikika_expr::types::problems(expr, &vars, want) {
            if !out.iter().any(|d| d.path == path && d.message == message) {
                out.push(Diagnostic {
                    code: "cel.type",
                    file: file.to_owned(),
                    path: path.clone(),
                    message,
                });
            }
        }
    }
    out
}

/// [`validate_manifest`] on a loaded source, with each diagnostic pointing at the file (and the
/// pointer in it) its value came from, not the merged document.
pub fn validate_source(src: &Source) -> (Option<Manifest>, Vec<Diagnostic>) {
    let (mut m, mut errors) = validate_manifest(&src.document, &src.manifest_file);
    if let Some(manifest) = m.as_mut() {
        manifest.field_origins = src.field_origins();
        manifest.review_sources = src.review_sources();
        manifest.review_files = src.review_files();
        // The directory the manifest loaded from, so the server names its own clone of each git
        // child per parent (two checkouts on one machine keep separate clones), and what it clones
        // there. Runtime only: set here, after load, so neither enters the canonical manifest or
        // its hash.
        if let Some(fed) = manifest.federation.as_mut() {
            fed.resolved_children = (fed.children.iter())
                .map(|c| {
                    crate::federation::resolved_child(
                        &src.root,
                        &c.git,
                        c.key.as_deref(),
                        c.branch.as_deref(),
                    )
                })
                .collect();
            fed.root = Some(src.root.display().to_string());
        }
        src.resolve_program_paths(manifest);
        if let Some(branding) = manifest.portal.branding.as_mut()
            && let Err(message) = branding.resolve_logo(&src.root)
        {
            errors.push(Diagnostic {
                code: "file.branding-logo",
                file: src.manifest_file.clone(),
                path: "/portal/branding/logo".into(),
                message,
            });
        }
    }
    src.relocate(&mut errors);
    (m, errors)
}

/// Validate a manifest document. Returns the typed manifest when the schema passed, plus every
/// diagnostic. `file` labels diagnostics.
pub fn validate_manifest(doc: &Value, file: &str) -> (Option<Manifest>, Vec<Diagnostic>) {
    let mut v = Checker {
        file: file.to_string(),
        errors: Vec::new(),
    };
    for (ptr, msg) in schema::errors(schema::manifest(), doc) {
        v.push("schema", ptr, msg);
    }
    if !v.errors.is_empty() {
        return (None, v.errors); // shapes aren't guaranteed, so skip the typed checks
    }
    let manifest: Manifest = match serde_json::from_value(doc.clone()) {
        Ok(m) => m,
        Err(e) => {
            v.push(
                "schema",
                String::new(),
                format!("manifest doesn't match the typed model: {e}"),
            );
            return (None, v.errors);
        }
    };
    for c in &manifest.extension_conflicts {
        v.push(c.code, c.path.clone(), c.message.clone());
    }
    v.cross_references(&manifest);
    for name in manifest.portal.expected_inventories.keys() {
        let message = match manifest.scorecards.iter().find(|c| &c.name == name) {
            None => format!("unknown scorecard {name}"),
            Some(c) if c.expected_inventory.is_some() => {
                format!("scorecard {name} already declares expectedInventory")
            }
            Some(_) => continue,
        };
        v.push(
            "xref.inventory",
            format!("/portal/expectedInventories/{name}"),
            message,
        );
    }
    for (i, card) in manifest.scorecards.iter().enumerate() {
        if (card.expected_inventory.is_some()
            || manifest
                .portal
                .expected_inventories
                .contains_key(&card.name))
            && card.reads_execution_gaps()
        {
            v.push(
                "xref.inventory",
                format!("/scorecards/{i}"),
                format!("{} cannot observe its own execution coverage", card.name),
            );
        }
    }
    v.readers(&manifest);
    v.federated_display(&manifest);
    v.report_federation(&manifest);
    v.identity(&manifest);
    v.form_subset(&manifest);
    v.executors(&manifest);
    v.cel(&manifest);
    as_written(&manifest, &mut v.errors);
    (Some(manifest), v.errors)
}

/// Point each diagnostic about a part that an extension adds to a kind at the extension.
fn as_written(m: &Manifest, diagnostics: &mut [Diagnostic]) {
    for d in diagnostics {
        if let Some(path) = m.written_at(&d.path) {
            d.path = path;
        }
    }
}

struct Checker {
    file: String,
    errors: Vec<Diagnostic>,
}

impl Checker {
    /// Display follows definition ownership (entity-pages.md §8.2): an extension's card names only
    /// its own fields, and the viewing portal's focus is not a namespace it hides.
    fn federated_display(&mut self, m: &Manifest) {
        for (ei, e) in m.kind_extensions.iter().enumerate() {
            let Some(display) = &e.display else { continue };
            for (fi, fact) in display.facts.iter().enumerate() {
                if !e.fields.contains_key(fact.field()) {
                    let own: Vec<&str> = e.fields.keys().map(String::as_str).collect();
                    self.push(
                        "xref.display",
                        format!("/kindExtensions/{ei}/display/facts/{fi}"),
                        format!(
                            "extension {} on {}: a namespace's display names only its own fields ({}), without the namespace; {} is not one",
                            e.namespace,
                            e.kind,
                            own.join(", "),
                            fact.field()
                        ),
                    );
                }
            }
        }
        let Some(display) = &m.display else { return };
        let hidden = display
            .namespaces
            .as_ref()
            .map(|n| n.hide.as_slice())
            .unwrap_or_default();
        if let Some(focus) = display.focus.as_ref().filter(|f| hidden.contains(f)) {
            self.push(
                "xref.display",
                "/display/focus".to_owned(),
                format!("display: the focus namespace {focus} is also hidden; remove it from namespaces.hide"),
            );
        }
    }

    /// `portal.identity` names a provider this manifest can run, with options that provider takes,
    /// and each publisher pin that requires evidence names one that can verify it.
    fn identity(&mut self, m: &Manifest) {
        const BUILT_IN: [&str; 3] = ["github", "gitlab", "declared"];
        let commands = m
            .federation
            .as_ref()
            .map(|f| f.identity_providers.clone())
            .unwrap_or_default();
        if let Some(identity) = &m.portal.identity {
            let p = identity.provider.as_str();
            if !BUILT_IN.contains(&p) && !commands.contains_key(p) {
                self.push(
                    "xref.identity",
                    "/portal/identity/provider".into(),
                    format!(
                        "unknown identity provider {p}: use github, gitlab, declared, or declare \
                         it in federation.identityProviders"
                    ),
                );
            }
            let options: [(&str, bool, &[&str]); 4] = [
                ("id", identity.id.is_some(), &["declared"]),
                (
                    "audience",
                    identity.audience.is_some(),
                    &["github", "gitlab"],
                ),
                ("issuer", identity.issuer.is_some(), &["github", "gitlab"]),
                ("token", identity.token.is_some(), &["gitlab"]),
            ];
            for (option, set, takes) in options {
                if set && !takes.contains(&p) {
                    self.push(
                        "identity.option",
                        format!("/portal/identity/{option}"),
                        format!("the {p} identity provider takes no {option}"),
                    );
                }
            }
            if p == "declared" && identity.id.is_none() {
                self.push(
                    "identity.option",
                    "/portal/identity/id".into(),
                    "a declared identity needs id: declared:<authority>/<subject>".into(),
                );
            }
        }
        let Some(federation) = &m.federation else {
            return;
        };
        self.identity_env(federation);
        self.publisher_pins(federation);
    }

    /// Each publisher pin's `verifier` is a declared provider, and a pin that requires evidence
    /// has one that can verify it.
    fn publisher_pins(&mut self, federation: &crate::manifest::Federation) {
        let commands = &federation.identity_providers;
        for (key, source) in &federation.report_sources {
            let Some(pin) = &source.publisher else {
                continue;
            };
            let at = |field: &str| {
                format!(
                    "/federation/reportSources/{}/publisher/{field}",
                    key.replace('/', "~1")
                )
            };
            let provider = pin.id.split(':').next().unwrap_or_default();
            if let Some(verifier) = pin
                .verifier
                .as_deref()
                .filter(|v| !commands.contains_key(*v))
            {
                self.push(
                    "xref.identity",
                    at("verifier"),
                    format!(
                        "verifier {verifier} is not a provider in federation.identityProviders"
                    ),
                );
            } else if pin.evidence.as_deref() == Some("required")
                && !commands.contains_key(pin.verifier_name())
            {
                self.push(
                    "identity.evidence",
                    at("evidence"),
                    format!(
                        "no provider here verifies evidence for {provider} identities: built-in \
                         providers carry none, so declare one in federation.identityProviders \
                         and name it as this pin's verifier"
                    ),
                );
            }
        }
    }

    fn federated_standards(&mut self, m: &Manifest, federation: &crate::manifest::Federation) {
        let mut cards = BTreeSet::new();
        let mut authorities = BTreeSet::new();
        let mut adopters = BTreeSet::new();
        for (key, standard) in &federation.standards {
            let path = format!("/federation/standards/{key}");
            for kind in &standard.kinds {
                if !m.kinds.iter().any(|item| &item.name == kind) {
                    self.push(
                        "xref.kind",
                        format!("{path}/kinds"),
                        format!("unknown kind {kind}"),
                    );
                }
            }
            for card in &standard.scorecards {
                if !m.scorecards.iter().any(|item| &item.name == card) {
                    self.push(
                        "xref.scorecard",
                        format!("{path}/scorecards"),
                        format!("unknown scorecard {card}"),
                    );
                } else if !cards.insert(card) {
                    self.push(
                        "duplicate",
                        format!("{path}/scorecards"),
                        format!("{card} already belongs to a shared standard"),
                    );
                }
            }
            authorities.extend(standard.authority.iter());
            adopters.extend(standard.adopters.iter());
            for source in standard.authority.iter().chain(&standard.adopters) {
                if !federation.report_sources.contains_key(source) {
                    self.push(
                        "xref.source",
                        path.clone(),
                        format!("unknown report source {source}"),
                    );
                }
            }
            if standard
                .authority
                .as_ref()
                .and_then(|source| federation.report_sources.get(source))
                .is_some_and(|source| source.max_staleness.is_none())
            {
                self.push(
                    "source.freshness",
                    format!("{path}/authority"),
                    "the authority report source requires maxStaleness".to_owned(),
                );
            }
        }
        for source in authorities.intersection(&adopters) {
            self.push(
                "source.role",
                "/federation/standards".into(),
                format!("{source} is both an authority and an adopter"),
            );
        }
    }

    /// A provider's verify reads publications a child wrote; like a command source, it is never
    /// handed the server's own credentials (threat model F3).
    fn identity_env(&mut self, federation: &crate::manifest::Federation) {
        for (name, provider) in &federation.identity_providers {
            for (i, var) in provider.env.iter().enumerate() {
                if crate::sources::servers_own(var) {
                    self.push(
                        "identity.env",
                        format!("/federation/identityProviders/{name}/env/{i}"),
                        format!(
                            "{var} is one of the server's own credentials and settings; an \
                             identity provider may not be handed it. Give the command a variable \
                             of its own"
                        ),
                    );
                }
            }
        }
    }

    fn report_federation(&mut self, m: &Manifest) {
        let Some(federation) = &m.federation else {
            return;
        };
        self.components(federation);
        for (key, source) in &federation.report_sources {
            for (code, path, message) in crate::sources::check(key, source) {
                self.push(code, path, message);
            }
        }
        self.federated_standards(m, federation);
        let mut from = BTreeSet::new();
        let mut to = BTreeSet::new();
        for (index, alias) in federation.catalog_aliases.iter().enumerate() {
            let path = format!("/federation/catalogAliases/{index}");
            if !m.kinds.iter().any(|kind| kind.name == alias.kind) {
                self.push(
                    "xref.kind",
                    format!("{path}/kind"),
                    format!("unknown parent kind {}", alias.kind),
                );
            }
            if !from.insert((&alias.source, &alias.from)) {
                self.push(
                    "duplicate",
                    format!("{path}/from"),
                    "a source entity can have only one catalog alias".into(),
                );
            }
            if !to.insert((&alias.source, &alias.to)) {
                self.push(
                    "duplicate",
                    format!("{path}/to"),
                    "a source can contribute only one observation per parent entity".into(),
                );
            }
        }
    }

    fn components(&mut self, federation: &crate::manifest::Federation) {
        for (key, component) in &federation.components {
            let location = format!("/federation/components/{key}");
            if federation.report_sources.contains_key(key)
                || federation.children.iter().any(|child| {
                    child
                        .key
                        .clone()
                        .unwrap_or_else(|| crate::federation::default_key(&child.git))
                        == *key
                })
            {
                self.push(
                    "federation",
                    location.clone(),
                    "component key also names a publication or Git child".into(),
                );
            }
            for path in [
                Some(component.directory.as_str()),
                component.portal.as_deref(),
            ]
            .into_iter()
            .flatten()
            {
                if !std::path::Path::new(path).components().all(|part| {
                    matches!(
                        part,
                        std::path::Component::Normal(_) | std::path::Component::CurDir
                    )
                }) {
                    self.push(
                        "federation",
                        location.clone(),
                        format!(
                            "component path {path:?} must be relative and cannot traverse a parent"
                        ),
                    );
                }
            }
        }
    }

    /// Rubrics: the kind exists, it has the subject field, and criterion names are unique.
    /// Each kind group names known kinds, and no kind is in two groups.
    fn kind_groups(&mut self, m: &Manifest, kinds: &BTreeMap<&str, usize>) {
        self.duplicates(
            "kind group",
            "/kindGroups",
            m.kind_groups.iter().map(|g| g.name.as_str()),
        );
        let mut owner: BTreeMap<&str, &str> = BTreeMap::new();
        for (gi, g) in m.kind_groups.iter().enumerate() {
            for (ki, k) in g.kinds.iter().enumerate() {
                let at = format!("/kindGroups/{gi}/kinds/{ki}");
                if !kinds.contains_key(k.as_str()) {
                    self.push(
                        "xref.kind",
                        at.clone(),
                        format!("kind group {}: unknown kind {k}", g.name),
                    );
                }
                if let Some(first) = owner.insert(k, &g.name) {
                    self.push(
                        "xref.kind-group",
                        at,
                        format!("kind {k} is in kind groups {first} and {}", g.name),
                    );
                }
            }
        }
    }

    /// A kind's page keys name a template that ships, its sections, and the kind's relations.
    fn page_keys(&mut self, m: &Manifest, ki: usize, k: &crate::manifest::Kind) {
        let Some(d) = &k.display else { return };
        let at = |key: &str| format!("/kinds/{ki}/display/{key}");
        let templates = crate::page::templates();
        let name = d
            .template
            .as_deref()
            .unwrap_or(crate::page::default_template(k));
        let Some(spec) = templates.get(name) else {
            let known: Vec<&str> = templates.keys().map(String::as_str).collect();
            self.push(
                "xref.display",
                at("template"),
                format!(
                    "kind {}: no page template {name} (templates: {})",
                    k.name,
                    known.join(", ")
                ),
            );
            return;
        };
        let mut sections = crate::page::section_ids(spec);
        if let Some(about) = &d.about {
            self.about_expressions(ki, k, about);
        }
        if let Some(page) = &d.page {
            self.page_spec(m, ki, k, page);
            // A tier 2 page adds and removes sections that `questions` and `hide` may name.
            let patched = crate::page::resolve(k);
            sections = crate::page::section_ids(&patched.page);
            sections.extend(patched.hidden.into_iter().map(|(id, _)| id));
        }
        let keyed = d
            .questions
            .keys()
            .map(|id| (format!("questions/{id}"), id))
            .chain(
                d.hide
                    .iter()
                    .enumerate()
                    .map(|(i, id)| (format!("hide/{i}"), id)),
            );
        for (key, id) in keyed {
            if !sections.contains(id) {
                self.push(
                    "xref.display",
                    at(&key),
                    format!(
                        "kind {}: template {name} has no section {id} (sections: {})",
                        k.name,
                        sections.join(", ")
                    ),
                );
            }
        }
        self.relation_labels(m, ki, k);
        for (i, through) in d.through.iter().enumerate() {
            self.steps(m, ki, &at(&format!("through/{i}/path")), &through.path);
        }
    }

    /// Each relation label names a relation the kind has, or (`^name`) one another kind points at it
    /// with, a relation or a `ref` field to it, which links the two the same way.
    fn relation_labels(&mut self, m: &Manifest, ki: usize, k: &crate::manifest::Kind) {
        let Some(d) = &k.display else { return };
        let at = |key: &str| format!("/kinds/{ki}/display/{key}");
        for key in d.relations.keys() {
            let known = match key.strip_prefix('^') {
                Some(r) => m.kinds.iter().any(|o| {
                    if let Some(relation) = o.relations.get(r) {
                        relation.to.contains(&k.name)
                    } else {
                        o.fields.get(r).is_some_and(|field| {
                            field.ty == "ref" && field.to.as_deref() == Some(&k.name)
                        })
                    }
                }),
                None => k.relations.contains_key(key),
            };
            if !known {
                let side = if key.starts_with('^') {
                    "no kind relates to it as"
                } else {
                    "it has no relation"
                };
                self.push(
                    "xref.display",
                    at(&format!("relations/{key}")),
                    format!(
                        "kind {}: display labels {key}, but {side} {}",
                        k.name,
                        key.trim_start_matches('^')
                    ),
                );
            }
        }
    }

    /// A kind's tier 2 `page`: the page-spec shape, a template that ships, sections that exist,
    /// blocks that exist, and display expressions that parse and read the kind's own fields.
    fn page_spec(&mut self, m: &Manifest, ki: usize, k: &crate::manifest::Kind, page: &Value) {
        let at = format!("/kinds/{ki}/display/page");
        let count = |page: &Value| page["sections"].as_array().map_or(0, Vec::len);
        let own = m.display.as_ref().and_then(|d| d.pages.get(&k.name));
        // The portal's own sections stand last (`page::arrange`), and it wrote them elsewhere.
        let theirs = count(page).saturating_sub(own.map_or(0, count));
        let errors = schema::errors(schema::page_spec(), page);
        if !errors.is_empty() {
            for (path, message) in errors {
                self.push("schema", format!("{at}{path}"), message);
            }
            return;
        }
        let templates = crate::page::templates();
        if let Some(name) = page["extends"].as_str()
            && !templates.contains_key(name)
        {
            self.push(
                "xref.display",
                format!("{at}/extends"),
                format!("kind {}: page extends no template {name}", k.name),
            );
        }
        let template = page["extends"]
            .as_str()
            .or(k.display.as_ref().and_then(|d| d.template.as_deref()))
            .unwrap_or(crate::page::default_template(k));
        let mut ids = templates
            .get(template)
            .map(crate::page::section_ids)
            .unwrap_or_default();
        for (si, s) in page["sections"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let here = match si.checked_sub(theirs) {
                Some(si) => format!("/display/pages/{}/sections/{si}", k.name),
                None => format!("{at}/sections/{si}"),
            };
            if self.page_section(k, template, &mut ids, &here, s) {
                self.page_blocks(k, &here, s);
            }
        }
    }

    /// One section entry against the sections placed so far: `after` and `remove` name one, and a
    /// new section brings blocks. Returns whether the entry keeps the section, so its blocks count.
    fn page_section(
        &mut self,
        k: &crate::manifest::Kind,
        template: &str,
        ids: &mut Vec<String>,
        here: &str,
        s: &Value,
    ) -> bool {
        let id = s["id"].as_str().unwrap_or_default();
        let known = ids.iter().any(|i| i == id);
        if let Some(after) = s["after"].as_str()
            && !ids.iter().any(|i| i == after)
        {
            self.push(
                "xref.display",
                format!("{here}/after"),
                format!("kind {}: no section {after} to place {id} after", k.name),
            );
        }
        if s["remove"] == true {
            if !known {
                self.push(
                    "xref.display",
                    format!("{here}/remove"),
                    format!(
                        "kind {}: removes section {id}, which {template} does not have",
                        k.name
                    ),
                );
            }
            ids.retain(|i| i != id);
            return false;
        }
        if !known {
            ids.push(id.to_owned());
            if s["blocks"].as_array().is_none_or(Vec::is_empty) {
                self.push(
                    "xref.display",
                    here.to_owned(),
                    format!("kind {}: new section {id} has no blocks", k.name),
                );
            }
        }
        true
    }

    /// A section's blocks: each one ships or is an extension's, and its expressions type-check.
    fn page_blocks(&mut self, k: &crate::manifest::Kind, section: &str, s: &Value) {
        for (bi, b) in s["blocks"].as_array().into_iter().flatten().enumerate() {
            let Some((name, params)) = b.as_object().and_then(|b| b.iter().next()) else {
                continue;
            };
            let here = format!("{section}/blocks/{bi}/{name}");
            if !name.contains('/') && !crate::page::BLOCKS.contains(&name.as_str()) {
                self.push(
                    "xref.display",
                    here,
                    format!(
                        "kind {}: no block {name} (blocks: {}; an extension block's name has a /)",
                        k.name,
                        crate::page::BLOCKS.join(", ")
                    ),
                );
                continue;
            }
            self.block_shape(k, &here, name, params);
            for (key, expr) in crate::page::expressions(name, params) {
                let ptr = format!("{here}/{}", key.trim_start_matches('/'));
                // `row` is bound only while a table reads each of its rows.
                let per_row = name == "table"
                    && (key == "filter" || key == "sort" || key.starts_with("columns/"));
                let site = if per_row {
                    Site::DisplayRow
                } else {
                    Site::Display
                };
                self.display_expression(k, ptr, &expr, site);
            }
        }
    }

    /// `about` becomes the about block's parameters, so `${…}` in its text and link is evaluated
    /// like any page expression.
    fn about_expressions(
        &mut self,
        ki: usize,
        k: &crate::manifest::Kind,
        about: &crate::manifest::DisplayAbout,
    ) {
        for (key, value) in [("text", &about.text), ("link", &about.link)] {
            for e in crate::page::split(value.as_deref().unwrap_or_default())
                .into_iter()
                .filter_map(Result::err)
            {
                let at = format!("/kinds/{ki}/display/about/{key}");
                self.display_expression(k, at, e, Site::Display);
            }
        }
    }

    /// One display expression: it parses, reads only the site's variables, and reads only fields the
    /// kind declares.
    fn display_expression(
        &mut self,
        k: &crate::manifest::Kind,
        ptr: String,
        expr: &str,
        site: Site,
    ) {
        self.cel_one(ptr.clone(), expr, site);
        if let Ok(analysis) = seikika_expr::analysis::analyse(expr) {
            for message in undeclared_reads(k, &analysis) {
                self.push("cel.field", ptr.clone(), message);
            }
        }
    }

    /// The parameters the evaluator needs: `when` is an expression string, a `table` has `rows`
    /// and labelled `columns` with values and a `limit` from 1 to 50, and a `note` has `text`.
    fn block_shape(&mut self, k: &crate::manifest::Kind, here: &str, name: &str, params: &Value) {
        let mut wrong = |key: &str, message: &str| {
            self.push(
                "xref.display",
                format!("{here}/{key}").trim_end_matches('/').to_owned(),
                format!("kind {}: block {name}: {message}", k.name),
            );
        };
        if params.get("when").is_some_and(|w| !w.is_string()) {
            wrong(
                "when",
                "`when` is a CEL expression in a string, such as \"entity.x > 0\"",
            );
        }
        match name {
            "note" if !params["text"].is_string() => wrong("text", "`text` is required"),
            "table" => {
                if !params["rows"].is_string() {
                    wrong("rows", "`rows` is required: an expression for a list");
                }
                let columns = params["columns"].as_array().filter(|c| !c.is_empty());
                if columns.is_none() {
                    wrong("columns", "`columns` needs at least one column");
                }
                for (ci, c) in columns.into_iter().flatten().enumerate() {
                    if !c["label"].is_string() || !c["value"].is_string() {
                        wrong(
                            &format!("columns/{ci}"),
                            "each column needs a `label` and a `value`",
                        );
                    }
                }
                if params
                    .get("limit")
                    .is_some_and(|l| !l.as_u64().is_some_and(|n| (1..=50).contains(&n)))
                {
                    wrong("limit", "`limit` is a whole number from 1 to 50");
                }
            }
            _ => {}
        }
    }

    /// A kind's display names its own fields, each fact once, and a text field as its summary.
    fn display(&mut self, ki: usize, k: &crate::manifest::Kind) {
        let Some(d) = &k.display else { return };
        let named = d
            .summary
            .iter()
            .map(|f| ("summary".to_string(), f.as_str()))
            .chain(
                d.group_by
                    .iter()
                    .map(|f| ("groupBy".to_string(), f.as_str())),
            )
            .chain(
                d.sort_by
                    .iter()
                    .map(|f| ("sortBy".to_string(), f.strip_prefix('-').unwrap_or(f))),
            )
            .chain(
                d.facts
                    .iter()
                    .enumerate()
                    .map(|(i, f)| (format!("facts/{i}"), f.field())),
            );
        for (at, field) in named {
            if !k.fields.contains_key(field) {
                self.push(
                    "xref.display",
                    format!("/kinds/{ki}/display/{at}"),
                    format!("kind {}: display names undeclared field {field}", k.name),
                );
            }
        }
        if let Some(f) = d.summary.as_deref().and_then(|s| k.fields.get(s))
            && f.ty != "string"
            && f.ty != "enum"
        {
            self.push(
                "xref.display",
                format!("/kinds/{ki}/display/summary"),
                format!(
                    "kind {}: display summary {} is a {}, not text",
                    k.name,
                    d.summary.as_deref().unwrap_or_default(),
                    f.ty
                ),
            );
        }
        let mut seen = std::collections::BTreeSet::new();
        for (i, f) in d.facts.iter().enumerate() {
            if !seen.insert(f.field()) {
                self.push(
                    "xref.display",
                    format!("/kinds/{ki}/display/facts/{i}"),
                    format!("kind {}: display lists {} twice", k.name, f.field()),
                );
            }
            // An object has no single value to show on a card or sort in a column.
            if k.fields.get(f.field()).is_some_and(|d| d.ty == "object") {
                self.push(
                    "xref.display",
                    format!("/kinds/{ki}/display/facts/{i}"),
                    format!(
                        "kind {}: display fact {} is an object, which has no value to show",
                        k.name,
                        f.field()
                    ),
                );
            }
        }
    }

    fn rubrics(&mut self, m: &Manifest, kinds: &BTreeMap<&str, usize>) {
        for name in m.portal.assessment_directories.keys() {
            if !m.rubrics.iter().any(|r| r.name == *name) {
                self.push(
                    "xref.rubric",
                    format!("/portal/assessmentDirectories/{name}"),
                    format!("assessment directory references unknown rubric {name}"),
                );
            }
        }
        for (ri, r) in m.rubrics.iter().enumerate() {
            let Some(k) = kinds.get(r.kind.as_str()).map(|&i| &m.kinds[i]) else {
                self.push(
                    "xref.kind",
                    format!("/rubrics/{ri}/kind"),
                    format!("rubric {}: unknown kind {}", r.name, r.kind),
                );
                continue;
            };
            if let Some(field) = &r.scope_field
                && !k.fields.get(field).is_some_and(|f| f.ty == "boolean")
            {
                self.push(
                    "xref.field",
                    format!("/rubrics/{ri}/scopeField"),
                    format!(
                        "rubric {} needs a boolean scope field {field} on {}",
                        r.name, k.name
                    ),
                );
            }
            if !k.fields.contains_key(r.subject()) {
                self.push(
                    "xref.field",
                    format!("/rubrics/{ri}/subject"),
                    format!(
                        "rubric {}: {} has no field {} to version assessments by",
                        r.name,
                        r.kind,
                        r.subject()
                    ),
                );
            }
            let mut seen = BTreeSet::new();
            for (ci, c) in r.criteria.iter().enumerate() {
                for field in &c.evidence_fields {
                    if !k.fields.contains_key(field) {
                        self.push(
                            "xref.field",
                            format!("/rubrics/{ri}/criteria/{ci}/evidenceFields"),
                            format!(
                                "criterion {} references unknown evidence field {field} on {}",
                                c.name, k.name
                            ),
                        );
                    }
                }
                if !seen.insert(c.name.as_str()) {
                    self.push(
                        "rubric.duplicate",
                        format!("/rubrics/{ri}/criteria/{ci}/name"),
                        format!("rubric {}: criterion {} is repeated", r.name, c.name),
                    );
                }
            }
            self.rubric_revisions(ri, r);
        }
    }

    /// A rubric versions its criteria one by one only when every criterion has a revision, and
    /// each earlier name answers one criterion (D01M92BWVFY8EDK7BBMXPY80K1G).
    fn rubric_revisions(&mut self, ri: usize, r: &crate::manifest::Rubric) {
        let with = r.criteria.iter().filter(|c| c.revision.is_some()).count();
        if with != 0 && with != r.criteria.len() {
            self.push(
                "rubric.revision",
                format!("/rubrics/{ri}/criteria"),
                format!(
                    "rubric {}: {with} of {} criteria have a revision; give every criterion one, \
                     or none",
                    r.name,
                    r.criteria.len()
                ),
            );
        }
        let names: BTreeSet<&str> = r.criteria.iter().map(|c| c.name.as_str()).collect();
        let mut replaced = BTreeSet::new();
        for (ci, c) in r.criteria.iter().enumerate() {
            for old in &c.replaces {
                let problem = if names.contains(old.as_str()) {
                    Some(format!("{old} is still a criterion"))
                } else if !replaced.insert(old.as_str()) {
                    Some(format!("{old} is replaced by more than one criterion"))
                } else {
                    None
                };
                if let Some(problem) = problem {
                    self.push(
                        "rubric.replaces",
                        format!("/rubrics/{ri}/criteria/{ci}/replaces"),
                        format!(
                            "rubric {}: criterion {} replaces {old}, but {problem}",
                            r.name, c.name
                        ),
                    );
                }
            }
        }
    }

    /// A mitigated waiver names the rules that meet its intent, each on a declared scorecard; a
    /// plain waiver names none (D01M8Z2FXGPT86NTKBEAVKGYMW1).
    fn waiver_mitigations(
        &mut self,
        wi: usize,
        w: &crate::manifest::Waiver,
        scorecards: &BTreeMap<&str, &crate::manifest::Scorecard>,
    ) {
        let mitigated = w.category.as_deref() == Some("mitigated");
        if mitigated == w.mitigations.is_empty() {
            self.push(
                "waiver.mitigations",
                format!("/waivers/{wi}/mitigations"),
                if mitigated {
                    "waiver: a mitigated waiver names the rules that meet its intent".into()
                } else {
                    "waiver: mitigations need category: mitigated".into()
                },
            );
        }
        for (mi, m) in w.mitigations.iter().enumerate() {
            let known = m.split_once('/').is_some_and(|(card, rule)| {
                scorecards
                    .get(card)
                    .is_some_and(|sc| sc.rules.iter().any(|r| r.name == rule))
            });
            if !known {
                self.push(
                    "xref.rule",
                    format!("/waivers/{wi}/mitigations/{mi}"),
                    format!("waiver: mitigation {m} is not a scorecard/rule in the manifest"),
                );
            }
        }
    }

    fn push(&mut self, code: &'static str, path: String, message: String) {
        self.errors.push(Diagnostic {
            code,
            file: self.file.clone(),
            path,
            message,
        });
    }

    /// Every part that `authz.readers` opens exists, and is one that its facet restricts: naming
    /// readers for an open field would look like a restriction and be none.
    fn readers(&mut self, m: &Manifest) {
        let grants = m.authz.iter().flat_map(|a| &a.readers).enumerate();
        for (gi, grant) in grants {
            for (kind, fields) in &grant.fields {
                let path = format!("/authz/readers/{gi}/fields/{kind}");
                let Some(definition) = m.kinds.iter().find(|k| &k.name == kind) else {
                    self.push(
                        "xref.kind",
                        path,
                        format!("authz readers: unknown kind {kind}"),
                    );
                    continue;
                };
                for (i, name) in fields.iter().enumerate() {
                    let why = match definition.fields.get(name).map(|f| f.facet.as_deref()) {
                        None => format!("authz readers: {kind} has no field {name}"),
                        Some(None | Some("public")) => format!(
                            "authz readers: everyone who may view a {kind} reads its {name}; give the field a facet to restrict it"
                        ),
                        Some(_) => continue,
                    };
                    self.push("authz.readers", format!("{path}/{i}"), why);
                }
            }
            for (name, parts) in &grant.scorecards {
                let path = format!("/authz/readers/{gi}/scorecards/{name}");
                let Some(card) = m.scorecards.iter().find(|c| &c.name == name) else {
                    self.push(
                        "xref.scorecard",
                        path,
                        format!("authz readers: unknown scorecard {name}"),
                    );
                    continue;
                };
                for (i, part) in parts.iter().enumerate() {
                    if card.facet(part) == "public" {
                        self.push(
                            "authz.readers",
                            format!("{path}/{i}"),
                            format!("authz readers: everyone who may view the entity reads the {part} of {name}; give it a facet to restrict it"),
                        );
                    }
                }
                let summary = "summary".to_owned();
                if parts.iter().any(|p| p == "details")
                    && !parts.contains(&summary)
                    && card.facet("summary") != "public"
                {
                    self.push(
                        "authz.readers",
                        path,
                        format!("authz readers: the details of {name} give its level away, and its summary is restricted; name summary too"),
                    );
                }
            }
        }
    }

    /// Each step of a path names a relation of a kind that the steps before it reach.
    fn steps(&mut self, m: &Manifest, start: usize, at: &str, steps: &[String]) {
        let mut reachable = BTreeSet::from([m.kinds[start].name.as_str()]);
        for (i, step) in steps.iter().enumerate() {
            let next = m.relation_step(&reachable, step);
            if next.is_empty() {
                self.push(
                    "xref.traverse",
                    format!("{at}/{i}"),
                    format!("no relation {step} from {reachable:?}"),
                );
                break;
            }
            reachable = next;
        }
    }

    fn cross_references(&mut self, m: &Manifest) {
        let connectors: BTreeMap<&str, BTreeSet<&str>> = m
            .connectors
            .iter()
            .map(|c| {
                (
                    c.name.as_str(),
                    c.records.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        for (i, k) in m.kinds.iter().enumerate() {
            // The first definition wins, except that the core's declaration of a reserved kind
            // wins over a portal's redeclaration; duplicates are reported.
            if k.reserved {
                kinds.insert(k.name.as_str(), i);
            } else {
                kinds.entry(k.name.as_str()).or_insert(i);
            }
        }
        let declared =
            |conn: &str, rec: &str| connectors.get(conn).is_some_and(|r| r.contains(rec));
        let scopes = |conn: &str, rec: &str| -> Vec<&str> {
            m.connectors
                .iter()
                .find(|c| c.name == conn)
                .and_then(|c| c.refresh.get(rec))
                .map(|s| s.iter().map(String::as_str).collect())
                .unwrap_or_default()
        };

        self.duplicates(
            "connector",
            "/connectors",
            m.connectors.iter().map(|c| c.name.as_str()),
        );
        self.traits(m, &kinds);
        self.kind_collisions(m);
        self.scorecard_collisions(m);
        self.duplicates("track", "/tracks", m.tracks.iter().map(|t| t.name.as_str()));
        self.duplicates(
            "campaign",
            "/campaigns",
            m.campaigns.iter().map(|c| c.name.as_str()),
        );
        self.duplicates(
            "action",
            "/actions",
            m.actions.iter().map(|a| a.name.as_str()),
        );
        self.duplicates(
            "surface",
            "/surfaces",
            m.surfaces.iter().map(|s| s.name.as_str()),
        );
        self.duplicates(
            "webhook",
            "/notifications/webhooks",
            m.notifications
                .iter()
                .flat_map(|n| &n.webhooks)
                .map(|w| w.name.as_str()),
        );

        for (ci, c) in m.connectors.iter().enumerate() {
            for rec in c.refresh.keys().chain(c.freshness.keys()) {
                if !c.records.contains(rec) {
                    self.push(
                        "xref.connector-record",
                        format!("/connectors/{ci}"),
                        format!(
                            "connector {}: refresh or freshness names undeclared record kind {rec}",
                            c.name
                        ),
                    );
                }
            }
        }

        self.document_sources(m);
        self.workload_sources(m);
        for (ki, k) in m.kinds.iter().enumerate() {
            let mut provided: BTreeSet<String> = BTreeSet::from(["native".to_string()]);
            for (i, r) in k.map.iter().enumerate() {
                let (ri, repeat) = m.map_rule_at(ki, i);
                let (conn, rec) = r.from_parts();
                if conn == crate::entries::ANY {
                    // Expansion leaves a wildcard rule only when no entry declares its records.
                    self.push(
                        "xref.map-from",
                        format!("/kinds/{ki}/map/{ri}/from"),
                        format!(
                            "kind {}: map from {} matches no connector: declare at least one \
                             connector entry whose records list {rec}",
                            k.name, r.from
                        ),
                    );
                } else if !declared(conn, rec) {
                    self.push(
                        "xref.map-from",
                        format!("/kinds/{ki}/map/{ri}/from"),
                        format!(
                            "kind {}: map from {} names a connector/record that {} does not \
                             declare; a fragment valid in one portal needs the connector \
                             declared in each portal that includes it",
                            k.name, r.from, self.file
                        ),
                    );
                }
                if conn != crate::entries::ANY
                    && r.source.as_deref() == Some(crate::entries::ANY_SOURCE)
                {
                    self.push(
                        "xref.map-source",
                        format!("/kinds/{ki}/map/{ri}/source"),
                        format!(
                            "kind {}: map from {} has source connector:*, which only a rule over \
                             every entry (from: '*/{rec}') can have; name one source or leave it out",
                            k.name, r.from
                        ),
                    );
                }
                provided.insert(r.source_label());
                if repeat {
                    continue; // the same rule as written, already checked
                }
                for rel in r.relations.keys() {
                    if !k.relations.contains_key(rel) {
                        self.push(
                            "xref.relation",
                            format!("/kinds/{ki}/map/{ri}/relations/{rel}"),
                            format!("kind {}: map rule sets undeclared relation {rel}", k.name),
                        );
                    }
                }
            }
            let lists = std::iter::once(("default", &k.sources.default))
                .chain(k.sources.fields.iter().map(|(f, l)| (f.as_str(), l)));
            for (field, list) in lists {
                if field != "default" && !k.fields.contains_key(field) {
                    self.push(
                        "xref.sources-field",
                        format!("/kinds/{ki}/sources/fields/{field}"),
                        format!("kind {}: sources for undeclared field {field}", k.name),
                    );
                }
                // An extension's own sources were checked where they are written, as it was folded.
                if k.fields.get(field).is_some_and(|f| f.namespace.is_some()) {
                    continue;
                }
                for s in list {
                    if !provided.contains(s) {
                        let at = if field == "default" {
                            "default".to_string()
                        } else {
                            format!("fields/{field}")
                        };
                        self.push(
                            "xref.source-provided",
                            format!("/kinds/{ki}/sources/{at}"),
                            format!(
                                "kind {}: source {s} for {field} is provided by no map rule",
                                k.name
                            ),
                        );
                    }
                }
            }
            for s in &k.identity_from {
                if !provided.contains(s) {
                    self.push(
                        "xref.source-provided",
                        format!("/kinds/{ki}/identityFrom"),
                        format!(
                            "kind {}: identity source {s} is provided by no map rule",
                            k.name
                        ),
                    );
                }
            }
            for (rel, r) in &k.relations {
                for target in r.to.iter().filter(|target| !kinds.contains_key(target)) {
                    self.push(
                        "xref.kind",
                        format!("/kinds/{ki}/relations/{rel}"),
                        format!(
                            "kind {}: relation {rel} targets unknown kind {}",
                            k.name, target
                        ),
                    );
                }
            }
            for (fname, f) in &k.fields {
                if !f.traverse.is_empty() {
                    self.steps(
                        m,
                        ki,
                        &format!("/kinds/{ki}/fields/{fname}/traverse"),
                        &f.traverse,
                    );
                }
                if let Some(to) = &f.to
                    && !kinds.contains_key(to.as_str())
                {
                    self.push(
                        "xref.kind",
                        format!("/kinds/{ki}/fields/{fname}"),
                        format!(
                            "kind {}: field {fname} references unknown kind {to}",
                            k.name
                        ),
                    );
                }
                if let Some(a) = &f.authority {
                    for (role, target) in [("claim", &a.claim), ("rules", &a.rules)] {
                        if !k.fields.contains_key(target) {
                            self.push(
                                "xref.authority",
                                format!("/kinds/{ki}/fields/{fname}/authority/{role}"),
                                format!(
                                    "kind {}: authority {role} names undeclared field {target}",
                                    k.name
                                ),
                            );
                        }
                    }
                }
            }
            self.display(ki, k);
            self.page_keys(m, ki, k);
        }

        self.rubrics(m, &kinds);
        self.kind_groups(m, &kinds);
        self.collections(m, &kinds);
        self.panels(m, &kinds);
        let tracks: BTreeSet<&str> = m.tracks.iter().map(|t| t.name.as_str()).collect();
        let scorecards: BTreeMap<&str, &crate::manifest::Scorecard> =
            m.scorecards.iter().map(|s| (s.name.as_str(), s)).collect();
        for (si, s) in m.scorecards.iter().enumerate() {
            if let Some(guide) = &s.guidance {
                for (field, text) in [
                    ("description", &guide.description),
                    ("procedure", &guide.procedure),
                ] {
                    if text.trim().is_empty() {
                        self.push(
                            "guidance.empty",
                            format!("/scorecards/{si}/guidance/{field}"),
                            format!("{} guidance {field} is empty", s.name),
                        );
                    }
                }
                if let Some(rubric) = &guide.rubric
                    && s.target_trait.is_some()
                {
                    self.push("xref.guidance.rubric", format!("/scorecards/{si}/guidance/rubric"),
                        format!("{} targets a trait; rubric {rubric} is kind-specific. Attach rubric guidance to its concrete kind's scorecard", s.name));
                } else if let Some(rubric) = &guide.rubric
                    && !m
                        .rubrics
                        .iter()
                        .any(|r| &r.name == rubric && r.kind == s.kind)
                {
                    self.push(
                        "xref.guidance.rubric",
                        format!("/scorecards/{si}/guidance/rubric"),
                        format!("{} has no rubric {rubric} for {}", s.name, s.kind),
                    );
                }
            }
            if s.target_trait.is_none() && !kinds.contains_key(s.kind.as_str()) {
                self.push(
                    "xref.kind",
                    format!("/scorecards/{si}/kind"),
                    format!("scorecard {}: unknown kind {}", s.name, s.kind),
                );
            }
            if let Some(t) = &s.track
                && !tracks.contains(t.as_str())
            {
                self.push(
                    "xref.track",
                    format!("/scorecards/{si}/track"),
                    format!("scorecard {}: unknown track {t}", s.name),
                );
            }
            if let Some(floor) = s
                .ratchet
                .as_ref()
                .and_then(|r| r["newEntitiesAtLeast"].as_str())
                && floor != "none"
                && !s.levels.iter().any(|level| level == floor)
            {
                self.push(
                    "xref.level",
                    format!("/scorecards/{si}/ratchet/newEntitiesAtLeast"),
                    format!("scorecard {}: unknown new-entity floor {floor:?}; choose none or one of {}", s.name, s.levels.join(", ")),
                );
            }
            for (ri, r) in s.rules.iter().enumerate() {
                if !s.levels.contains(&r.level) {
                    self.push(
                        "xref.level",
                        format!("/scorecards/{si}/rules/{ri}/level"),
                        format!("scorecard {}: rule {} has unknown level", s.name, r.name),
                    );
                }
                if let Some(src) = &r.data_from
                    && !connectors.contains_key(src.as_str())
                {
                    self.push(
                        "xref.connector",
                        format!("/scorecards/{si}/rules/{ri}/dataFrom"),
                        format!(
                            "scorecard {}: rule {} reads unknown connector {src}",
                            s.name, r.name
                        ),
                    );
                }
            }
            if let Some(c) = &s.compare {
                let mut seen = BTreeSet::new();
                for (pi, id) in c.peers.iter().enumerate() {
                    if *id == c.subject || !seen.insert(id.as_str()) {
                        self.push(
                            "xref.compare",
                            format!("/scorecards/{si}/compare/peers/{pi}"),
                            format!("scorecard {}: compares {id} twice", s.name),
                        );
                    }
                }
            }
        }
        for (ci, c) in m.campaigns.iter().enumerate() {
            if let Some(t) = &c.track
                && !tracks.contains(t.as_str())
            {
                self.push(
                    "xref.track",
                    format!("/campaigns/{ci}/track"),
                    format!("campaign {}: unknown track {t}", c.name),
                );
            }
            for date in [&c.start, &c.end] {
                if let Some(d) = date
                    && !is_ymd(d)
                {
                    self.push(
                        "campaign.date",
                        format!("/campaigns/{ci}"),
                        format!("campaign {}: date {d} is not YYYY-MM-DD", c.name),
                    );
                }
            }
            if let (Some(start), Some(end)) = (&c.start, &c.end)
                && start > end
            {
                self.push(
                    "campaign.date",
                    format!("/campaigns/{ci}"),
                    format!("campaign {}: start {start} is after end {end}", c.name),
                );
            }
            if let Some(r) = &c.reminders {
                for (asked, needs, given) in [
                    (r.start, "start", &c.start),
                    (!r.days_before.is_empty(), "end", &c.end),
                ] {
                    if asked && given.is_none() {
                        self.push(
                            "campaign.date",
                            format!("/campaigns/{ci}/reminders"),
                            format!("campaign {}: these reminders need its `{needs}`", c.name),
                        );
                    }
                }
            }
            if c.includes.is_empty() {
                self.push(
                    "campaign.includes",
                    format!("/campaigns/{ci}/includes"),
                    format!("campaign {}: needs at least one include", c.name),
                );
            }
            self.duplicates(
                "milestone",
                &format!("/campaigns/{ci}/milestones"),
                c.milestones.iter().map(|m| m.name.as_str()),
            );
            for (ii, inc) in c.includes.iter().enumerate() {
                let Some(sc) = scorecards.get(inc.scorecard.as_str()) else {
                    self.push(
                        "xref.scorecard",
                        format!("/campaigns/{ci}/includes/{ii}/scorecard"),
                        format!("campaign {}: unknown scorecard {}", c.name, inc.scorecard),
                    );
                    continue;
                };
                if inc.at_least.is_none() && inc.rules.is_empty() {
                    self.push(
                        "campaign.include",
                        format!("/campaigns/{ci}/includes/{ii}"),
                        format!(
                            "campaign {}: include of {} needs atLeast and/or rules",
                            c.name, inc.scorecard
                        ),
                    );
                }
                if let Some(lvl) = &inc.at_least
                    && lvl != "none"
                    && !sc.levels.iter().any(|l| l == lvl)
                {
                    self.push(
                        "xref.level",
                        format!("/campaigns/{ci}/includes/{ii}/atLeast"),
                        format!(
                            "campaign {}: atLeast {lvl} is not a level of {}",
                            c.name, inc.scorecard
                        ),
                    );
                }
                for (ri, rule) in inc.rules.iter().enumerate() {
                    if !sc.rules.iter().any(|r| &r.name == rule) {
                        self.push(
                            "xref.rule",
                            format!("/campaigns/{ci}/includes/{ii}/rules/{ri}"),
                            format!(
                                "campaign {}: rule {rule} is not on scorecard {}",
                                c.name, inc.scorecard
                            ),
                        );
                    }
                }
            }
        }

        let mut seen_waiver = BTreeSet::new();
        for (wi, w) in m.waivers.iter().enumerate() {
            if !seen_waiver.insert((w.scorecard.as_str(), w.entity.as_str(), w.rule.as_str())) {
                self.push(
                    "waiver.duplicate",
                    format!("/waivers/{wi}"),
                    format!(
                        "waiver for {} {} {} is repeated",
                        w.scorecard, w.entity, w.rule
                    ),
                );
            }
            let Some(sc) = scorecards.get(w.scorecard.as_str()) else {
                self.push(
                    "xref.scorecard",
                    format!("/waivers/{wi}/scorecard"),
                    format!("waiver: unknown scorecard {}", w.scorecard),
                );
                continue;
            };
            if !sc.rules.iter().any(|r| r.name == w.rule) {
                self.push(
                    "xref.rule",
                    format!("/waivers/{wi}/rule"),
                    format!(
                        "waiver: rule {} is not on scorecard {}",
                        w.rule, w.scorecard
                    ),
                );
            }
            self.waiver_mitigations(wi, w, &scorecards);
        }

        if let Some(authz) = &m.authz {
            for (ti, t) in authz.tuples.iter().enumerate() {
                if let TupleDerivation::Kind { kind, .. } = t
                    && !kinds.contains_key(kind.as_str())
                {
                    self.push(
                        "xref.kind",
                        format!("/authz/tuples/{ti}/kind"),
                        format!("authz tuples: unknown kind {kind}"),
                    );
                }
            }
        }

        let bundles: BTreeSet<&str> =
            m.ui.iter()
                .flat_map(|u| u.bundles.iter().map(|b| b.name.as_str()))
                .collect();
        if let Some(ui) = &m.ui {
            self.duplicates(
                "UI bundle",
                "/ui/bundles",
                ui.bundles.iter().map(|b| b.name.as_str()),
            );
        }
        for (ai, a) in m.actions.iter().enumerate() {
            if !kinds.contains_key(a.kind.as_str()) {
                self.push(
                    "xref.kind",
                    format!("/actions/{ai}/kind"),
                    format!("action {}: unknown kind {}", a.name, a.kind),
                );
            }
            for (name, lk) in &a.context {
                if !kinds.contains_key(lk.kind.as_str()) {
                    self.push(
                        "xref.kind",
                        format!("/actions/{ai}/context/{name}/kind"),
                        format!("action {}: context {name} names unknown kind", a.name),
                    );
                }
            }
            if let Some(ui) = &a.ui
                && !bundles.contains(ui.bundle.as_str())
            {
                self.push(
                    "xref.ui-bundle",
                    format!("/actions/{ai}/ui/bundle"),
                    format!("action {}: unknown UI bundle", a.name),
                );
            }
            if let Some(expect) = &a.expect {
                for (ri, r) in expect.refresh.iter().enumerate() {
                    if !declared(&r.connector, &r.kind) {
                        self.push(
                            "xref.refresh",
                            format!("/actions/{ai}/expect/refresh/{ri}"),
                            format!(
                                "action {}: refresh names an undeclared connector/record",
                                a.name
                            ),
                        );
                        continue;
                    }
                    // A verification refresh the connector cannot serve fails every run.
                    let scopes = scopes(&r.connector, &r.kind);
                    for (scope, used) in [
                        ("external_ids", r.ids.is_some()),
                        ("selector", r.selector.is_some()),
                    ] {
                        if used && !scopes.contains(&scope) {
                            self.push(
                                "xref.refresh-scope",
                                format!("/actions/{ai}/expect/refresh/{ri}"),
                                format!(
                                    "action {}: connector {} does not declare refresh.{}: [{scope}]",
                                    a.name, r.connector, r.kind
                                ),
                            );
                        }
                    }
                }
            }
        }
    }

    /// Two scorecards with one name: name both owners, since a scorecard has one.
    fn scorecard_collisions(&mut self, m: &Manifest) {
        let mut cards: BTreeMap<&str, &str> = BTreeMap::new();
        for (i, s) in m.scorecards.iter().enumerate() {
            match cards.get(s.name.as_str()) {
                Some(prior) => self.push(
                    "xref.duplicate",
                    format!("/scorecards/{i}"),
                    format!(
                        "duplicate scorecard name {}: declared by {prior} and by {}. A scorecard \
                     has one owner; rename one, or include the owner's package instead of a copy",
                        s.name, s.owner
                    ),
                ),
                None => {
                    cards.insert(&s.name, &s.owner);
                }
            }
        }
    }

    /// Two kinds with one name: the same word claimed twice (docs/design/enterprise-federation.md
    /// §2). Name both owners and the two ways out, since only they can say which they meant.
    fn kind_collisions(&mut self, m: &Manifest) {
        self.reserved_bindings(m);
        let mut first: BTreeMap<&str, &crate::manifest::Kind> = BTreeMap::new();
        for (i, k) in m.kinds.iter().enumerate() {
            // Reserved kinds (D01M91JBYV2Z4TGTJ6YQ1XVXJ61): the core declares them at load, so a
            // portal's own entry with the name is a redeclaration, not a second owner.
            if k.reserved && !crate::reserved::is_reserved(&k.name) {
                self.push(
                    "reserved.unknown",
                    format!("/kinds/{i}/reserved"),
                    format!(
                        "{} is not a reserved kind; only Seikika marks a kind reserved. Remove \
                         `reserved: true`",
                        k.name
                    ),
                );
            }
            if !k.reserved && crate::reserved::is_reserved(&k.name) {
                let bind = if crate::reserved::BINDABLE.contains(&k.name.as_str()) {
                    "Remove its `fields` to bind your connectors to it, and map onto the core's \
                     fields"
                } else {
                    "Remove this declaration"
                };
                self.push(
                    "reserved.redeclared",
                    format!("/kinds/{i}"),
                    format!(
                        "{} is a reserved kind: Seikika declares it in every portal and owns its \
                         shape. {bind}; add fields with kindExtensions under a namespace of your \
                         own (https://seikika.com/reference/reserved-kinds/)",
                        k.name
                    ),
                );
                continue;
            }
            if k.reserved {
                continue; // reserved_bindings reports a reserved name declared twice
            }
            let Some(prior) = first.get(k.name.as_str()) else {
                first.insert(&k.name, k);
                continue;
            };
            let who = |o: &Option<String>| o.clone().unwrap_or_else(|| "an unnamed owner".into());
            self.push(
                "xref.duplicate",
                format!("/kinds/{i}"),
                format!(
                    "duplicate kind name {}: declared by {} and by {}. If both mean the same \
                     thing, keep one owner and add the other's fields with kindExtensions; if \
                     not, give one a distinct name",
                    k.name,
                    who(&prior.owner),
                    who(&k.owner)
                ),
            );
        }
    }

    /// A reserved name marked reserved more than once: the core filled in a binding (an entry
    /// with no `fields`) or the portal wrote `reserved: true`. Binding a core-fed kind, or
    /// binding `Group` or `User` twice, is `reserved.bound`; fields of the portal's own are
    /// `reserved.redeclared`.
    fn reserved_bindings(&mut self, m: &Manifest) {
        let core_fields = |name: &str| {
            crate::reserved::declarations()
                .iter()
                .find(|d| d["name"] == name)
                .and_then(|d| {
                    serde_json::from_value::<BTreeMap<String, crate::manifest::Field>>(
                        d["fields"].clone(),
                    )
                    .ok()
                })
                .and_then(|f| serde_json::to_value(f).ok())
        };
        let marked: Vec<(usize, &crate::manifest::Kind)> = m
            .kinds
            .iter()
            .enumerate()
            .filter(|(_, k)| k.reserved && crate::reserved::is_reserved(&k.name))
            .collect();
        for (n, (i, k)) in marked.iter().enumerate() {
            let same = |(_, o): &&(usize, &crate::manifest::Kind)| o.name == k.name;
            let bindable = crate::reserved::BINDABLE.contains(&k.name.as_str());
            // The core's own declaration comes last; a second binding of Group or User comes after
            // the first.
            let flagged = if bindable {
                marked[..n].iter().any(|o| same(&o))
            } else {
                marked[n + 1..].iter().any(|o| same(&o))
            };
            if !flagged {
                continue;
            }
            if serde_json::to_value(&k.fields).ok() != core_fields(&k.name) {
                self.push(
                    "reserved.redeclared",
                    format!("/kinds/{i}"),
                    format!(
                        "{} is a reserved kind: Seikika declares it and owns its shape. Remove \
                         `reserved: true` and this declaration; add fields with kindExtensions \
                         under a namespace of your own (https://seikika.com/reference/reserved-kinds/)",
                        k.name
                    ),
                );
            } else if bindable {
                self.push(
                    "reserved.bound",
                    format!("/kinds/{i}"),
                    format!(
                        "{} is bound twice. Bind it once, listing every connector in its \
                         identityFrom, sources and map",
                        k.name
                    ),
                );
            } else {
                self.push(
                    "reserved.bound",
                    format!("/kinds/{i}"),
                    format!(
                        "{} is fed by the Seikika core, so a portal can't bind connectors to it; \
                         only Group and User take bindings. Remove this entry, or feed extra \
                         fields with a kindExtensions map (https://seikika.com/reference/reserved-kinds/)",
                        k.name
                    ),
                );
            }
        }
    }

    fn duplicates<'a>(&mut self, what: &str, base: &str, names: impl Iterator<Item = &'a str>) {
        let mut seen = BTreeSet::new();
        for (i, n) in names.enumerate() {
            if !seen.insert(n) {
                self.push(
                    "xref.duplicate",
                    format!("{base}/{i}"),
                    format!("duplicate {what} name {n}"),
                );
            }
        }
    }

    /// Forges: a type for each host that isn't known, and one entry per URL (docs/design/forges.md).
    fn forges(&mut self, m: &Manifest) {
        let mut seen = BTreeSet::new();
        for (i, f) in m.forges.iter().enumerate() {
            if crate::forge::kind_of(f).is_none() {
                self.push(
                    "forge",
                    format!("/forges/{i}/type"),
                    format!(
                        "forge {}: say its type (github or gitlab); only https://github.com and https://gitlab.com are known without one",
                        f.url
                    ),
                );
            }
            if !seen.insert(f.url.trim_end_matches('/').to_ascii_lowercase()) {
                self.push(
                    "forge",
                    format!("/forges/{i}/url"),
                    format!("forge {} is listed twice", f.url),
                );
            }
        }
        if let Some((i, f)) = m
            .forges
            .iter()
            .enumerate()
            .filter(|(_, f)| f.identity)
            .nth(1)
        {
            self.push(
                "forge",
                format!("/forges/{i}/identity"),
                format!(
                    "forge {}: only one forge says who people are (identity: true)",
                    f.url
                ),
            );
        }
    }

    /// The `languages` section (D01M9CRSW2S96VQCG91H9CDSGZN): every language it names is Linguist's
    /// or the registry's, every scorecard it names exists, and attach templates fill from a unit.
    fn languages(&mut self, m: &Manifest) {
        let Some(cfg) = &m.languages else {
            if m.requires_language_inventory() {
                self.push(
                    "languages.inventory",
                    "/languages".into(),
                    "a Language scorecard ratchets new entities; add languages: {} to collect the language inventory".into(),
                );
            }
            return;
        };
        self.language_registry(cfg);
        for (ext, lang) in &cfg.prefer {
            if !known_language(cfg, lang) {
                self.push(
                    "languages.unknown",
                    format!("/languages/prefer/{}", pointer_key(ext)),
                    format!("prefer {ext}: {lang} is neither a Linguist language nor in languages.registry"),
                );
            }
        }
        self.language_tools("/languages/everyFile", &cfg.every_file, true);
        self.language_profiles(m, cfg);
        self.language_units(m, &cfg.units);
    }

    /// Registry entries: a type for a language Linguist lacks, and an id no other language has.
    fn language_registry(&mut self, cfg: &crate::languages::Languages) {
        use crate::languages as l;
        let mut slugs = std::collections::BTreeMap::new();
        for (name, r) in &cfg.registry {
            let at = format!("/languages/registry/{}", pointer_key(name));
            if !l::is_linguist(name) && r.kind.is_none() {
                self.push(
                    "languages.registry",
                    format!("{at}/type"),
                    format!("language {name} is not Linguist's: say its type (programming, markup, data or prose)"),
                );
            }
            let slug = l::slug(name);
            let clash = l::linguist_slug_owner(&slug).filter(|o| *o != name);
            let problem = if slug.is_empty() {
                Some(format!("language {name} has no id: use letters or digits"))
            } else if let Some(owner) = clash {
                Some(format!(
                    "language {name} would take Linguist's id {} from {owner}",
                    l::language_id(name)
                ))
            } else {
                slugs.insert(slug, name).map(|other| {
                    format!(
                        "languages {other} and {name} have the same id {}",
                        l::language_id(name)
                    )
                })
            };
            if let Some(message) = problem {
                self.push("languages.registry", at, message);
            }
        }
    }

    /// Profiles and their dialects: a known language, tools without `skip`, scorecards that exist.
    fn language_profiles(&mut self, m: &Manifest, cfg: &crate::languages::Languages) {
        let cards: BTreeSet<&str> = m.scorecards.iter().map(|c| c.name.as_str()).collect();
        for (name, p) in &cfg.profiles {
            let at = format!("/languages/profiles/{}", pointer_key(name));
            if !known_language(cfg, name) {
                self.push(
                    "languages.unknown",
                    at.clone(),
                    format!("profile {name}: not a Linguist language and not in languages.registry; Linguist names are case-sensitive, such as Rust or Shell"),
                );
            }
            self.language_tools(&format!("{at}/tools"), &p.tools, false);
            self.language_standards(&cards, &at, &p.standards);
            for (d, dialect) in &p.dialects {
                let at = format!("{at}/dialects/{}", pointer_key(d));
                self.language_tools(&format!("{at}/tools"), &dialect.tools, false);
                self.language_standards(&cards, &at, &dialect.standards);
            }
        }
    }

    /// Only `everyFile` tools take `skip`: a profile's tools apply to every file of the language.
    fn language_tools(&mut self, at: &str, list: &[crate::languages::ToolUse], every: bool) {
        if every {
            return;
        }
        for (i, t) in list.iter().enumerate().filter(|(_, t)| !t.skip.is_empty()) {
            self.push(
                "languages.tool",
                format!("{at}/{i}/skip"),
                format!("tool {}: only everyFile tools take skip; a profile's tools apply to every file of the language", t.tool),
            );
        }
    }

    /// Every scorecard a profile or dialect names through `viaLanguage` or `viaUnit` exists.
    fn language_standards(
        &mut self,
        cards: &BTreeSet<&str>,
        at: &str,
        s: &crate::languages::Standards,
    ) {
        for (key, list) in [("viaLanguage", &s.via_language), ("viaUnit", &s.via_unit)] {
            for (i, card) in list.iter().enumerate() {
                if !cards.contains(card.as_str()) {
                    self.push(
                        "languages.scorecard",
                        format!("{at}/standards/{key}/{i}"),
                        format!("no scorecard named {card}"),
                    );
                }
            }
        }
    }

    /// Unit attach targets name a kind and an ecosystem some unit has, with a template that
    /// fills; added manifest and glob ecosystems don't reuse a built-in name.
    fn language_units(&mut self, m: &Manifest, units: &crate::languages::Units) {
        use crate::languages as l;
        // The built-in adapters `units.ecosystems` keeps (all by default), and the rest.
        let mut ecosystems: BTreeSet<&str> = match &units.ecosystems {
            Some(on) => on.iter().map(String::as_str).collect(),
            None => l::ECOSYSTEMS.into_iter().collect(),
        };
        ecosystems.insert(l::REPOSITORY);
        ecosystems.extend(units.manifests.keys().map(String::as_str));
        ecosystems.extend(units.globs.iter().map(|g| g.ecosystem.as_str()));
        for (eco, attach) in &units.attach {
            let at = format!("/languages/units/attach/{}", pointer_key(eco));
            if !m.kinds.iter().any(|k| k.name == attach.kind) {
                self.push(
                    "languages.attach",
                    format!("{at}/kind"),
                    format!("attach {eco}: no kind named {}", attach.kind),
                );
            }
            if !ecosystems.contains(eco.as_str()) {
                self.push(
                    "languages.attach",
                    at.clone(),
                    format!("attach {eco}: no unit has that ecosystem; name a built-in one units.ecosystems keeps, a units.manifests key, a units.globs ecosystem or repository"),
                );
            }
            if let Err(e) = l::fill(&attach.id, |_| Some(String::new())) {
                self.push(
                    "languages.attach",
                    format!("{at}/id"),
                    format!("attach {eco}: {e}"),
                );
            }
        }
        for (eco, manifest) in &units.manifests {
            if l::ECOSYSTEMS.contains(&eco.as_str()) || eco == l::REPOSITORY {
                self.push(
                    "languages.attach",
                    format!("/languages/units/manifests/{}", pointer_key(eco)),
                    format!("units.manifests {eco}: the core already has that ecosystem (for {manifest}); choose another name"),
                );
            }
        }
        for (i, g) in units.globs.iter().enumerate() {
            let eco = &g.ecosystem;
            if l::ECOSYSTEMS.contains(&eco.as_str()) || eco == l::REPOSITORY {
                self.push(
                    "languages.attach",
                    format!("/languages/units/globs/{i}/ecosystem"),
                    format!("units.globs {eco}: the core already has that ecosystem; choose another name"),
                );
            }
        }
    }

    /// CI hosts: unique names, an endpoint for a service, a project template with only
    /// `{project}` in it, and every `forges[].ci` naming one (docs/design/forges.md §4.7).
    fn ci_hosts(&mut self, m: &Manifest) {
        let mut seen = BTreeSet::new();
        for (i, h) in m.ci.iter().enumerate() {
            if h.name == crate::ci::NONE || !seen.insert(h.name.as_str()) {
                self.push(
                    "ci",
                    format!("/ci/{i}/name"),
                    format!("ci {}: the name is taken (none, or listed twice)", h.name),
                );
            }
            if let Err(e) = crate::ci::target(h, "x") {
                self.push("ci", format!("/ci/{i}"), e);
            }
            if let Some(p) = &h.project
                && p.replace("{project}", "").contains(['{', '}'])
            {
                self.push(
                    "ci",
                    format!("/ci/{i}/project"),
                    format!("ci {}: project {p} may hold only {{project}}", h.name),
                );
            }
        }
        for (i, f) in m.forges.iter().enumerate() {
            if let Some(c) = &f.ci
                && c != crate::ci::NONE
                && !m.ci.iter().any(|h| &h.name == c)
            {
                self.push(
                    "ci",
                    format!("/forges/{i}/ci"),
                    format!(
                        "forge {}: ci {c} is not declared under ci: (or say none)",
                        f.url
                    ),
                );
            }
        }
    }

    /// An executor's `ci:` names a declared host of the type it speaks, instead of `forge`,
    /// `api` or `token`.
    fn executor_ci(&mut self, m: &Manifest, ai: usize, t: &crate::executors::ExecutorType) {
        let a = &m.actions[ai];
        let Some(name) = a.executor.get("ci").and_then(Value::as_str) else {
            return;
        };
        let at = format!("/actions/{ai}/executor/ci");
        let Some(want) = t.ci else {
            self.push(
                "action.executor",
                at,
                format!("action {}: a {} executor names no ci", a.name, t.name),
            );
            return;
        };
        match m.ci.iter().find(|h| h.name == name) {
            Some(h) if h.kind == want.name() => {}
            Some(h) => self.push(
                "action.executor",
                at.clone(),
                format!(
                    "action {}: ci {name} is {}, and a {} executor needs {}",
                    a.name,
                    h.kind,
                    t.name,
                    want.name()
                ),
            ),
            None => self.push(
                "action.executor",
                at.clone(),
                format!("action {}: ci {name} is not declared under ci:", a.name),
            ),
        }
        if let Some(k) = ["forge", "api", "token"]
            .into_iter()
            .find(|k| a.executor.get(*k).is_some())
        {
            self.push(
                "action.executor",
                at,
                format!(
                    "action {}: name ci or {k}, not both; ci {name} supplies the endpoint and token",
                    a.name
                ),
            );
        }
    }

    /// Each executor type's own required fields (docs/design/federated-actions.md §5).
    fn executors(&mut self, m: &Manifest) {
        self.forges(m);
        self.languages(m);
        self.ci_hosts(m);
        for (ai, a) in m.actions.iter().enumerate() {
            let ty = a
                .executor
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("command");
            // An unknown type is the schema's error: its enum is `executors::TYPES`.
            let Some(t) = crate::executors::get(ty) else {
                continue;
            };
            self.executor_ci(m, ai, t);
            if let Some(kind) = t.forge.filter(|_| a.executor.get("ci").is_none()) {
                let forge = a
                    .executor
                    .get("forge")
                    .and_then(Value::as_str)
                    .or_else(|| crate::forge::known_host(kind))
                    .unwrap_or_default();
                let project = a
                    .executor
                    .get("project")
                    .and_then(Value::as_str)
                    .unwrap_or("x");
                let url = format!("{}/{project}.git", forge.trim_end_matches('/'));
                if crate::forge::resolve(&m.forges, &url).is_none_or(|r| r.kind != kind) {
                    self.push(
                        "action.executor",
                        format!("/actions/{ai}/executor/forge"),
                        format!(
                            "action {}: {forge} is not a {} forge; list it under forges: with type: {}",
                            a.name,
                            kind.title(),
                            kind.name()
                        ),
                    );
                }
            }
            for k in t.required {
                if a.executor.get(*k).is_none() {
                    self.push(
                        "action.executor",
                        format!("/actions/{ai}/executor"),
                        format!("action {}: a {ty} executor needs `{k}`", a.name),
                    );
                }
            }
            if !t.either.is_empty() && !t.either.iter().any(|k| a.executor.get(*k).is_some()) {
                self.push(
                    "action.executor",
                    format!("/actions/{ai}/executor"),
                    format!(
                        "action {}: a {ty} executor needs `{}`",
                        a.name,
                        t.either.join("` or `")
                    ),
                );
            }
            if let Some(c) = a.executor.get("connector").and_then(Value::as_str)
                && !m.connectors.iter().any(|x| x.name == c)
            {
                self.push(
                    "action.executor",
                    format!("/actions/{ai}/executor/connector"),
                    format!(
                        "action {}: connector {c} is not declared under connectors:",
                        a.name
                    ),
                );
            }
            if ty == "change" {
                self.placeholders(ai, a);
            }
        }
    }

    /// A `change` executor's `branch` takes `{action}` and `{run}`; its `message` also takes
    /// `{entity}` and `{inputs.<name>}` for a declared input. Anything else in braces would be
    /// committed literally.
    fn placeholders(&mut self, ai: usize, a: &crate::manifest::Action) {
        let known = crate::action_inputs::declared(&a.inputs);
        let declared = |n: &str| known.contains(n);
        for (field, inputs) in [("branch", false), ("message", true)] {
            let Some(t) = a.executor.get(field).and_then(Value::as_str) else {
                continue;
            };
            let mut rest = t;
            while let Some(open) = rest.find('{') {
                let Some(len) = rest[open..].find('}') else {
                    break;
                };
                let name = &rest[open + 1..open + len];
                rest = &rest[open + len + 1..];
                let ok = matches!(name, "action" | "run" | "run_id")
                    || (inputs && name == "entity")
                    || (inputs && name.strip_prefix("inputs.").is_some_and(declared));
                if !ok {
                    let takes = if inputs {
                        "{action}, {run}, {entity} and {inputs.<name>} for a declared input"
                    } else {
                        "{action} and {run} (inputs go only in `message`)"
                    };
                    self.push(
                        "action.executor",
                        format!("/actions/{ai}/executor/{field}"),
                        format!(
                            "action {}: `{field}` has the unknown placeholder {{{name}}}; it takes {takes}",
                            a.name
                        ),
                    );
                }
            }
        }
    }

    /// Each document rule reads a record kind that a declared connector sends.
    fn document_sources(&mut self, m: &Manifest) {
        for (ki, k) in m.kinds.iter().enumerate() {
            for (di, d) in k.documents.iter().enumerate() {
                let (conn, rec) = d.from_parts();
                // A package offers documents from any connector that sends them. Unlike a kind's
                // map, a kind without documents still works, so a portal need not have one.
                if conn == crate::entries::ANY {
                    continue;
                }
                let mut named = m.connectors.iter().filter(|c| c.name == conn);
                if !named.any(|c| c.records.iter().any(|r| r == rec)) {
                    self.push(
                        "xref.document-from",
                        format!("/kinds/{ki}/documents/{di}/from"),
                        format!(
                            "kind {}: documents from {} name no connector whose records list {rec}",
                            k.name, d.from
                        ),
                    );
                }
            }
        }
    }

    /// Each workload rule reads a record kind that a declared connector sends. A wildcard may match
    /// none: a package can offer workloads to portals that read no cluster.
    fn workload_sources(&mut self, m: &Manifest) {
        for (ki, k) in m.kinds.iter().enumerate() {
            let Some(rule) = &k.workloads else { continue };
            let sent = m
                .connectors
                .iter()
                .any(|c| c.records.iter().any(|r| rule.reads(&c.name, r)));
            if !sent && !rule.from.starts_with("*/") {
                self.push(
                    "xref.workloads-from",
                    format!("/kinds/{ki}/workloads/from"),
                    format!(
                        "kind {}: workloads from {} name no connector whose records list it",
                        k.name, rule.from
                    ),
                );
            }
        }
    }

    /// Each panel has a name of its own, known kinds and a record kind that a declared connector
    /// sends. As with workloads, a wildcard may match none.
    fn panels(&mut self, m: &Manifest, kinds: &BTreeMap<&str, usize>) {
        self.duplicates("panel", "/panels", m.panels.iter().map(|p| p.name.as_str()));
        for (pi, p) in m.panels.iter().enumerate() {
            for (ki, k) in p.kinds.iter().enumerate() {
                if !kinds.contains_key(k.as_str()) {
                    self.push(
                        "xref.kind",
                        format!("/panels/{pi}/kinds/{ki}"),
                        format!("panel {}: unknown kind {k}", p.name),
                    );
                }
            }
            let sent = m
                .connectors
                .iter()
                .any(|c| c.records.iter().any(|r| p.reads(&c.name, r)));
            if !sent && !p.from.starts_with("*/") {
                self.push(
                    "xref.panel-from",
                    format!("/panels/{pi}/from"),
                    format!(
                        "panel {}: {} names no connector whose records list it",
                        p.name, p.from
                    ),
                );
            }
            // Only connector settings are filled in from the environment, so a link would be lost.
            let link = p.link.as_deref().unwrap_or_default();
            for (at, expr) in [("show", p.show.as_str()), ("link", link)] {
                if expr.contains("${env:") || expr.contains("${secret:") {
                    self.push(
                        "panel.placeholder",
                        format!("/panels/{pi}/{at}"),
                        format!(
                            "panel {}: `{at}` cannot read the environment; write the tool's address itself",
                            p.name
                        ),
                    );
                }
            }
        }
    }

    /// Every CEL expression parses and reads only the variables available at its site (§6.2).
    fn cel(&mut self, m: &Manifest) {
        let mut exprs: Vec<(String, &str, Site)> = Vec::new();
        for (ki, k) in m.kinds.iter().enumerate() {
            for (i, r) in k.map.iter().enumerate() {
                let (ri, repeat) = m.map_rule_at(ki, i);
                if repeat {
                    continue; // one wildcard rule, expanded: its expressions are checked once
                }
                exprs.push((format!("/kinds/{ki}/map/{ri}/id"), &r.id, Site::Map));
                exprs.push((format!("/kinds/{ki}/map/{ri}/set"), &r.set, Site::Map));
                for (rel, e) in &r.relations {
                    exprs.push((
                        format!("/kinds/{ki}/map/{ri}/relations/{rel}"),
                        e,
                        Site::Map,
                    ));
                }
            }
            for (di, d) in k.documents.iter().enumerate() {
                exprs.push((format!("/kinds/{ki}/documents/{di}/id"), &d.id, Site::Map));
                exprs.push((
                    format!("/kinds/{ki}/documents/{di}/document"),
                    &d.document,
                    Site::Map,
                ));
            }
            if let Some(w) = &k.workloads {
                exprs.push((
                    format!("/kinds/{ki}/workloads/select"),
                    &w.select,
                    Site::Workloads,
                ));
            }
            for (fname, f) in &k.fields {
                if let Some(e) = &f.computed {
                    exprs.push((
                        format!("/kinds/{ki}/fields/{fname}/computed"),
                        e,
                        if f.traverse.is_empty() {
                            Site::Computed
                        } else {
                            Site::Traversal
                        },
                    ));
                }
            }
        }
        exprs.extend(panel_expressions(m));
        for (si, s) in m.scorecards.iter().enumerate() {
            if let Some(e) = &s.applies_to {
                exprs.push((format!("/scorecards/{si}/appliesTo"), e, Site::Scorecard));
            }
            for (ri, r) in s.rules.iter().enumerate() {
                exprs.push((
                    format!("/scorecards/{si}/rules/{ri}/check"),
                    &r.check,
                    Site::Scorecard,
                ));
                if let Some(e) = &r.evidence {
                    exprs.push((
                        format!("/scorecards/{si}/rules/{ri}/evidence"),
                        e,
                        Site::Scorecard,
                    ));
                }
                if let Some(e) = &r.measure {
                    exprs.push((
                        format!("/scorecards/{si}/rules/{ri}/measure"),
                        e,
                        Site::Scorecard,
                    ));
                }
                if let Some(e) = &r.value {
                    exprs.push((
                        format!("/scorecards/{si}/rules/{ri}/value"),
                        e,
                        Site::Scorecard,
                    ));
                }
            }
        }
        if let Some(authz) = &m.authz {
            for (ti, t) in authz.tuples.iter().enumerate() {
                if let TupleDerivation::Kind { emit, .. } = t {
                    exprs.push((format!("/authz/tuples/{ti}/emit"), emit, Site::Tuples));
                }
            }
        }
        let mut options: Vec<(String, String)> = Vec::new();
        for (ai, a) in m.actions.iter().enumerate() {
            if let Some(e) = &a.approval {
                exprs.push((format!("/actions/{ai}/approval"), e, Site::Action));
            }
            for (pi, e) in a.preconditions.iter().enumerate() {
                exprs.push((format!("/actions/{ai}/preconditions/{pi}"), e, Site::Action));
            }
            for (name, lk) in &a.context {
                exprs.push((
                    format!("/actions/{ai}/context/{name}/where"),
                    &lk.where_,
                    Site::ContextLookup,
                ));
            }
            if let Some(x) = &a.expect {
                exprs.push((
                    format!("/actions/{ai}/expect/postcondition"),
                    &x.postcondition,
                    Site::Postcondition,
                ));
                for (ri, r) in x.refresh.iter().enumerate() {
                    if let Some(e) = &r.selector {
                        exprs.push((
                            format!("/actions/{ai}/expect/refresh/{ri}/selector"),
                            e,
                            Site::RefreshScope,
                        ));
                    }
                    if let Some(e) = &r.ids {
                        exprs.push((
                            format!("/actions/{ai}/expect/refresh/{ri}/ids"),
                            e,
                            Site::RefreshScope,
                        ));
                    }
                }
            }
            collect_enum_from(&a.inputs, &format!("/actions/{ai}/inputs"), &mut options);
        }
        for (ptr, expr, site) in exprs {
            self.cel_one(ptr, expr, site);
        }
        for (ptr, expr) in options {
            self.cel_one(ptr, &expr, Site::Options);
        }
        self.entity_reads(m);
    }

    /// A scorecard rule or computed field can only read what its kind declares. A read of an
    /// undeclared field is `no such key` when evaluated, or silently false under `has()`, so a
    /// typo (`ci.covrage`) or an extension nobody included never reports itself.
    fn entity_reads(&mut self, m: &Manifest) {
        for (ptr, expr, kind) in entity_expressions(m) {
            let Ok(analysis) = seikika_expr::analysis::analyse(expr) else {
                continue;
            };
            let messages = if let Some(k) = m.kinds.iter().find(|k| k.name == kind) {
                undeclared_reads(k, &analysis)
            } else if let Some(contract) = m.traits.iter().find(|t| t.name == kind) {
                self.trait_visibility(m, contract, &ptr, &analysis);
                traits::undeclared(contract, &analysis)
            } else {
                continue;
            };
            for message in messages {
                self.push("cel.field", ptr.clone(), message);
            }
        }
    }

    fn cel_one(&mut self, ptr: String, expr: &str, site: Site) {
        if let Err(issue) = seikika_expr::check(expr, site) {
            let code = match issue {
                seikika_expr::CelIssue::Syntax(_) => "cel.syntax",
                seikika_expr::CelIssue::UnknownVariables { .. } => "cel.variable",
                seikika_expr::CelIssue::UndeclaredFunctions(_) => "cel.function",
            };
            self.push(code, ptr, issue.to_string());
        }
    }
}

/// The CEL of each panel, with where it is and what it may read.
fn panel_expressions(m: &Manifest) -> Vec<(String, &str, Site)> {
    let mut exprs = Vec::new();
    for (pi, p) in m.panels.iter().enumerate() {
        let given = [
            ("select", Some(p.select.as_str()), Site::Workloads),
            ("show", Some(p.show.as_str()), Site::PanelShow),
            ("key", p.key.as_deref(), Site::PanelKey),
            ("link", p.link.as_deref(), Site::PanelLink),
        ];
        for (name, e, site) in given {
            exprs.extend(e.map(|e| (format!("/panels/{pi}/{name}"), e, site)));
        }
    }
    exprs
}

/// Every expression that reads `entity`, with where it is and the kind it reads.
fn entity_expressions(m: &Manifest) -> Vec<(String, &str, &str)> {
    let mut reads: Vec<(String, &str, &str)> = Vec::new();
    for (ki, k) in m.kinds.iter().enumerate() {
        for (fname, f) in &k.fields {
            if let Some(e) = &f.computed {
                reads.push((format!("/kinds/{ki}/fields/{fname}/computed"), e, &k.name));
            }
        }
        if let Some(w) = &k.workloads {
            reads.push((format!("/kinds/{ki}/workloads/select"), &w.select, &k.name));
        }
    }
    for (pi, p) in m.panels.iter().enumerate() {
        for kind in &p.kinds {
            reads.push((format!("/panels/{pi}/select"), &p.select, kind));
        }
    }
    for (si, s) in m.scorecards.iter().enumerate() {
        if let Some(e) = &s.applies_to {
            reads.push((format!("/scorecards/{si}/appliesTo"), e, s.target_label()));
        }
        for (ri, r) in s.rules.iter().enumerate() {
            let at = |name: &str| format!("/scorecards/{si}/rules/{ri}/{name}");
            reads.push((at("check"), &r.check, s.target_label()));
            for (name, e) in [
                ("evidence", &r.evidence),
                ("measure", &r.measure),
                ("value", &r.value),
            ] {
                if let Some(e) = e {
                    reads.push((at(name), e, s.target_label()));
                }
            }
        }
    }
    reads
}

/// What an expression reads that `kind` doesn't declare: fields, and extension fields.
fn undeclared_reads(
    kind: &crate::manifest::Kind,
    a: &seikika_expr::analysis::Analysis,
) -> Vec<String> {
    let namespace = |ns: &str| {
        kind.fields
            .values()
            .any(|f| f.namespace.as_deref() == Some(ns))
    };
    let declared = |name: &str| name == "id" || kind.fields.contains_key(name) || namespace(name);
    let mut out: Vec<String> = a
        .fields
        .iter()
        .filter(|f| !declared(f))
        .map(|f| {
            format!(
                "reads entity.{f}, but kind {} declares no field or extension namespace {f}",
                kind.name
            )
        })
        .collect();
    out.extend(
        a.entity_paths
            .iter()
            .filter(|(ns, field)| namespace(ns) && !kind.fields.contains_key(&format!("{ns}.{field}")))
            .map(|(ns, field)| format!("reads entity.{ns}.{field}, but the {ns} extension of {} declares no field {field}", kind.name)),
    );
    out
}

fn collect_enum_from(node: &Value, ptr: &str, out: &mut Vec<(String, String)>) {
    if let Some(obj) = node.as_object() {
        if let Some(e) = obj.get("enumFrom").and_then(Value::as_str) {
            out.push((format!("{ptr}/enumFrom"), e.to_string()));
        }
        if let Some(props) = obj.get("properties").and_then(Value::as_object) {
            for (name, sub) in props {
                collect_enum_from(sub, &format!("{ptr}/properties/{name}"), out);
            }
        }
        if let Some(items) = obj.get("items") {
            collect_enum_from(items, &format!("{ptr}/items"), out);
        }
    }
}

/// UTC calendar date `YYYY-MM-DD` (schema pattern; month/day digits only, not calendar validity).
fn is_ymd(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..].iter().all(u8::is_ascii_digit)
}

/// Files the manifest names must exist (relative to the portal root).
fn check_files(root: &Path, file: &str, m: &Manifest) -> Vec<Diagnostic> {
    let mut wanted: Vec<(String, String)> = Vec::new();
    if let Some(a) = &m.authz {
        wanted.push(("/authz/model".into(), a.model.clone()));
        wanted.extend(
            a.tests
                .iter()
                .enumerate()
                .map(|(i, t)| (format!("/authz/tests/{i}"), t.clone())),
        );
    }
    wanted.extend(
        m.tests
            .iter()
            .enumerate()
            .map(|(i, t)| (format!("/tests/{i}"), t.clone())),
    );
    if let Some(ui) = &m.ui {
        wanted.extend(ui.bundles.iter().enumerate().map(|(i, b)| {
            let path = b.resolved_path.as_ref().unwrap_or(&b.path);
            (format!("/ui/bundles/{i}/path"), path.clone())
        }));
    }
    wanted.extend(m.waivers.iter().enumerate().map(|(i, w)| {
        (
            format!("/waivers/{i}/decision"),
            format!("../docs/decisions/{}.md", w.decision),
        )
    }));
    wanted.extend(m.waivers.iter().enumerate().flat_map(|(i, w)| {
        w.until
            .iter()
            .enumerate()
            .map(move |(j, pin)| (format!("/waivers/{i}/until/{j}/file"), pin.file.clone()))
    }));
    wanted
        .into_iter()
        .filter(|(_, p)| !root.join(p).exists())
        .map(|(ptr, p)| Diagnostic {
            code: "file.missing",
            file: file.to_string(),
            path: ptr,
            message: format!("{p} does not exist"),
        })
        .collect()
}

/// A language the `languages` section may name: Linguist's, or one its registry adds.
fn known_language(cfg: &crate::languages::Languages, name: &str) -> bool {
    crate::languages::is_linguist(name) || cfg.registry.contains_key(name)
}

/// A map key as one JSON Pointer token (RFC 6901).
fn pointer_key(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}
