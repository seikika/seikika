//! A cheap hash for looking up a manifest's expressions by their source.
//!
//! Every rule looks its expression up for every entity, so the standard hasher took about 1% of a
//! full recompute. It protects a map whose keys an outsider picks. These keys are the expressions of
//! one manifest, and a poor spread would only slow down the portal of whoever wrote them.

use std::hash::{BuildHasherDefault, Hasher};

pub(crate) type SourceHash = BuildHasherDefault<SourceHasher>;

/// Multiplies and rotates eight bytes at a time.
#[derive(Default)]
pub(crate) struct SourceHasher(u64);

impl SourceHasher {
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl Hasher for SourceHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.add(u64::from_le_bytes(*word));
        }
        let mut last = [0; 8];
        last[..rest.len()].copy_from_slice(rest);
        self.add(u64::from_le_bytes(last));
    }

    /// `str` ends its bytes with this one, so that two strings in a row can't be read as one.
    fn write_u8(&mut self, byte: u8) {
        self.add(byte.into());
    }

    fn finish(&self) -> u64 {
        // The map reads the lowest bits for the place and the highest ones to compare.
        self.0 ^ (self.0 >> 32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::hash::BuildHasher;

    #[test]
    fn sources_that_differ_anywhere_spread() {
        let hash = SourceHash::default();
        let sources: HashSet<String> = (0..1_000)
            .flat_map(|n| {
                [
                    format!("entity.coverage >= {n}"),
                    format!("{n} <= entity.coverage"),
                    format!("entity.f{n} == 'a value that is the same in every one of them'"),
                ]
            })
            .collect();
        let hashes: Vec<u64> = sources.iter().map(|s| hash.hash_one(s)).collect();
        assert_eq!(hashes.iter().collect::<HashSet<_>>().len(), sources.len());
        // No place of 1,024 gets many of the 3,000, as with any good spread.
        let mut places = [0; 1_024];
        for h in &hashes {
            places[(h % 1_024) as usize] += 1;
        }
        assert!(places.iter().max().unwrap() < &16, "{places:?}");
    }
}
