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

    /// Where another repository than `repo` declares the entity `id`, if one does. `Some(None)`
    /// is an entity that the portal has from somewhere it does not say.
    pub fn holder(&self, id: &str, repo: &str) -> Result<Option<Option<String>>, String> {
        let Some(entity) = self.get(id)? else {
            return Ok(None);
        };
        let place = &entity["fields"]["annotations"]["backstage.io/managed-by-location"];
        let place = place.as_str().and_then(place_of);
        let own = |place: &String| {
            let holder = place.split('/').next().unwrap_or_default();
            holder.eq_ignore_ascii_case(repo)
        };
        Ok((!place.as_ref().is_some_and(own)).then_some(place))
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

/// The repository and path in a location, as `file:web/catalog-info.yaml` or an address on GitHub.
fn place_of(location: &str) -> Option<String> {
    if let Some(place) = location.strip_prefix("file:") {
        return Some(place.to_owned());
    }
    let url = reqwest::Url::parse(location.strip_prefix("url:")?).ok()?;
    let parts: Vec<&str> = url.path_segments()?.collect();
    let [_, repo, "blob" | "tree", _, path @ ..] = parts.as_slice() else {
        return None;
    };
    Some(format!("{repo}/{}", path.join("/")))
}

#[cfg(test)]
mod tests {
    use super::place_of;

    #[test]
    fn a_location_names_the_repository_and_the_file() {
        for (location, place) in [
            ("file:web/a/b.yaml", Some("web/a/b.yaml")),
            (
                "url:https://github.com/acme/web/blob/HEAD/a/b.yaml",
                Some("web/a/b.yaml"),
            ),
            ("url:https://portal.example/x", None),
        ] {
            assert_eq!(place_of(location).as_deref(), place, "{location}");
        }
    }
}
