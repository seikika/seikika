//! Single signature DSSE profile. Trust comes only from the caller's key.
use crate::{
    measurement::{Object, single_object},
    valid_digest,
};
use alloc::{boxed::Box, format, string::String, vec::Vec};
type Result<T> = core::result::Result<T, Box<dyn core::error::Error>>;
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::{
    rand::SystemRandom,
    signature::{self, Ed25519KeyPair, KeyPair},
};
use serde::{Deserialize, Serialize};

const TYPE: &str = "application/vnd.in-toto+json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    #[serde(rename = "payloadType")]
    payload_type: String,
    payload: String,
    #[serde(deserialize_with = "single_object")]
    signatures: [Signature; 1],
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Signature {
    sig: String,
}

fn pae(payload: &[u8]) -> Vec<u8> {
    let mut message = format!("DSSEv1 {} {TYPE} {} ", TYPE.len(), payload.len()).into_bytes();
    message.extend_from_slice(payload);
    message
}
/// Generate PKCS#8 bytes and the lowercase public key.
pub fn keygen() -> Result<(Vec<u8>, String)> {
    let bytes = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
        .map_err(|_| "key generation failed")?;
    let pair = Ed25519KeyPair::from_pkcs8(bytes.as_ref()).map_err(|_| "invalid private key")?;
    Ok((
        bytes.as_ref().to_vec(),
        hex::encode(pair.public_key().as_ref()),
    ))
}

/// Produce an envelope over the exact statement bytes.
pub fn sign(private: &[u8], payload: &[u8]) -> Result<(Vec<u8>, String)> {
    let pair = Ed25519KeyPair::from_pkcs8(private).map_err(|_| "invalid private key")?;
    let sig = STANDARD.encode(pair.sign(&pae(payload)));
    let envelope = Envelope {
        payload_type: TYPE.into(),
        payload: STANDARD.encode(payload),
        signatures: [Signature { sig }],
    };
    Ok((
        serde_json::to_vec_pretty(&envelope)?,
        hex::encode(pair.public_key().as_ref()),
    ))
}

/// Verify the signature using a caller-selected key before decoding the statement.
pub fn open(key: &str, bytes: &[u8]) -> Result<Vec<u8>> {
    if !valid_digest(key) {
        return Err("expected a 32-byte lowercase hexadecimal Ed25519 public key".into());
    }
    let Object(envelope): Object<Envelope> = serde_json::from_slice(bytes)?;
    if envelope.payload_type != TYPE {
        return Err("incorrect payload type".into());
    }
    let payload = STANDARD.decode(envelope.payload)?;
    signature::UnparsedPublicKey::new(&signature::ED25519, hex::decode(key)?)
        .verify(
            &pae(&payload),
            &STANDARD.decode(&envelope.signatures[0].sig)?,
        )
        .map_err(|_| "signature verification failed")?;
    Ok(payload)
}
