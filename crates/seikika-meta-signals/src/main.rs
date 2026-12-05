//! `seikika-meta-signals PORTAL [--results FILE]`: print the meta-scoring package's signals about
//! the portal at PORTAL, and the portals it describes, as connector `record` lines on stdout.
//!
//! Without `--results`, the portal's own `results.json` is read when it keeps one.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: seikika-meta-signals PORTAL [--results FILE]";

fn args() -> Result<(PathBuf, Option<PathBuf>), String> {
    let mut portal = None;
    let mut results = None;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--results" => results = Some(PathBuf::from(it.next().ok_or(USAGE)?)),
            "-h" | "--help" => return Err(USAGE.into()),
            _ if portal.is_none() && !arg.starts_with('-') => portal = Some(PathBuf::from(arg)),
            _ => return Err(format!("unexpected argument {arg}\n{USAGE}")),
        }
    }
    let portal = portal.ok_or(USAGE)?;
    let results = results.or_else(|| seikika_meta_signals::default_results(&portal));
    Ok((portal, results))
}

fn main() -> ExitCode {
    let run = args().and_then(|(portal, results)| {
        seikika_meta_signals::describe(&portal, results.as_deref())
    });
    match run {
        // A reader that stops early, such as `head`, ends the output without an error.
        Ok(records) => {
            let mut out = std::io::stdout().lock();
            for r in records {
                if writeln!(out, "{}", r.line()).is_err() {
                    break;
                }
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
