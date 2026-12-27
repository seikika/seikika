//! What a running portal knows of the other repositories.

use crate::client::Target;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::Duration;

/// The portal's answers, or none when the check has no portal to ask.
pub struct Portal<'a> {
    target: Option<(&'a Target, reqwest::Client, tokio::runtime::Runtime)>,
    owners: RefCell<BTreeMap<String, bool>>,
}

impl<'a> Portal<'a> {
    /// A client for `target`.
    pub fn new(target: Option<&'a Target>) -> Result<Self, String> {
        let connect = |target| -> Result<_, String> {
            let client = reqwest::Client::builder().timeout(Duration::from_secs(30));
            let client = client.build().map_err(|e| e.to_string())?;
            let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
            Ok((target, client, rt))
        };
        Ok(Self {
            target: target.map(connect).transpose()?,
            owners: RefCell::default(),
        })
    }

    /// Whether there is a portal to ask.
    pub fn is_known(&self) -> bool {
        self.target.is_some()
    }

    /// Where another repository declares the entity `id`, if one does. `name` is this repository's
    /// name in the portal, and `slug` its whole path on its host. `Some(None)` is an entity that
    /// the portal has from somewhere it does not say.
    pub fn holder(
        &self,
        id: &str,
        name: &str,
        slug: Option<&str>,
    ) -> Result<Option<Option<String>>, String> {
        let Some(entity) = self.get(id)? else {
            return Ok(None);
        };
        let place = &entity["fields"]["annotations"]["backstage.io/managed-by-location"];
        let place = place.as_str().and_then(place_of);
        Ok(match place {
            Some(place) if place.is_in(name, slug) => None,
            place => Some(place.map(|p| format!("{}/{}", p.repo, p.path))),
        })
    }

    /// Whether the portal has the group `owner`, whose id there is `id`. Nobody can tell without a
    /// portal, or for a person, whose id is an email that only the organization's files hold.
    pub fn has(&self, owner: &str, id: &str) -> Result<Option<bool>, String> {
        if self.target.is_none() || !owner.starts_with("group:") {
            return Ok(None);
        }
        if let Some(known) = self.owners.borrow().get(id) {
            return Ok(Some(*known));
        }
        let has = self.get(id)?.is_some();
        self.owners.borrow_mut().insert(id.to_owned(), has);
        Ok(Some(has))
    }

    fn get(&self, id: &str) -> Result<Option<Value>, String> {
        let Some((target, client, rt)) = &self.target else {
            return Ok(None);
        };
        let mut url = reqwest::Url::parse(&target.url).map_err(|e| format!("--url: {e}"))?;
        url.path_segments_mut()
            .map_err(|()| "--url: not an address of a portal")?
            .pop_if_empty()
            .extend(["v1", "entities", id]);
        rt.block_on(async {
            let sent = target.request(client.get(url)).send().await;
            let response = sent.map_err(|e| format!("{}: {e}", target.url))?;
            let status = response.status();
            let body: Value = response.json().await.unwrap_or_default();
            match status.as_u16() {
                200 if body["id"].is_string() => Ok(Some(body)),
                404 if body["code"] == "not-found" => Ok(None),
                _ => {
                    let detail = body["detail"].as_str().unwrap_or("not a portal's answer");
                    Err(format!(
                        "the portal cannot say who has {id}: {status}: {detail}"
                    ))
                }
            }
        })
    }
}

/// A file in a repository.
#[derive(Debug, PartialEq)]
struct Place {
    /// The name of a checkout, or the whole path of a repository on its host.
    repo: String,
    is_whole: bool,
    path: String,
}

impl Place {
    fn is_in(&self, name: &str, slug: Option<&str>) -> bool {
        let repo = self.repo.to_lowercase();
        match slug.filter(|_| self.is_whole) {
            Some(slug) => repo == slug.to_lowercase(),
            None => format!("/{repo}").ends_with(&format!("/{}", name.to_lowercase())),
        }
    }
}

/// The file in a location, as `file:web/catalog-info.yaml` or an address on one of the hosts that
/// the connector reads.
fn place_of(location: &str) -> Option<Place> {
    let place = |repo: &[&str], path: &str, is_whole| Place {
        repo: repo.join("/").replace("%20", " "),
        is_whole,
        path: path.trim_start_matches('/').replace("%20", " "),
    };
    if let Some(file) = location.strip_prefix("file:") {
        let (repo, path) = file.split_once('/')?;
        return Some(place(&[repo], path, false));
    }
    let url = reqwest::Url::parse(location.strip_prefix("url:")?).ok()?;
    let parts: Vec<&str> = url.path_segments()?.collect();
    let at = |name: &str| parts.iter().position(|part| *part == name);
    // GitLab, whose repositories are in groups of any depth.
    if let Some(i) = at("-") {
        return Some(place(&parts[..i], &parts.get(i + 3..)?.join("/"), true));
    }
    // Azure DevOps.
    if let Some(i) = at("_git") {
        let (_, path) = url.query_pairs().find(|(key, _)| key == "path")?;
        let repo = [&parts[..i], &[*parts.get(i + 1)?]].concat();
        return Some(place(&repo, &path, true));
    }
    // Bitbucket Data Center, which can be below a path of its own.
    if let Some(i) = at("projects")
        && let [_, project, "repos", repo, "browse", path @ ..] = &parts[i..]
    {
        return Some(place(&[project, repo], &path.join("/"), true));
    }
    match parts.as_slice() {
        // GitHub and Bitbucket Cloud.
        [owner, repo, "blob" | "tree" | "src", _, path @ ..] => {
            Some(place(&[owner, repo], &path.join("/"), true))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::place_of;

    #[test]
    fn a_location_names_the_repository_and_the_file() {
        for (location, repo) in [
            ("file:web/a/b.yaml", "web"),
            (
                "url:https://github.com/acme/web/blob/HEAD/a/b.yaml",
                "acme/web",
            ),
            (
                "url:https://git.example/acme/pay/web/-/blob/HEAD/a/b.yaml",
                "acme/pay/web",
            ),
            (
                "url:https://dev.azure.com/acme/Web%20Shop/_git/web?path=%2Fa%2Fb.yaml",
                "acme/Web Shop/web",
            ),
            (
                "url:https://bitbucket.org/acme/web/src/HEAD/a/b.yaml",
                "acme/web",
            ),
            (
                "url:https://git.example/projects/PAY/repos/web/browse/a/b.yaml",
                "PAY/web",
            ),
        ] {
            let place = place_of(location).unwrap();
            assert_eq!(
                (place.repo.as_str(), place.path.as_str()),
                (repo, "a/b.yaml")
            );
            assert!(place.is_in("Web", None), "{location}");
            assert!(!place.is_in("eb", None), "{location}");
            let other = place.is_in("web", Some("acme/other/web"));
            assert_eq!(other, !place.is_whole, "{location}");
        }
        assert_eq!(place_of("url:https://portal.example/x"), None);
    }
}
