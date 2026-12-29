//! The manifest a command works with: typed, and with its lapsed waivers marked.

use seikika_model::Manifest;
use sha2::{Digest, Sha256};
use std::path::Path;

/// The SHA-256 of `bytes` in lowercase hex, as pins and digests are written.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The typed manifest of a loaded source, or its diagnostics (each naming the file it is in).
pub fn manifest_from(src: &seikika_model::Source) -> Result<Manifest, String> {
    let (m, errors) = seikika_model::validate_source(src);
    match m {
        Some(mut m) if errors.is_empty() => {
            mark_lapsed(&mut m, &src.root, &seikika_derive::utc_ymd_today());
            // Once per process: a command can load the manifest more than once.
            static WARNED: std::sync::Mutex<std::collections::BTreeSet<String>> =
                std::sync::Mutex::new(std::collections::BTreeSet::new());
            for w in &m.waivers {
                if let Some(why) = &w.lapsed {
                    let line = format!(
                        "WARN waiver for {}/{} on {} ({}) no longer applies: {why}",
                        w.scorecard, w.rule, w.entity, w.decision
                    );
                    if WARNED.lock().map_or(true, |mut s| s.insert(line.clone())) {
                        eprintln!("{line}");
                    }
                }
            }
            Ok(m)
        }
        _ => Err(errors
            .iter()
            .map(|d| format!("ERROR {d}"))
            .collect::<Vec<_>>()
            .join("\n")),
    }
}

/// Mark each waiver that no longer holds: past its `expires` day, or a file in `until` no longer
/// has its pinned SHA-256 (D01M8Z2FXGPT86NTKBEAVKGYMW1). A lapsed waiver waives nothing, so the
/// rule fails again and the ratchet asks for a decision. Dates compare as `YYYY-MM-DD` text.
pub fn mark_lapsed(m: &mut Manifest, root: &Path, today: &str) {
    for w in &mut m.waivers {
        w.lapsed = if let Some(day) = w.expires.as_deref().filter(|day| *day < today) {
            Some(format!("expired after {day}"))
        } else {
            w.until.iter().find_map(|pin| {
                let now = std::fs::read(root.join(&pin.file))
                    .map(|bytes| sha256_hex(&bytes))
                    .unwrap_or_default();
                (now != pin.sha256).then(|| format!("{} changed", pin.file))
            })
        };
    }
}

/// `path` as the last argument of a command that a reader copies into a shell.
pub fn shell_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    if path == Path::new(".") {
        String::new()
    } else if text
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"._/-".contains(&b))
        && !text.starts_with('-')
    {
        format!(" {text}")
    } else {
        format!(" -- '{}'", text.replace('\'', "'\\''"))
    }
}
