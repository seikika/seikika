//! Addresses in a source host, as a template writes them.

use url::Url;

/// A file or directory of a repository, by the address a person sees in the source host.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Location {
    /// `https://github.com`, with a port when it has one.
    pub origin: String,
    pub host: String,
    /// An account, or a path of groups.
    pub owner: String,
    pub repository: String,
    /// The branch, tag or commit. `None` is the default branch.
    pub reference: Option<String>,
    /// With forward slashes, and empty for the root.
    pub path: String,
}

impl Location {
    /// Read `https://host/owner/repository[/tree|blob|raw|edit/ref[/path]]`. The owner can be a path
    /// of groups, as in GitLab.
    pub fn parse(url: &str) -> Result<Location, String> {
        let bad = || format!("{url} does not name a repository, or a file or directory in one");
        let parsed = Url::parse(url).map_err(|_| bad())?;
        if !matches!(parsed.scheme(), "https" | "http") || !parsed.username().is_empty() {
            return Err(bad());
        }
        let mut parts = Vec::new();
        for part in parsed.path_segments().ok_or_else(bad)? {
            let part = decode(part);
            if !part.is_empty() {
                parts.push(part);
            }
        }
        // GitLab puts `/-/` after the name, which can be a path of groups there.
        let form = |part: &String| ["tree", "blob", "raw", "edit"].contains(&part.as_str());
        let named = parts.iter().skip(2).position(|p| p == "-" || form(p));
        let mut rest = parts.split_off(named.map_or(parts.len(), |at| at + 2));
        if rest.first().is_some_and(|part| part == "-") {
            rest.remove(0);
        }
        let (Some(repository), false) = (parts.pop(), parts.is_empty()) else {
            return Err(bad());
        };
        let owner = parts.join("/");
        let mut rest = rest.into_iter();
        let (reference, path) = match rest.next() {
            None => (None, String::new()),
            Some(part) if form(&part) => (rest.next(), rest.collect::<Vec<_>>().join("/")),
            Some(_) => return Err(bad()),
        };
        let host = parsed[url::Position::BeforeHost..url::Position::AfterPort].to_owned();
        Ok(Location {
            origin: format!("{}://{host}", parsed.scheme()),
            host,
            owner,
            repository: repository.trim_end_matches(".git").to_owned(),
            reference,
            path,
        })
    }

    pub fn slug(&self) -> String {
        format!("{}/{}", self.owner, self.repository)
    }
}

fn decode(segment: &str) -> String {
    // `form_urlencoded` reads `+` as a space, which a path does not.
    let pair = format!("k={}", segment.replace('+', "%2B").replace('&', "%26"));
    url::form_urlencoded::parse(pair.as_bytes())
        .next()
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default()
}

pub fn is_absolute(address: &str) -> bool {
    Url::parse(address).is_ok()
}

/// Resolve an address in a template against the address it is read from. One that starts with a slash
/// starts at the root of the repository.
pub fn resolve(address: &str, base: &str) -> Result<String, String> {
    if is_absolute(address) {
        return Ok(address.to_owned());
    }
    let bad = |e: url::ParseError| format!("{address} cannot be read from {base}: {e}");
    let mut base = Url::parse(base).map_err(bad)?;
    if base.path().contains("/_git/") {
        // Azure DevOps names the file in the query.
        let file = base.query_pairs().find(|(key, _)| key == "path");
        let file = file.map_or_else(|| "/".to_owned(), |(_, path)| path.into_owned());
        let file = Url::parse(&format!("https://a.example{file}")).and_then(|u| u.join(address));
        let file = file.map_err(bad)?.path().to_owned();
        let others: Vec<(String, String)> = base.query_pairs().into_owned().collect();
        let others = others.iter().filter(|(key, _)| key != "path");
        base.query_pairs_mut()
            .clear()
            .extend_pairs(others)
            .append_pair("path", &file);
        return Ok(base.into());
    }
    if address.starts_with('/') {
        // Everything up to the branch: `/owner/repository/tree/ref`, or GitLab's `/-/tree/ref`.
        let segments: Vec<&str> = base.path_segments().into_iter().flatten().collect();
        let mut named = segments.iter().skip(2);
        let kept = named.position(|s| ["tree", "blob", "raw", "edit", "src"].contains(s));
        // Gitea says what the name after it is: `/src/branch/main`.
        let kept = kept.map_or(2, |at| match segments.get(at + 2..at + 4) {
            Some(["src", "branch" | "tag" | "commit"]) => at + 5,
            _ => at + 4,
        });
        let kept = kept.min(segments.len());
        let root = format!("/{}{address}", segments[..kept].join("/"));
        base.set_path(&root);
        return Ok(base.into());
    }
    base.join(address).map(String::from).map_err(bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_resolve_as_backstage_resolves_them() {
        let base = "https://github.com/acme/templates/tree/v1/node/";
        for (address, expected) in [
            (
                "./skeleton",
                "https://github.com/acme/templates/tree/v1/node/skeleton",
            ),
            (
                "../shared",
                "https://github.com/acme/templates/tree/v1/shared",
            ),
            (
                "/shared",
                "https://github.com/acme/templates/tree/v1/shared",
            ),
            ("https://github.com/a/b", "https://github.com/a/b"),
        ] {
            assert_eq!(resolve(address, base).unwrap(), expected);
        }
        let gitea = "https://gitea.example/acme/src/src/branch/main/";
        assert_eq!(
            resolve("/catalog-info.yaml", gitea).unwrap(),
            "https://gitea.example/acme/src/src/branch/main/catalog-info.yaml"
        );
    }

    #[test]
    fn azure_names_the_file_in_the_query() {
        assert_eq!(
            resolve(
                "/catalog-info.yaml",
                "https://dev.azure.com/acme/p/_git/ledger"
            )
            .unwrap(),
            "https://dev.azure.com/acme/p/_git/ledger?path=%2Fcatalog-info.yaml"
        );
    }

    #[test]
    fn a_location_names_the_repository_the_ref_and_the_path() {
        let read = Location::parse("https://github.com/acme/t/tree/v1/a%20b/c%2B+d/").unwrap();
        assert_eq!(
            (read.slug().as_str(), read.path.as_str()),
            ("acme/t", "a b/c++d")
        );
        assert_eq!(read.reference.as_deref(), Some("v1"));
        let root = Location::parse("https://ghe.acme.dev:8443/acme/t.git").unwrap();
        assert_eq!(
            (root.host.as_str(), root.repository.as_str()),
            ("ghe.acme.dev:8443", "t")
        );
        assert_eq!(root.reference, None);
        let nested = "https://gitlab.com/a/b/c/-/blob/main/x/y.yaml?ref_type=heads";
        let nested = Location::parse(nested).unwrap();
        assert_eq!(
            (nested.slug().as_str(), nested.path.as_str()),
            ("a/b/c", "x/y.yaml")
        );
        assert_eq!(nested.reference.as_deref(), Some("main"));
        for bad in [
            "https://github.com/acme",
            "file:///etc/passwd",
            "https://u:p@github.com/a/b",
            "https://gitlab.com/a/b/-/issues/1",
        ] {
            assert!(Location::parse(bad).is_err(), "{bad}");
        }
    }
}
