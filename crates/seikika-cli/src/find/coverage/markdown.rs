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
            "\nDiscovery across {} files. Supply a policy to measure its reach.",
            s["files"]
        );
    } else {
        let _ = writeln!(
            out,
            "\n**Policy reach: {} of {} files.** Among the {} files without an enrolled subject, {} match at least one tool in the recommendation catalog.",
            s["withAssignment"], s["files"], s["withoutAssignment"], s["candidateOnly"]
        );
    }
    let expected = s["expected"].as_u64().unwrap_or_default();
    if doc["evidence"].is_null() {
        let _ = writeln!(
            out,
            "\nDiscovery found {expected} expected subject evaluations. Supply a score report to measure coverage."
        );
    } else if expected == 0 {
        out.push_str("\nNo subject evaluations apply to this selection.\n");
    } else {
        let evaluated = s["evaluated"].as_u64().unwrap_or_default();
        let percent = 100.0 * evaluated as f64 / expected as f64;
        let _ = writeln!(
            out,
            "\n**{evaluated}/{expected} evaluated ({percent:.1}%)** in the supplied snapshot. {} subjects have at least one failing rule.",
            s["withFailures"]
        );
    }
    let files = doc["files"].as_array().expect("file rows");
    scorecards(&mut out, doc, files);
    recommendations(&mut out, doc);
    file_types(&mut out, doc);
    if doc["path"].is_string() {
        subjects(&mut out, files);
    }
    out.push_str("\nInspect tool signals before adopting a check. Select a file with `--path` or use `--format json` for rule outcomes, exclusions, tool guidance and source links.\n");
    out
}

fn scorecards(out: &mut String, doc: &Value, files: &[Value]) {
    if let Some(cards) = doc["scorecards"].as_object().filter(|c| !c.is_empty()) {
        out.push_str("\n| Scorecard | Evaluated / expected | With failures | First coverage gap |\n| --- | ---: | ---: | --- |\n");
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

fn recommendations(out: &mut String, doc: &Value) {
    if let Some(tools) = doc["tools"].as_object().filter(|m| !m.is_empty()) {
        out.push_str("\n| Tool to review | Role | Matching files | Repository setup signal | Example |\n| --- | --- | ---: | --- | --- |\n");
        for (tool, r) in tools {
            let signal = if r["signals"].as_array().is_some_and(|v| !v.is_empty()) {
                "detected"
            } else {
                "none found"
            };
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                cell(tool),
                r["role"].as_str().unwrap_or_default(),
                r["count"],
                signal,
                cell(r["example"].as_str().unwrap_or_default())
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
                "\nFirst {} in the tooling review scope ({}) — {}.",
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
            let _ = writeln!(out, "\n{} tooling review — {}.", cell(kind), cell(review));
        }
    } else {
        let mut unknown: Vec<_> = groups
            .iter()
            .filter(|(_, g)| {
                g["review"].is_null() && g["tools"].as_array().is_some_and(Vec::is_empty)
            })
            .collect();
        unknown.sort_by_key(|(kind, g)| (std::cmp::Reverse(g["count"].as_u64()), *kind));
        if !unknown.is_empty() {
            let _ = writeln!(
                out,
                "\n{} file types have neither a catalog candidate nor a recorded tooling review. The most frequent are shown here. JSON includes every type.\n",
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
