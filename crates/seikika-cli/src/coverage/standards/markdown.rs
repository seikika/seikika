//! Markdown for a PR or terminal. JSON carries the complete file list.
use serde_json::Value;
use std::fmt::Write;

fn cell(s: &str) -> String {
    crate::report::inline_code(&s.replace('|', "\\|").replace(['\n', '\r'], " "))
}

pub(super) fn render(doc: &Value) -> String {
    let s = &doc["summary"];
    let mut out = String::from("# Standards coverage\n");
    if doc["policy"].is_null() {
        let _ = writeln!(
            out,
            "\nFiles in scope: {}. Supply a policy to measure its reach.",
            s["files"]
        );
    } else {
        let _ = writeln!(
            out,
            "\n**Policy reach** · Files with an enrolled subject: {} of {}. Files without one: {}.",
            s["withAssignment"], s["files"], s["withoutAssignment"]
        );
    }
    let expected = s["expected"].as_u64().unwrap_or_default();
    if doc["policy"].is_null() {
        out.push_str("\nCheck outcomes are unobserved.\n");
    } else if doc["evidence"].is_null() {
        let _ = writeln!(
            out,
            "\nNo score report supplied. Expected evaluations: {expected}. Run `seikika report PORTAL -o json --out FILE` for this revision, then repeat coverage with `--report FILE`. Use a trusted portal path and a new file outside the checkout."
        );
        out.push_str("\nCheck outcomes are unobserved.\n");
    } else if expected == 0 {
        out.push_str("\nNo subject evaluations apply to this selection.\n");
    } else {
        let evaluated = s["evaluated"].as_u64().unwrap_or_default();
        let percent = 100.0 * evaluated as f64 / expected as f64;
        let _ = writeln!(
            out,
            "\n**{evaluated}/{expected} fully evaluated ({percent:.1}%)** in the supplied snapshot. Subjects with failing rules: {}.",
            s["withFailures"]
        );
        if evaluated < expected {
            out.push_str(
                "\nCoverage is incomplete. Ask the scorecard maintainer for missing evidence.",
            );
            if s["withFailures"] != 0 {
                out.push_str(" Send observed failures to the file owner.");
            }
            out.push('\n');
        }
    }
    let files = doc["files"].as_array().expect("file rows");
    scorecards(&mut out, doc, files);
    file_types(&mut out, doc);
    if doc["path"].is_string() {
        subjects(&mut out, files);
        out.push_str("\nUse `--format json` for all observations and exclusions.\n");
    } else {
        out.push_str("\nSelect a file with `--path` or use `--format json` for all paths, observations and exclusions.\n");
    }
    provenance(&mut out, doc);
    out
}

// The checkout inventory includes local changes. HEAD alone cannot identify its contents.
fn provenance(out: &mut String, doc: &Value) {
    let _ = write!(
        out,
        "\nWorking tree · HEAD {}",
        doc["head"]
            .as_str()
            .map(cell)
            .unwrap_or_else(|| "no commit".into())
    );
    if let Some(base) = doc["base"].as_str() {
        let _ = write!(out, " · Changed since {}", cell(base));
    }
    if let Some(path) = doc["path"].as_str() {
        let _ = write!(out, " · Path {}", cell(path));
    }
    out.push('\n');
    if let Some(policy) = doc["policy"].as_object() {
        let _ = writeln!(
            out,
            "\nPortal {} · Policy {}",
            cell(policy["portal"].as_str().unwrap_or_default()),
            cell(policy["digest"].as_str().unwrap_or_default())
        );
    }
    if let Some(report) = doc["evidence"].as_object() {
        let _ = writeln!(
            out,
            "\nSnapshot {} · Report {}",
            cell(report["snapshot"].as_str().unwrap_or_default()),
            cell(report["digest"].as_str().unwrap_or_default())
        );
        if let Some(skips) = report["skippedConnectors"]
            .as_array()
            .filter(|s| !s.is_empty())
        {
            let names = skips
                .iter()
                .filter_map(Value::as_str)
                .map(cell)
                .collect::<Vec<_>>();
            let _ = writeln!(out, "\nSkipped connectors: {}", names.join(", "));
        }
    }
}

fn scorecards(out: &mut String, doc: &Value, files: &[Value]) {
    if let Some(cards) = doc["scorecards"].as_object().filter(|c| !c.is_empty()) {
        out.push_str("\n| Scorecard | Fully evaluated / expected | With observed failures | First coverage gap |\n| --- | ---: | ---: | --- |\n");
        for (card, counts) in cards {
            let gap = files.iter().find_map(|f| {
                f["observations"]
                    .as_array()?
                    .iter()
                    .find(|o| o["scorecard"] == *card && o["status"] != "evaluated")
                    .map(|o| {
                        format!(
                            "{} ({})",
                            cell(o["subject"].as_str().unwrap_or_default()),
                            o["status"].as_str().unwrap_or_default()
                        )
                    })
            });
            let _ = writeln!(
                out,
                "| {} | {} / {} | {} | {} |",
                cell(card),
                counts["evaluated"],
                counts["expected"],
                counts["withFailures"],
                gap.as_deref().unwrap_or("—")
            );
        }
    }
}

fn subjects(out: &mut String, files: &[Value]) {
    for row in files {
        for o in row["observations"].as_array().into_iter().flatten() {
            let _ = writeln!(
                out,
                "\n{} · {} · {}",
                cell(o["subject"].as_str().unwrap_or_default()),
                cell(o["scorecard"].as_str().unwrap_or_default()),
                o["status"].as_str().unwrap_or_default()
            );
            if let Some(pointer) = o["pointer"].as_str() {
                let _ = writeln!(out, "\nDefinition pointer {}", cell(pointer));
            }
            for (rule, state) in o["rules"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(_, v)| *v != "pass")
            {
                let _ = writeln!(
                    out,
                    "\n- {} ({})",
                    cell(rule),
                    state.as_str().unwrap_or_default()
                );
            }
        }
        for card in row["excluded"].as_array().into_iter().flatten() {
            let _ = writeln!(
                out,
                "\nPolicy exclusion for {}.",
                cell(card.as_str().unwrap_or_default())
            );
        }
    }
}

fn file_types(out: &mut String, doc: &Value) {
    let groups = doc["fileTypes"].as_object().expect("file type inventory");
    if doc["base"].is_string() {
        for (kind, group) in groups.iter().filter(|(_, g)| g["introduced"] == true) {
            let review = group["review"]
                .as_str()
                .unwrap_or("tooling review required");
            let _ = writeln!(
                out,
                "\nFirst {} in the tooling review scope ({}) — {}",
                cell(kind),
                cell(group["example"].as_str().unwrap_or_default()),
                cell(review)
            );
        }
    } else if doc["path"].is_string() {
        for (kind, g) in groups {
            let review = if g["inScope"] == 0 {
                "outside the file type review scope"
            } else {
                g["review"].as_str().unwrap_or("no tooling review recorded")
            };
            let _ = writeln!(out, "\n{} tooling review — {}", cell(kind), cell(review));
        }
    } else {
        let mut unknown: Vec<_> = groups
            .iter()
            .filter(|(_, g)| g["inScope"].as_u64().unwrap_or_default() > 0 && g["review"].is_null())
            .collect();
        unknown.sort_by_key(|(kind, g)| (std::cmp::Reverse(g["count"].as_u64()), *kind));
        if !unknown.is_empty() {
            let _ = writeln!(
                out,
                "\n{} file types have no recorded tooling review. The most frequent are shown here. JSON includes every type.\n",
                unknown.len()
            );
            for (kind, group) in unknown.iter().take(10) {
                let _ = writeln!(
                    out,
                    "- {} ({} files, e.g. {})",
                    cell(kind),
                    group["count"],
                    cell(group["example"].as_str().unwrap_or_default())
                );
            }
        }
    }
}
