//! Local, read-only maintainer report. Run from the repository root.
//! See docs/design/pr-assessments.md for examples, evidence limits and CI ownership.
#[path = "maintainer/impact.rs"]
mod impact;
#[path = "maintainer/snapshot.rs"]
mod snapshot;

use clap::Parser;
use serde_json::{Value, json};
use std::{error::Error, fs, path::PathBuf};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Parser)]
struct Args {
    /// Existing PR plan or worktree plan. No checks are executed from the plan.
    #[arg(long, required_unless_present = "current", conflicts_with = "current")]
    plan: Option<PathBuf>,
    /// Native seikika-report/v1 file.
    #[arg(long)]
    current: Option<PathBuf>,
    /// Compare to another full report (same portal).
    #[arg(long, requires = "current", conflicts_with = "baseline")]
    previous: Option<PathBuf>,
    /// Compare current subject inventory and levels with a committed results file.
    #[arg(long, requires = "current")]
    baseline: Option<PathBuf>,
    /// Write report.json and report.md here.
    #[arg(long)]
    out: PathBuf,
}

fn text(value: &str) -> String {
    // Keep paths, evidence and external titles inert in a Markdown job summary.
    value
        .chars()
        .map(|c| match c {
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            '&' => "&amp;".into(),
            c if c.is_control() => " ".into(),
            c if c.is_ascii_punctuation() && !"-./:".contains(c) => format!("\\{c}"),
            _ => c.to_string(),
        })
        .collect()
}

fn main() -> Result<()> {
    let args = Args::parse();
    let (body, summary) = if let Some(path) = &args.plan {
        impact::render(serde_json::from_slice(&fs::read(path)?)?)?
    } else {
        snapshot::render(
            args.current.as_deref().unwrap(),
            args.previous.as_deref(),
            args.baseline.as_deref(),
        )?
    };
    let mut report = json!({"format":"seikika-maintainer/v1","advisory":true});
    report
        .as_object_mut()
        .unwrap()
        .extend(body.as_object().unwrap().clone());
    fs::create_dir_all(&args.out)?;
    for name in ["report.json", "report.md"] {
        let dest = args.out.join(name);
        if dest.is_symlink()
            || dest.exists()
                && [&args.plan, &args.current, &args.previous, &args.baseline]
                    .into_iter()
                    .flatten()
                    .any(|input| input.canonicalize().ok() == dest.canonicalize().ok())
        {
            return Err("choose a separate directory for the summary".into());
        }
    }
    for (file, data) in [
        ("report.json", serde_json::to_string_pretty(&report)? + "\n"),
        ("report.md", summary.clone()),
    ] {
        use std::io::Write;
        let mut temp = tempfile::NamedTempFile::new_in(&args.out)?;
        temp.write_all(data.as_bytes())?;
        temp.persist(args.out.join(file))?;
    }
    print!("{summary}");
    Ok(())
}
