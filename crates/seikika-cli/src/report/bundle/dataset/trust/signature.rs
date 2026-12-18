//! Detached signatures bind the exact component bytes, audience and approved
//! sequence of intermediaries. No reserialization of dataset JSON is necessary.
use super::{Grant, Policy};
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use seikika_identity::PortalId;
use std::collections::{BTreeMap, BTreeSet};

fn decode<const N: usize>(text: &str) -> Result<[u8; N], String> {
    let err = "invalid dataset key or signature encoding";
    if text.len() != 2 * N
        || !text
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(err.into());
    }
    let mut bytes = [0; N];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).map_err(|_| err)?;
    }
    Ok(bytes)
}

fn key(value: &str) -> Result<[u8; 32], String> {
    decode(
        value
            .strip_prefix("ed25519:")
            .ok_or("expected an Ed25519 key")?,
    )
}

fn principal(id: &str) -> Result<(), String> {
    id.parse::<PortalId>()
        .map(|_| ())
        .map_err(|_| "expected a stable portal identity in dataset grants".into())
}

impl Policy {
    /// Validate canonical key encodings and reject aliases for revoked or enrolled keys.
    pub(super) fn enrollment(&self) -> Result<(), String> {
        principal(&self.reader)?;
        if self.grants.is_empty() || !self.grants.keys().eq(self.attestations.keys()) {
            return Err("each dataset grant requires one detached attestation".into());
        }
        let revoked = self
            .revoked_keys
            .iter()
            .map(|s| key(s))
            .collect::<Result<BTreeSet<_>, _>>()?;
        let mut publishers = BTreeMap::new();
        let mut keys = BTreeMap::new();
        for grant in self.grants.values() {
            principal(&grant.publisher)?;
            let public = key(&grant.key)?;
            let issuer = (&grant.publisher, &grant.issuer);
            if revoked.contains(&public)
                || publishers
                    .insert(&grant.publisher, public)
                    .is_some_and(|old| old != public)
                || keys.insert(public, issuer).is_some_and(|old| old != issuer)
            {
                return Err("revoked or conflicting dataset publisher key".into());
            }
        }
        Ok(())
    }

    /// Verify the reader and every enrolled ancestor on the component route.
    pub(super) fn verify(
        &self,
        grant: &Grant,
        path: &str,
        digest: &str,
        clock: u64,
    ) -> Result<u64, String> {
        let statement = self
            .attestations
            .get(path)
            .ok_or("missing dataset attestation")?;
        if clock >= statement.expires_at {
            return Err("expired dataset attestation".into());
        }
        let mut route = Vec::new();
        for (slash, _) in path.match_indices('/') {
            route.push(&self.grant(&path[..slash])?.publisher);
        }
        let message = serde_json::to_vec(&(
            "seikika.dataset-attestation/1",
            digest,
            path,
            &grant.publisher,
            &self.reader,
            route,
            statement.expires_at,
        ))
        .map_err(|e| e.to_string())?;
        UnparsedPublicKey::new(&ED25519, key(&grant.key)?)
            .verify(&message, &decode::<64>(&statement.signature)?)
            .map_err(|_| "invalid dataset publisher signature, audience or forwarding route")?;
        Ok(statement.expires_at)
    }
}
