//! Resolve reader-facing branding from the viewing portal's manifest.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path};

const MAX_BYTES: u64 = 256 * 1024;
const MAX_DIMENSION: u32 = 2048;

/// The two optional branding settings under `portal.branding`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Branding {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip)]
    resolved_logo: Option<Logo>,
}

#[derive(Debug, Clone)]
struct Logo {
    data_url: String,
    digest: [u8; 32],
}

/// Branding in a portable report. The logo contains its bytes, independent of the manifest path.
#[derive(Serialize)]
pub struct ReportBranding<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    logo: Option<&'a str>,
}

impl Branding {
    pub(crate) fn resolve_logo(&mut self, root: &Path) -> Result<(), String> {
        if let Some(path) = self.logo.as_deref() {
            self.resolved_logo =
                Some(load_logo(root, path).map_err(|err| format!("{path}: {err}"))?);
        }
        Ok(())
    }

    /// Publish resolved branding only when there is something to display.
    pub fn report(&self) -> Option<ReportBranding<'_>> {
        let color = self.color.as_deref();
        let logo = self
            .resolved_logo
            .as_ref()
            .map(|logo| logo.data_url.as_str());
        (color.is_some() || logo.is_some()).then_some(ReportBranding { color, logo })
    }

    /// The immutable bytes loaded with the manifest. A report ETag also covers this digest.
    pub fn logo_digest(&self) -> Option<&[u8; 32]> {
        self.resolved_logo.as_ref().map(|logo| &logo.digest)
    }
}

fn load_logo(root: &Path, name: &str) -> Result<Logo, String> {
    let path = Path::new(name);
    if name.contains(['\\', ':'])
        || path.components().any(|part| {
            matches!(
                part,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err("choose a logo file inside the portal directory".into());
    }
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let file = root.join(path).canonicalize().map_err(|e| e.to_string())?;
    if !file.starts_with(&root) || !file.is_file() {
        return Err("choose a regular logo file inside the portal directory".into());
    }
    let mut bytes = Vec::new();
    File::open(file)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("the logo must be no larger than 256 KiB".into());
    }
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default();
    let (media, dimensions) = match extension.to_ascii_lowercase().as_str() {
        "png" => ("image/png", png_dimensions(&bytes)),
        "webp" => ("image/webp", webp_dimensions(&bytes)),
        _ => return Err("choose a PNG or WebP logo".into()),
    };
    let Some((width, height)) = dimensions else {
        return Err("choose a PNG or WebP file that contains image data".into());
    };
    if !(1..=MAX_DIMENSION).contains(&width) || !(1..=MAX_DIMENSION).contains(&height) {
        return Err(format!(
            "logo dimensions must be between 1 and {MAX_DIMENSION} pixels"
        ));
    }
    Ok(Logo {
        data_url: format!("data:{media};base64,{}", STANDARD.encode(&bytes)),
        digest: Sha256::digest(&bytes).into(),
    })
}

fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR")
        || !bytes.ends_with(b"\0\0\0\0IEND\xaeB`\x82")
    {
        return None;
    }
    let dimensions = (
        u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?),
        u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?),
    );
    let mut chunks = bytes.get(8..)?;
    let mut has_image = false;
    loop {
        let length = u32::from_be_bytes(chunks.get(..4)?.try_into().ok()?) as usize;
        let kind = chunks.get(4..8)?;
        chunks = chunks.get(12usize.checked_add(length)?..)?; // length, kind, data, CRC
        has_image |= kind == b"IDAT" && length > 0;
        if kind == b"IEND" {
            return (has_image && chunks.is_empty()).then_some(dimensions);
        }
    }
}

// The first WebP chunk describes the frame or, for extended WebP, its containing canvas.
fn webp_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let [
        b'R',
        b'I',
        b'F',
        b'F',
        a,
        b,
        c,
        d,
        b'W',
        b'E',
        b'B',
        b'P',
        chunks @ ..,
    ] = bytes
    else {
        return None;
    };
    if u32::from_le_bytes([*a, *b, *c, *d]) as usize != bytes.len() - 8 {
        return None;
    }
    let (kind, data, mut rest) = webp_chunk(chunks)?;
    if let (b"VP8X", [_, _, _, _, a, b, c, d, e, f]) = (kind, data) {
        let canvas = (
            u32::from_le_bytes([*a, *b, *c, 0]) + 1,
            u32::from_le_bytes([*d, *e, *f, 0]) + 1,
        );
        while let Some((kind, frame, tail)) = webp_chunk(rest) {
            if webp_frame(kind, frame).is_some() {
                return Some(canvas);
            }
            if kind == b"ANMF" && webp_animation_frame(frame.get(16..)?).is_some() {
                return Some(canvas);
            }
            rest = tail;
        }
        return None;
    }
    webp_frame(kind, data)
}

fn webp_chunk(bytes: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let size = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize;
    let end = 8usize.checked_add(size)?;
    Some((
        bytes.get(..4)?,
        bytes.get(8..end)?,
        bytes.get(end.checked_add(size % 2)?..)?,
    ))
}

fn webp_animation_frame(mut bytes: &[u8]) -> Option<(u32, u32)> {
    while let Some((kind, frame, rest)) = webp_chunk(bytes) {
        if let Some(dimensions) = webp_frame(kind, frame) {
            return Some(dimensions);
        }
        bytes = rest;
    }
    None
}

fn webp_frame(kind: &[u8], frame: &[u8]) -> Option<(u32, u32)> {
    match (kind, frame) {
        (b"VP8L", [0x2f, a, b, c, d, _, ..]) => {
            let packed = u32::from_le_bytes([*a, *b, *c, *d]);
            Some(((packed & 0x3fff) + 1, ((packed >> 14) & 0x3fff) + 1))
        }
        (b"VP8 ", [_, _, _, 0x9d, 0x01, 0x2a, a, b, c, d, _, ..]) => Some((
            u32::from(u16::from_le_bytes([*a, *b]) & 0x3fff),
            u32::from(u16::from_le_bytes([*c, *d]) & 0x3fff),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::fs;

    // Tiny 3×2 rasters exercise the file formats independently of browser decoder behavior.
    const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAMAAAACCAIAAAASFvFNAAAAFUlEQVR4nGNkZGJmYGBgYGBgYoABAACmAAoB3mgvAAAAAElFTkSuQmCC";
    const WEBPS: &[&str] = &[
        "UklGRiQAAABXRUJQVlA4IBgAAAAwAQCdASoDAAIAAUAmJaQAA3AA/v0gUAA=",
        "UklGRh4AAABXRUJQVlA4TBEAAAAvAkAAEAdQlCK0pYeBiOh/AAA=",
        "UklGRlIAAABXRUJQVlA4WAoAAAAQAAAAAgAAAQAAQUxQSAcAAAAAh4eHh4eHAFZQOCAkAAAAUAEAnQEqAwACAAFAJiUAToAoAAD++xnIq9XmVfOHdnnZGAAA",
        "UklGRooAAABXRUJQVlA4WAoAAAACAAAAAgAAAQAAQU5JTQYAAAAAAAAAAABBTk1GLAAAAAAAAAAAAAIAAAEAAGQAAAJWUDhMFAAAAC8CQAAAB1CBVAggAAqa/seIiP4HQU5NRioAAAAAAAAAAAACAAABAABkAAAAVlA4TBEAAAAvAkAAAAfQ/f73t/+BiOh/AAA=",
    ];

    fn source(root: &Path, branding: Value) -> crate::Source {
        let document = json!({
            "apiVersion": "seikika.com/v1alpha1",
            "portal": {"name": "demo", "owner": "group:operators", "seikika": "0.9", "branding": branding},
            "kinds": [{"name": "Service", "identityFrom": ["native"], "sources": {"default": ["native"]}, "fields": {}}],
        });
        let manifest_path = root.join("seikika.json");
        fs::write(&manifest_path, document.to_string()).unwrap();
        crate::load::load(&manifest_path).unwrap()
    }

    #[test]
    fn logo_bytes_are_resolved_but_the_manifest_keeps_its_configured_path() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = STANDARD.decode(PNG).unwrap();
        fs::write(dir.path().join("logo.PNG"), &bytes).unwrap();
        let config = json!({"logo": "logo.PNG", "color": "#635BFF"});
        let (manifest, errors) = crate::validate_source(&source(dir.path(), config.clone()));
        assert!(errors.is_empty(), "{errors:?}");
        let branding = manifest.unwrap().portal.branding.unwrap();
        assert_eq!(json!(branding), config);
        assert_eq!(
            json!(branding.report()),
            json!({"logo": format!("data:image/png;base64,{PNG}"), "color": "#635BFF"})
        );
        assert_eq!(
            branding.logo_digest().unwrap().as_slice(),
            Sha256::digest(bytes).as_slice()
        );
        let (manifest, errors) =
            crate::validate_source(&source(dir.path(), json!({"color": "#FFFFFF"})));
        assert!(errors.is_empty(), "{errors:?}");
        let color_only = manifest.unwrap().portal.branding.unwrap();
        assert_eq!(json!(color_only.report()), json!({"color": "#FFFFFF"}));
        assert!(color_only.logo_digest().is_none());
    }

    #[test]
    fn webp_requires_image_chunks_and_handles_each_frame_layout() {
        let dir = tempfile::tempdir().unwrap();
        for encoded in WEBPS {
            let bytes = STANDARD.decode(encoded).unwrap();
            assert_eq!(webp_dimensions(&bytes), Some((3, 2)));
            fs::write(dir.path().join("logo.webp"), bytes).unwrap();
            assert_eq!(
                load_logo(dir.path(), "logo.webp").unwrap().data_url,
                format!("data:image/webp;base64,{encoded}")
            );
            assert_eq!(
                webp_dimensions(&STANDARD.decode(encoded).unwrap()[..20]),
                None
            );
        }
        let mut header = STANDARD.decode(WEBPS[2]).unwrap();
        header.truncate(30);
        header[4..8].copy_from_slice(&22u32.to_le_bytes());
        assert_eq!(webp_dimensions(&header), None);
        assert_eq!(webp_dimensions(b"not a RIFF file"), None);
        assert_eq!(webp_animation_frame(b"ALPH\x01\0\0\0\0\0"), None);
    }

    #[test]
    fn invalid_paths_and_sizes_produce_a_diagnostic_at_the_logo_setting() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("directory.png")).unwrap();
        fs::write(dir.path().join("other.gif"), b"animation").unwrap();
        assert_eq!(
            load_logo(dir.path(), "other.gif").unwrap_err(),
            "choose a PNG or WebP logo"
        );
        let mut oversized = STANDARD.decode(PNG).unwrap();
        oversized[16..20].copy_from_slice(&(MAX_DIMENSION + 1).to_be_bytes());
        for (name, bytes, explanation) in [
            ("../logo.png", None, "inside the portal directory"),
            ("missing.png", None, "missing.png"),
            ("directory.png", None, "choose a regular logo file"),
            ("oversized.png", Some(oversized), "logo dimensions"),
            (
                "large.png",
                Some(vec![0; MAX_BYTES as usize + 1]),
                "256 KiB",
            ),
            (
                "bad.png",
                Some(b"not PNG".to_vec()),
                "file that contains image data",
            ),
        ] {
            if let Some(bytes) = bytes {
                fs::write(dir.path().join(name), bytes).unwrap();
            }
            let (_, errors) = crate::validate_source(&source(dir.path(), json!({"logo": name})));
            assert!(
                errors
                    .iter()
                    .any(|error| error.path == "/portal/branding/logo"
                        && error.message.contains(explanation)),
                "{errors:?}"
            );
        }
    }
}
