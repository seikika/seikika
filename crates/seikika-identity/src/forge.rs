//! One adapter per forge. Each claims the repository (GitHub) or project (GitLab) by its numeric
//! id, which the forge never reuses, unlike a name. With an OIDC token in reach, the claim comes
//! from the token's verified claims and the token is dropped; otherwise from the CI environment,
//! which only the runner vouches for.

use crate::jwt;
use crate::{Claim, Env, PortalId, Provider};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The audience Seikika asks a forge to put in its tokens unless the manifest names another.
pub const AUDIENCE: &str = "seikika";

fn text(claims: &Map<String, Value>, name: &str) -> Option<String> {
    match claims.get(name)? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn required(claims: &Map<String, Value>, name: &str) -> Result<String, String> {
    text(claims, name).ok_or_else(|| format!("the token has no {name} claim"))
}

/// `path` from `<owner>/<repo>/<path>@<ref>`, or `<host>/<project>//<path>@<ref>` on GitLab.
fn workflow_path(reference: &str) -> Option<String> {
    let without_ref = reference.rsplit_once('@').map_or(reference, |(p, _)| p);
    if let Some((_, path)) = without_ref.split_once("//") {
        return Some(path.to_owned());
    }
    let mut parts = without_ref.splitn(3, '/');
    let (_, _, path) = (parts.next()?, parts.next()?, parts.next()?);
    Some(path.to_owned())
}

/// Percent-encode a query value (RFC 3986 unreserved characters pass).
pub(crate) fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn put(attrs: &mut BTreeMap<String, String>, key: &str, value: Option<String>) {
    if let Some(v) = value.filter(|v| !v.is_empty()) {
        attrs.insert(key.to_owned(), v);
    }
}

/// A verified GitHub Actions token's repository id and attributes.
pub(crate) fn github_token(
    claims: &Map<String, Value>,
) -> Result<(String, BTreeMap<String, String>), String> {
    let id = required(claims, "repository_id")?;
    let mut attrs = BTreeMap::new();
    put(&mut attrs, "repository", text(claims, "repository"));
    put(&mut attrs, "ref", text(claims, "ref"));
    put(
        &mut attrs,
        "workflow",
        text(claims, "workflow_ref").and_then(|w| workflow_path(&w)),
    );
    put(&mut attrs, "event", text(claims, "event_name"));
    put(&mut attrs, "run", text(claims, "run_id"));
    put(&mut attrs, "runNumber", text(claims, "run_number"));
    put(&mut attrs, "attempt", text(claims, "run_attempt"));
    put(&mut attrs, "sha", text(claims, "sha"));
    Ok((id, attrs))
}

/// A GitHub claim from a repository id, checked to be one.
pub(crate) fn github_claim(
    authority: &str,
    id: &str,
    via: &str,
    attributes: BTreeMap<String, String>,
) -> Result<Claim, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("{id:?} is not a repository id"));
    }
    Ok(Claim {
        id: PortalId::new("github", authority, id)?,
        via: via.into(),
        attributes,
    })
}

/// GitHub Actions. Identity: `github:<host>/<repository id>`.
#[derive(Debug, Clone, Default)]
pub struct Github {
    /// The audience to request (default [`AUDIENCE`]).
    pub audience: Option<String>,
    /// The token issuer, when it is neither github.com's nor `<server>/_services/token`.
    pub issuer: Option<String>,
}

impl Github {
    fn issuer(&self, server: &str, authority: &str) -> String {
        self.issuer.clone().unwrap_or_else(|| {
            if authority == "github.com" {
                "https://token.actions.githubusercontent.com".into()
            } else {
                format!("{}/_services/token", server.trim_end_matches('/'))
            }
        })
    }
}

impl Provider for Github {
    fn name(&self) -> &str {
        "github"
    }

    fn claim(&self, _portal: &str, env: Env<'_>) -> Result<Option<Claim>, String> {
        if env("GITHUB_ACTIONS").as_deref() != Some("true") {
            return Ok(None);
        }
        let server = env("GITHUB_SERVER_URL").unwrap_or_else(|| "https://github.com".into());
        let authority = jwt::host(&server)
            .ok_or_else(|| format!("GITHUB_SERVER_URL {server} is not a URL"))?
            .to_ascii_lowercase();
        let audience = self.audience.as_deref().unwrap_or(AUDIENCE);
        let mut attrs = BTreeMap::new();
        let (id, via) = match (
            env("ACTIONS_ID_TOKEN_REQUEST_URL"),
            env("ACTIONS_ID_TOKEN_REQUEST_TOKEN"),
        ) {
            (Some(url), Some(bearer)) => {
                let sep = if url.contains('?') { '&' } else { '?' };
                let answer = jwt::get_json(
                    &format!("{url}{sep}audience={}", encode(audience)),
                    Some(&bearer),
                )?;
                let token = answer["value"]
                    .as_str()
                    .ok_or("GitHub's token endpoint answered without a value")?;
                let issuer = self.issuer(&server, &authority);
                let claims = jwt::verify(token, &issuer, audience, &jwt::jwks(&issuer)?)?;
                let (id, token_attrs) = github_token(&claims)?;
                if let Some(said) = env("GITHUB_REPOSITORY_ID")
                    && said != id
                {
                    return Err(format!(
                        "GITHUB_REPOSITORY_ID {said} contradicts the token's repository_id {id}"
                    ));
                }
                attrs = token_attrs;
                (id, "github-oidc")
            }
            _ => {
                let id = env("GITHUB_REPOSITORY_ID").ok_or(
                    "GITHUB_REPOSITORY_ID is not set; grant `id-token: write` or run on a \
                     runner that sets it",
                )?;
                put(&mut attrs, "repository", env("GITHUB_REPOSITORY"));
                put(&mut attrs, "ref", env("GITHUB_REF"));
                put(
                    &mut attrs,
                    "workflow",
                    env("GITHUB_WORKFLOW_REF").and_then(|w| workflow_path(&w)),
                );
                put(&mut attrs, "event", env("GITHUB_EVENT_NAME"));
                put(&mut attrs, "run", env("GITHUB_RUN_ID"));
                put(&mut attrs, "runNumber", env("GITHUB_RUN_NUMBER"));
                put(&mut attrs, "attempt", env("GITHUB_RUN_ATTEMPT"));
                put(&mut attrs, "sha", env("GITHUB_SHA"));
                (id, "github-environment")
            }
        };
        github_claim(&authority, &id, via, attrs).map(Some)
    }
}

/// GitLab CI. Identity: `gitlab:<host>/<project id>`. The job declares an ID token in
/// `.gitlab-ci.yml` (`id_tokens: {SEIKIKA_ID_TOKEN: {aud: seikika}}`); GitLab has no endpoint a job
/// can ask for one later.
#[derive(Debug, Clone, Default)]
pub struct Gitlab {
    pub audience: Option<String>,
    /// The variable holding the ID token (default `SEIKIKA_ID_TOKEN`).
    pub token: Option<String>,
    /// The issuer, when it is not `CI_SERVER_URL`.
    pub issuer: Option<String>,
}

fn gitlab_ref(name: Option<String>, kind: Option<&str>) -> Option<String> {
    let name = name?;
    Some(match kind {
        Some("tag") => format!("refs/tags/{name}"),
        _ => format!("refs/heads/{name}"),
    })
}

/// The project whose pipeline this is, from a verified token. GitLab states it as
/// `job_project_id` (18.4 and later); `project_id` is the merge request's source project, which
/// is a fork's when a maintainer runs a fork's merge request in the project's own pipeline.
fn gitlab_job_project(claims: &Map<String, Value>, said: Option<String>) -> Result<String, String> {
    let project = required(claims, "project_id")?;
    match (text(claims, "job_project_id"), said) {
        (Some(job), Some(said)) if said != job => Err(format!(
            "CI_PROJECT_ID {said} contradicts the token's job_project_id {job}"
        )),
        (Some(job), _) => Ok(job),
        (None, Some(said)) if said != project => Err(format!(
            "the token states no job_project_id (GitLab 18.4 and later), and its project_id \
             {project} is not this job's project {said}: a merge request from another project. \
             Publish from the project's own pipelines, or upgrade GitLab"
        )),
        (None, _) => Ok(project),
    }
}

/// A verified ID token's claims: the job's project id, the merge request's source project id,
/// and the attributes.
pub(crate) fn gitlab_token(
    claims: &Map<String, Value>,
    env: Env<'_>,
) -> Result<(String, String, BTreeMap<String, String>), String> {
    let id = gitlab_job_project(claims, env("CI_PROJECT_ID"))?;
    let source = text(claims, "source_project_id")
        .or_else(|| text(claims, "project_id"))
        .unwrap_or_else(|| id.clone());
    let mut attrs = BTreeMap::new();
    let path = text(claims, "job_project_path")
        .or_else(|| text(claims, "project_path").filter(|_| source == id));
    put(&mut attrs, "repository", path);
    let reference = text(claims, "ref_path")
        .or_else(|| gitlab_ref(text(claims, "ref"), text(claims, "ref_type").as_deref()));
    put(&mut attrs, "ref", reference);
    put(&mut attrs, "protected", text(claims, "ref_protected"));
    put(
        &mut attrs,
        "workflow",
        text(claims, "ci_config_ref_uri").and_then(|w| workflow_path(&w)),
    );
    put(&mut attrs, "event", text(claims, "pipeline_source"));
    put(&mut attrs, "run", text(claims, "pipeline_id"));
    put(&mut attrs, "sha", text(claims, "sha"));
    Ok((id, source, attrs))
}

/// The job's variables, which only the runner vouches for: the same three as [`gitlab_token`].
fn gitlab_environment(env: Env<'_>) -> Result<(String, String, BTreeMap<String, String>), String> {
    let id = env("CI_PROJECT_ID").ok_or("CI_PROJECT_ID is not set")?;
    let source = env("CI_MERGE_REQUEST_SOURCE_PROJECT_ID").unwrap_or_else(|| id.clone());
    let mut attrs = BTreeMap::new();
    put(&mut attrs, "repository", env("CI_PROJECT_PATH"));
    let reference = match env("CI_COMMIT_TAG") {
        Some(tag) => gitlab_ref(Some(tag), Some("tag")),
        None => gitlab_ref(
            env("CI_COMMIT_BRANCH").or_else(|| env("CI_MERGE_REQUEST_SOURCE_BRANCH_NAME")),
            Some("branch"),
        ),
    };
    put(&mut attrs, "ref", reference);
    put(&mut attrs, "protected", env("CI_COMMIT_REF_PROTECTED"));
    put(&mut attrs, "workflow", env("CI_CONFIG_PATH"));
    put(&mut attrs, "event", env("CI_PIPELINE_SOURCE"));
    put(&mut attrs, "run", env("CI_PIPELINE_ID"));
    put(&mut attrs, "sha", env("CI_COMMIT_SHA"));
    Ok((id, source, attrs))
}

/// A GitLab claim for the job's project `id`, run for the merge request source project `source`.
pub(crate) fn gitlab_claim(
    authority: &str,
    id: &str,
    source: &str,
    via: &str,
    mut attrs: BTreeMap<String, String>,
) -> Result<Claim, String> {
    for project in [id, source] {
        if project.is_empty() || !project.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!("{project:?} is not a project id"));
        }
    }
    // A merge request from another project runs that project's commit and pipeline definition
    // here: its ref, workflow and protection describe the fork, so a pin on them must not match.
    // Name the source instead.
    if source != id {
        for key in ["ref", "workflow", "protected"] {
            attrs.remove(key);
        }
        let source = PortalId::new("gitlab", authority, source)?;
        attrs.insert("source".into(), source.to_string());
    }
    Ok(Claim {
        id: PortalId::new("gitlab", authority, id)?,
        via: via.into(),
        attributes: attrs,
    })
}

impl Provider for Gitlab {
    fn name(&self) -> &str {
        "gitlab"
    }

    fn claim(&self, _portal: &str, env: Env<'_>) -> Result<Option<Claim>, String> {
        if env("GITLAB_CI").as_deref() != Some("true") {
            return Ok(None);
        }
        let server = env("CI_SERVER_URL").ok_or("CI_SERVER_URL is not set")?;
        let authority = jwt::host(&server)
            .ok_or_else(|| format!("CI_SERVER_URL {server} is not a URL"))?
            .to_ascii_lowercase();
        let audience = self.audience.as_deref().unwrap_or(AUDIENCE);
        let var = self.token.as_deref().unwrap_or("SEIKIKA_ID_TOKEN");
        let ((id, source, attrs), via) = match env(var) {
            Some(token) => {
                let issuer = self
                    .issuer
                    .clone()
                    .unwrap_or_else(|| server.trim_end_matches('/').to_owned());
                let claims = jwt::verify(&token, &issuer, audience, &jwt::jwks(&issuer)?)
                    .map_err(|e| format!("the ID token in {var}: {e}"))?;
                (gitlab_token(&claims, env)?, "gitlab-oidc")
            }
            None => (gitlab_environment(env)?, "gitlab-environment"),
        };
        gitlab_claim(&authority, &id, &source, via, attrs).map(Some)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn workflow_paths_from_both_forges() {
        assert_eq!(
            super::workflow_path("acme/payments/.github/workflows/seikika.yml@refs/heads/main")
                .as_deref(),
            Some(".github/workflows/seikika.yml")
        );
        assert_eq!(
            super::workflow_path(
                "gitlab.example.com/acme/sub/payments//.gitlab-ci.yml@refs/heads/main"
            )
            .as_deref(),
            Some(".gitlab-ci.yml")
        );
        // GitLab 19.6 names the job's project and the project holding the configuration.
        assert_eq!(
            super::workflow_path(
                "gitlab.test:8929/acme/platform//.gitlab-ci.yml@acme/ci-templates@refs/heads/main"
            )
            .as_deref(),
            Some(".gitlab-ci.yml@acme/ci-templates")
        );
    }
}
