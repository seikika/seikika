//! Small base64 decoder (URL-safe or standard) so remote backends need no extra crate.

use crate::error::SecretError;

/// Decode standard or URL-safe base64, accepting omitted padding.
///
/// Returns an error for invalid characters, a length that cannot be padded,
/// or `=` that is not a suffix of one or two padding characters (RFC 4648).
pub fn decode(s: &str) -> Result<Vec<u8>, SecretError> {
    let s = s.replace('-', "+").replace('_', "/");
    if s.len() % 4 == 1 {
        return Err(SecretError::backend("b64", "invalid base64 length"));
    }
    let padded = match s.len() % 4 {
        2 => format!("{s}=="),
        3 => format!("{s}="),
        _ => s,
    };
    decode_standard(&padded)
}

fn decode_standard(input: &str) -> Result<Vec<u8>, SecretError> {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            b'=' => Some(0),
            _ => None,
        }
    }
    let bytes = input.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return Err(SecretError::backend("b64", "invalid base64 length"));
    }
    if let Some(pos) = input.find('=') {
        let pad = &input[pos..];
        if pad.len() > 2 || !pad.bytes().all(|byte| byte == b'=') {
            return Err(SecretError::backend("b64", "invalid base64 padding"));
        }
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks(4) {
        let (a, b, c, d) = (
            val(chunk[0]).ok_or_else(|| SecretError::backend("b64", "invalid base64"))?,
            val(chunk[1]).ok_or_else(|| SecretError::backend("b64", "invalid base64"))?,
            val(chunk[2]).ok_or_else(|| SecretError::backend("b64", "invalid base64"))?,
            val(chunk[3]).ok_or_else(|| SecretError::backend("b64", "invalid base64"))?,
        );
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            out.push((b << 4) | (c >> 2));
        }
        if chunk[3] != b'=' {
            out.push((c << 6) | d);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn rejects_padding_that_is_not_a_valid_suffix() {
        // RFC 4648: padding is only a suffix of one or two '=', and a quantum
        // needs at least two data characters. "T===" is three padding characters.
        assert!(decode("T===").is_err());
        assert!(decode("T=Q=").is_err());
        assert!(decode("TQ=A").is_err());
    }

    #[test]
    fn decodes_standard_and_url_safe_with_optional_padding() {
        assert_eq!(decode("TQ==").unwrap(), b"M");
        assert_eq!(decode("TQ").unwrap(), b"M");
        assert_eq!(decode("-_8").unwrap(), vec![0xfb, 0xff]);
        assert_eq!(decode("-_8=").unwrap(), vec![0xfb, 0xff]);
    }
}
