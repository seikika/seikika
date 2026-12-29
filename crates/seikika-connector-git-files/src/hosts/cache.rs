//! What a host answered, kept in memory for as long as it stays true.

use super::Listing;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Most memory the answers take, in bytes.
const MAX: usize = 64 << 20;
/// What an entry takes besides its content, roughly.
const ENTRY: usize = 256;
/// The fewest answers of a repository worth one more request to keep.
const WORTH: usize = 3;

/// What is known of a file.
#[derive(Debug, Clone)]
pub enum Kept {
    Missing,
    Bytes(Arc<[u8]>),
    /// It has more bytes than this.
    Over(u64),
}

impl Kept {
    /// Whether this answers a reader who takes at most `limit` bytes.
    pub fn answers(&self, limit: u64) -> bool {
        match self {
            Kept::Over(over) => limit <= *over,
            Kept::Missing | Kept::Bytes(_) => true,
        }
    }

    fn size(&self) -> usize {
        match self {
            Kept::Bytes(bytes) => bytes.len(),
            Kept::Missing | Kept::Over(_) => 0,
        }
    }
}

/// What an answer is about: a repository, a commit or `blob`, and a path, folder or blob id.
type Key = (String, String, String);

const BLOB: &str = "blob";

/// Answers by what cannot change: a commit and a path, or a file's content id.
#[derive(Default)]
pub struct Cache {
    files: BTreeMap<Key, (Kept, u64)>,
    listings: BTreeMap<Key, (Arc<Listing>, u64)>,
    /// The last commit read of each repository.
    last: BTreeMap<String, String>,
    size: usize,
    clock: u64,
}

fn key(repo: &str, at: &str, path: &str) -> Key {
    (repo.to_owned(), at.to_owned(), path.to_owned())
}

fn weight(listing: &Listing) -> usize {
    let names = listing.files.iter();
    names
        .map(|(path, id)| path.len() + id.as_ref().map_or(0, String::len) + ENTRY / 4)
        .sum()
}

impl Cache {
    /// The key of a file's content: its id when a listing of this commit gives one.
    fn content(&self, repo: &str, head: &str, path: &str) -> Key {
        // The listings whose folder holds the path: the repository's, and each folder's above it.
        let folders = std::iter::once("").chain(path.match_indices('/').map(|(at, _)| &path[..at]));
        for dir in folders {
            if let Some((listing, _)) = self.listings.get(&key(repo, head, dir))
                && let Some(Some(id)) = listing.files.get(path)
            {
                return key(repo, BLOB, id);
            }
        }
        key(repo, head, path)
    }

    /// What is known of a file at a commit.
    pub fn file(&mut self, repo: &str, head: &str, path: &str) -> Option<Kept> {
        let key = self.content(repo, head, path);
        self.clock += 1;
        let (kept, used) = self.files.get_mut(&key)?;
        *used = self.clock;
        Some(kept.clone())
    }

    /// Keep what was read of a file at a commit.
    pub fn keep_file(&mut self, repo: &str, head: &str, path: &str, kept: Kept) {
        let key = self.content(repo, head, path);
        self.last.insert(repo.to_owned(), head.to_owned());
        self.clock += 1;
        self.size += kept.size() + ENTRY;
        if let Some((old, _)) = self.files.insert(key, (kept, self.clock)) {
            self.size -= old.size() + ENTRY;
        }
        self.shrink();
    }

    /// What is known of the files under a folder at a commit.
    pub fn listing(&mut self, repo: &str, head: &str, dir: &str) -> Option<Arc<Listing>> {
        self.clock += 1;
        let (listing, used) = self.listings.get_mut(&key(repo, head, dir))?;
        *used = self.clock;
        Some(listing.clone())
    }

    /// Keep the files under a folder at a commit.
    pub fn keep_listing(&mut self, repo: &str, head: &str, dir: &str, listing: Arc<Listing>) {
        self.last.insert(repo.to_owned(), head.to_owned());
        self.clock += 1;
        self.size += weight(&listing);
        let at = key(repo, head, dir);
        if let Some((old, _)) = self.listings.insert(at, (listing, self.clock)) {
            self.size -= weight(&old);
        }
        self.shrink();
    }

    /// Forget what was used longest ago, down to three quarters, once there is too much.
    fn shrink(&mut self) {
        if self.size <= MAX {
            return;
        }
        let files = self.files.iter().map(|(k, (_, used))| (*used, true, k));
        let listings = self.listings.iter().map(|(k, (_, used))| (*used, false, k));
        let all: BTreeSet<_> = files.chain(listings).collect();
        let old: Vec<(bool, Key)> = all
            .into_iter()
            .map(|(_, file, key)| (file, key.clone()))
            .collect();
        for (file, key) in old {
            if self.size <= MAX / 4 * 3 {
                break;
            }
            if file {
                let (kept, _) = self.files.remove(&key).expect("listed above");
                self.size -= kept.size() + ENTRY;
            } else {
                let (listing, _) = self.listings.remove(&key).expect("listed above");
                self.size -= weight(&listing);
            }
        }
    }

    /// The commit whose answers are worth carrying to `head`, if there are enough of them.
    pub fn worth_carrying(&self, repo: &str, head: &str) -> Option<String> {
        let before = self.last.get(repo).filter(|before| *before != head)?;
        let files = self.files.keys().filter(|k| k.0 == repo && k.1 == *before);
        let listings = self.listings.keys();
        let listings = listings.filter(|k| k.0 == repo && k.1 == *before);
        (files.count() + listings.count() >= WORTH).then(|| before.clone())
    }

    /// Answers about `before` that also hold for `head`, given the paths that `changed` between
    /// them and whether each changed only in content. Without them, nothing is carried.
    pub fn carry(
        &mut self,
        repo: &str,
        before: &str,
        head: &str,
        changed: Option<&BTreeMap<String, bool>>,
    ) {
        let Some(changed) = changed else {
            return;
        };
        let of = |k: &Key| k.0 == repo && k.1 == before;
        let files: Vec<Key> = self.files.keys().filter(|k| of(k)).cloned().collect();
        for old in files {
            let (kept, _) = self.files.remove(&old).expect("listed above");
            self.size -= kept.size() + ENTRY;
            if !changed.contains_key(&old.2) {
                self.keep_file(repo, head, &old.2, kept);
            }
        }
        let same_paths = changed.values().all(|content_only| *content_only);
        let listings: Vec<Key> = self.listings.keys().filter(|k| of(k)).cloned().collect();
        for old in listings {
            let (listing, _) = self.listings.remove(&old).expect("listed above");
            self.size -= weight(&listing);
            if same_paths {
                self.keep_listing(repo, head, &old.2, listing);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(text: &str) -> Kept {
        Kept::Bytes(text.as_bytes().into())
    }

    fn listing(files: &[(&str, Option<&str>)]) -> Arc<Listing> {
        let files = files.iter();
        Arc::new(Listing {
            files: files
                .map(|(path, id)| ((*path).to_owned(), id.map(str::to_owned)))
                .collect(),
            partial: false,
        })
    }

    #[test]
    fn a_file_with_a_known_id_is_kept_across_commits() {
        let mut cache = Cache::default();
        cache.keep_listing("r", "one", "docs", listing(&[("docs/a.md", Some("x"))]));
        cache.keep_file("r", "one", "docs/a.md", bytes("a"));
        cache.keep_file("r", "one", "catalog-info.yaml", bytes("c"));
        assert!(cache.file("r", "two", "docs/a.md").is_none());
        cache.keep_listing("r", "two", "docs", listing(&[("docs/a.md", Some("x"))]));
        assert!(cache.file("r", "two", "docs/a.md").is_some());
        assert!(cache.file("r", "two", "catalog-info.yaml").is_none());
        assert!(cache.file("other", "two", "docs/a.md").is_none());
    }

    #[test]
    fn only_what_a_commit_left_alone_is_carried_to_it() {
        let mut cache = Cache::default();
        cache.keep_file("r", "one", "a", bytes("a"));
        cache.keep_file("r", "one", "b", bytes("b"));
        assert_eq!(cache.worth_carrying("r", "two"), None, "too little");
        cache.keep_file("r", "one", "absent", Kept::Missing);
        cache.keep_listing("r", "one", "docs", listing(&[]));
        assert_eq!(cache.worth_carrying("r", "one"), None, "no new commit");
        assert_eq!(cache.worth_carrying("r", "two").as_deref(), Some("one"));
        cache.carry("r", "one", "two", Some(&[("b".to_owned(), true)].into()));
        assert!(cache.file("r", "two", "a").is_some());
        assert!(cache.file("r", "two", "absent").is_some());
        assert!(cache.file("r", "two", "b").is_none());
        assert!(cache.listing("r", "two", "docs").is_some());
        // A file that came or went changes folders.
        cache.carry("r", "two", "three", Some(&[("c".to_owned(), false)].into()));
        assert!(cache.file("r", "three", "a").is_some());
        assert!(cache.listing("r", "three", "docs").is_none());
        cache.carry("r", "three", "four", None);
        assert!(cache.file("r", "four", "a").is_none());
    }

    #[test]
    fn memory_is_bounded_and_the_oldest_goes_first() {
        let mut cache = Cache::default();
        let big = "x".repeat(MAX / 8);
        for n in 0..20 {
            cache.keep_file("r", "one", &format!("f{n}"), bytes(&big));
            assert!(cache.file("r", "one", "f0").is_some(), "used all the time");
            assert!(cache.size <= MAX);
        }
        assert!(cache.file("r", "one", "f1").is_none());
        assert!(cache.file("r", "one", "f19").is_some());
        cache.keep_file("r", "one", "f19", Kept::Missing);
        let all: Vec<Key> = cache.files.keys().cloned().collect();
        let left: usize = all.iter().map(|k| cache.files[k].0.size() + ENTRY).sum();
        assert_eq!(cache.size, left);
    }
}
