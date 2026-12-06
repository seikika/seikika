//! Print a scenario's full result as JSON: `cargo run -p seikika-org --example org -- FILE`.
//! With `--summary`, print only the golden summary. With `--export DIR ROOT`, write ROOT's tree
//! as a checkout for the full CLI instead. With `--squads N`, run N copies of the scenario's
//! full-stack squad.

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let summary = args.iter().any(|a| a == "--summary");
    let Some(path) = args
        .iter()
        .enumerate()
        .find(|(i, a)| !a.starts_with("--") && (*i == 0 || args[i - 1] != "--squads"))
        .map(|(_, a)| a)
    else {
        eprintln!("usage: org [--summary] SCENARIO.yaml");
        return std::process::ExitCode::from(2);
    };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{path}: {e}");
            return std::process::ExitCode::from(2);
        }
    };
    if let Some(i) = args.iter().position(|a| a == "--export") {
        let (Some(dir), Some(root)) = (args.get(i + 1), args.get(i + 2)) else {
            eprintln!("usage: org SCENARIO.yaml --export DIR ROOT");
            return std::process::ExitCode::from(2);
        };
        let scenario = match seikika_org::scenario::Scenario::parse(&text) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{path}: {e}");
                return std::process::ExitCode::from(2);
            }
        };
        let (files, _) = match seikika_org::export::files(&scenario, root) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("{e}");
                return std::process::ExitCode::from(2);
            }
        };
        for (rel, contents) in files {
            let target = std::path::Path::new(dir).join(rel);
            if let Some(parent) = target.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(e) = std::fs::write(&target, contents) {
                eprintln!("{}: {e}", target.display());
                return std::process::ExitCode::from(2);
            }
        }
        return std::process::ExitCode::SUCCESS;
    }
    let squads = args
        .iter()
        .position(|a| a == "--squads")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| n.parse::<usize>().ok());
    let result = match (squads, seikika_org::scenario::Scenario::parse(&text)) {
        (Some(n), Ok(mut s)) => {
            if let Some(q) = s.squads.as_mut() {
                q.count = n;
            }
            seikika_org::evaluate(&s)
        }
        _ => seikika_org::evaluate_text(&text),
    };
    let out = if summary {
        seikika_org::summary(&result)
    } else {
        result.clone()
    };
    println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    std::process::ExitCode::from(u8::from(result["ok"] != true))
}
