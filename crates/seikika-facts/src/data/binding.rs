//! Resolve a decision's selector in the named artifact without executing checkout code.
//! CI still owns execution. A selectable test alone cannot establish what it proves.
use serde_json::Value;
use std::path::Path;

pub(super) fn resolves(root: &Path, entry: &Value, path: &str, text: &str) -> bool {
    let Some(name) = entry["name"].as_str().filter(|s| !s.trim().is_empty()) else {
        return false;
    };
    match entry["basis"].as_str() {
        Some("judged") => review(entry, name, text),
        Some("measured" | "suite") => {
            check(path, name, text, || acceptance(root, entry, path, name))
        }
        _ => false,
    }
}

fn review(entry: &Value, name: &str, text: &str) -> bool {
    let Ok(policy) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    let Some(routes) = policy["routes"].as_array() else {
        return false;
    };
    let mut matching = routes.iter().filter(|r| r["id"] == entry["route"]);
    let Some(route) = matching.next() else {
        return false;
    };
    matching.next().is_none()
        && route["criteria"][name]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
        && route["paths"].as_array().is_some_and(|paths| {
            paths.iter().any(|pattern| {
                pattern
                    .as_str()
                    .is_some_and(|p| overlaps(p, &entry["scope"]))
            })
        })
}

// The assessment pilot's '*' spans directories. Check for a match on an explicit
// file or a possible descendant of a scoped directory.
fn overlaps(pattern: &str, scope: &Value) -> bool {
    let Ok(re) = regex::Regex::new(&format!(
        "^{}$",
        regex::escape(pattern).replace(r"\*", ".*")
    )) else {
        return false;
    };
    scope.as_array().is_some_and(|paths| {
        paths.iter().filter_map(Value::as_str).any(|s| {
            re.is_match(s)
                || pattern
                    .strip_prefix(s)
                    .is_some_and(|tail| tail.starts_with('/'))
        })
    })
}

fn check(path: &str, name: &str, text: &str, ignored: impl Fn() -> bool) -> bool {
    let ext = Path::new(path).extension().and_then(|s| s.to_str());
    match ext {
        Some("rs") => {
            syn::parse_file(text).is_ok_and(|file| rust_test(&file.items, name, &ignored))
        }
        Some("yaml" | "yml") => serde_norway::from_str::<Value>(text).is_ok_and(|v| {
            if path.starts_with(".github/workflows/") {
                workflow(&v, name)
            } else {
                v["assert"].as_array().is_some_and(|cases| {
                    cases.iter().any(|case| {
                        case["name"] == name
                            && case["expect"].as_str().is_some_and(|s| !s.is_empty())
                    })
                })
            }
        }),
        Some("json") => serde_json::from_str::<Value>(text).is_ok_and(|v| {
            v["cases"].as_array().is_some_and(|cases| {
                cases
                    .iter()
                    .any(|case| case["name"] == name && case["set"].is_object())
            })
        }),
        Some("py" | "mjs" | "cjs" | "bats" | "sh") => {
            let selector = match name.split_once("::") {
                Some((file, selector)) if path.rsplit('/').next() == Some(file) => selector,
                Some(_) => return false,
                None => name,
            };
            text.lines().any(|line| script(ext, selector, line.trim()))
        }
        _ => false,
    }
}

fn rust_test(items: &[syn::Item], name: &str, ignored: &dyn Fn() -> bool) -> bool {
    items.iter().any(|item| match item {
        syn::Item::Mod(m) => m
            .content
            .as_ref()
            .is_some_and(|(_, items)| rust_test(items, name, ignored)),
        syn::Item::Fn(f) if f.sig.ident == name => {
            f.attrs
                .iter()
                .any(|a| a.path().segments.last().is_some_and(|s| s.ident == "test"))
                && (!f.attrs.iter().any(|a| a.path().is_ident("ignore")) || ignored())
        }
        _ => false,
    })
}

fn workflow(doc: &Value, name: &str) -> bool {
    doc["jobs"]
        .as_object()
        .into_iter()
        .flat_map(|jobs| jobs.values())
        .filter(|job| job["if"] != false)
        .filter_map(|job| job["steps"].as_array())
        .flatten()
        .any(|step| {
            step["if"] != false
                && step["run"]
                    .as_str()
                    .is_some_and(|run| step["name"] == name || run == format!("mise run {name}"))
        })
}

fn script(ext: Option<&str>, name: &str, line: &str) -> bool {
    match ext {
        Some("py") => line.starts_with(&format!("def {name}(")),
        Some("bats") => line == format!("@test \"{name}\" {{"),
        Some("sh") => {
            line.starts_with("skill ")
                && line
                    .split_whitespace()
                    .any(|p| p.ends_with(&format!("/{name}")))
        }
        Some("mjs" | "cjs") => {
            let declaration = line.strip_prefix("export ").unwrap_or(line);
            let declaration = declaration.strip_prefix("async ").unwrap_or(declaration);
            declaration.starts_with(&format!("function {name}("))
                || line.starts_with(&format!("test('{name}',"))
                || line.starts_with(&format!("test(\"{name}\","))
                || (line == name && (line.starts_with("assert.") || line.starts_with("if (!")))
        }
        _ => false,
    }
}

// PostgreSQL tests are deliberately ignored by the ordinary workspace run.
// Resolve either a whole ignored integration target or the exact contract call.
fn acceptance(root: &Path, entry: &Value, path: &str, name: &str) -> bool {
    let Some(runner) = entry["runner"].as_str() else {
        return false;
    };
    let Some((package, target)) = path
        .strip_prefix("crates/")
        .and_then(|p| p.strip_suffix(".rs"))
        .and_then(|p| p.split_once("/tests/"))
    else {
        return false;
    };
    let Ok(source) = std::fs::read_to_string(root.join(runner)) else {
        return false;
    };
    let lines: Vec<_> = source.lines().map(str::trim).collect();
    lines.iter().any(|line| {
        let words: Vec<_> = line.split_whitespace().collect();
        match words.as_slice() {
            [
                "cargo",
                "test",
                "--locked",
                "-p",
                pkg,
                "--test",
                test,
                "--",
                "--ignored",
                rest @ ..,
            ] => {
                *pkg == package
                    && *test == target
                    && rest.iter().all(|w| w.starts_with("--test-threads="))
            }
            ["contract", _, pkg, test, case] => {
                *pkg == package
                    && *test == target
                    && *case == name
                    && lines.iter().any(|cmd| {
                        cmd.contains(
                        r#"cargo test --locked -q -p "$2" --test "$3" -- --ignored --exact "$4""#,
                    )
                    })
            }
            _ => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn review_binds_the_criterion_to_one_overlapping_route() {
        let route = json!({"id":"terms","criteria":{"permission":"Approved?"},"paths":["tools/*"]});
        let entry = json!({"route":"terms","scope":["tools/one/file"]});
        let policy = json!({"routes":[route]}).to_string();
        assert!(review(&entry, "permission", &policy));
        assert!(!review(
            &entry,
            "permission",
            &json!({"routes":[route,route]}).to_string()
        ));
        assert!(!review(&entry, "absent", &policy));
        assert!(!review(
            &json!({"route":"other","scope":["tools"]}),
            "permission",
            &policy
        ));
        assert!(!review(
            &json!({"route":"terms","scope":["other"]}),
            "permission",
            &policy
        ));
        assert!(!review(&entry, "permission", "broken"));
    }

    #[test]
    fn comments_helpers_and_partial_selectors_are_not_cases() {
        let matches = |file: &str, text: &str| check(file, "reject", text, || false);
        assert!(matches(
            "suite.rs",
            "mod inner { #[tokio::test] async fn reject() {} }"
        ));
        for text in [
            "// #[test] fn reject() {}",
            "fn reject() {}",
            "#[test] fn rejects() {}",
            "#[test] #[ignore] fn reject() {}",
        ] {
            assert!(!matches("suite.rs", text));
        }
        for (path, text) in [
            ("suite.py", "def reject():"),
            ("suite.bats", "@test \"reject\" {"),
            ("suite.mjs", "test('reject', () => {})"),
            ("suite.cjs", "async function reject() {}"),
            ("suite.sh", "skill input folder/reject review-rule"),
            ("suite.json", r#"{"cases":[{"name":"reject","set":{}}]}"#),
            ("suite.yaml", "assert: [{name: reject, expect: 'true'}]"),
            (
                ".github/workflows/example.yml",
                "jobs: {job: {steps: [{name: reject, run: test}]}}",
            ),
        ] {
            assert!(matches(path, text), "{path}");
            assert!(!matches(path, &text.replace("reject", "rejects")), "{path}");
        }
    }

    #[test]
    fn ignored_cases_need_a_runner_for_the_right_target() {
        let root = tempfile::tempdir().unwrap();
        let runner = root.path().join("run.sh");
        let entry = json!({"runner":"run.sh"});
        let accepts = || acceptance(root.path(), &entry, "crates/store/tests/check.rs", "reject");
        assert!(!accepts());
        for (target, pass) in [("check", true), ("other", false)] {
            std::fs::write(
                &runner,
                format!("cargo test --locked -p store --test {target} -- --ignored"),
            )
            .unwrap();
            assert_eq!(accepts(), pass);
        }
    }
}
