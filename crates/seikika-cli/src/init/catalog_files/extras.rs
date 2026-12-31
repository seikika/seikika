//! What a component's page can show besides its catalog file: its documentation, and what other
//! tools know about it. The annotations in the files say which of these a team uses already.

use super::{DESCRIPTOR, few};
use serde_json::Value;
use std::collections::BTreeMap;

const TECHDOCS: &str = "backstage.io/techdocs-ref";
const GUIDE: &str = "https://seikika.com/operators/tool-panels/";

/// A package that shows a tool on the pages of the components whose annotations name it.
struct Tool {
    title: &'static str,
    package: &'static str,
    /// The annotations that its default selection reads.
    annotations: &'static [&'static str],
    /// The settings without a default that fits everybody, as a YAML flow mapping, or nothing.
    with: &'static str,
    /// What the server needs besides, as the guide names it.
    needs: &'static str,
}

const TOOLS: [Tool; 12] = [
    Tool {
        title: "GitHub",
        package: "github",
        annotations: &["github.com/project-slug"],
        with: "",
        needs: "secret github-token",
    },
    Tool {
        title: "GitHub security alerts",
        package: "github-security",
        annotations: &["github.com/project-slug"],
        with: "",
        needs: "secret github-security-token",
    },
    Tool {
        title: "GitLab",
        package: "gitlab",
        annotations: &["gitlab.com/project-slug", "gitlab.com/project-id"],
        with: "",
        needs: "secret gitlab-token",
    },
    Tool {
        title: "Azure DevOps",
        package: "azure-devops",
        annotations: &["dev.azure.com/project-repo", "dev.azure.com/project"],
        with: "{url: https://dev.azure.com/ORGANIZATION}",
        needs: "secret azure-devops-token",
    },
    Tool {
        title: "Jenkins",
        package: "jenkins",
        annotations: &["jenkins.io/job-full-name"],
        with: "{url: https://jenkins.example.com}",
        needs: "secrets jenkins-user and jenkins-token",
    },
    Tool {
        title: "Argo CD",
        package: "argocd",
        annotations: &["argocd/app-name", "argocd/app-selector"],
        with: "",
        needs: "the argocd connector",
    },
    Tool {
        title: "SonarQube",
        package: "sonarqube",
        annotations: &["sonarqube.org/project-key"],
        with: "{url: https://sonarqube.example.com}",
        needs: "secret sonarqube-token",
    },
    Tool {
        title: "PagerDuty",
        package: "pagerduty",
        annotations: &["pagerduty.com/service-id"],
        with: "",
        needs: "secret pagerduty-token",
    },
    Tool {
        title: "Datadog",
        package: "datadog",
        annotations: &["datadoghq.com/monitor-tag"],
        with: "",
        needs: "secrets datadog-api-key and datadog-application-key",
    },
    Tool {
        title: "Sentry",
        package: "sentry",
        annotations: &["sentry.io/project-slug"],
        with: "{organization: ORGANIZATION}",
        needs: "secret sentry-token",
    },
    Tool {
        title: "Jira",
        package: "jira",
        annotations: &["jira/project-key", "jira.com/project-key"],
        with: "{url: https://example.atlassian.net}",
        needs: "secrets jira-user and jira-token",
    },
    Tool {
        title: "Grafana",
        package: "grafana",
        annotations: &["grafana/dashboard-selector", "grafana/alert-label-selector"],
        with: "{url: https://grafana.example.com}",
        needs: "secret grafana-token",
    },
];

/// How many components the files annotate for documentation and for each tool.
#[derive(Default)]
pub(super) struct Extras {
    documented: usize,
    tools: BTreeMap<usize, usize>,
}

impl Extras {
    /// Count what an entity of a catalog file names.
    pub(super) fn count(&mut self, entity: &Value) {
        if entity["kind"] != "Component" {
            return;
        }
        let annotations = &entity["metadata"]["annotations"];
        let has = |name: &&str| annotations[*name].is_string();
        let docs = annotations[TECHDOCS].as_str();
        // A `url:` reference names a site that the portal does not read.
        self.documented += usize::from(docs.is_some_and(|docs| docs.starts_with("dir:")));
        for (at, tool) in TOOLS.iter().enumerate() {
            if tool.annotations.iter().any(has) {
                *self.tools.entry(at).or_default() += 1;
            }
        }
    }

    fn named(&self) -> impl Iterator<Item = (&'static Tool, usize)> {
        self.tools.iter().map(|(at, count)| (&TOOLS[*at], *count))
    }

    /// Comments for the `include` list: a line for each tool the files name, ready to use.
    pub(super) fn includes(&self) -> String {
        if self.tools.is_empty() {
            return format!(
                "# Show builds, incidents and code quality on a component's page: {GUIDE}"
            );
        }
        let lines = self.named().map(|(tool, count)| {
            let with = match tool.with {
                "" => String::new(),
                with => format!(", with: {with}"),
            };
            format!(
                "# {} ({count} {}) needs {}.\n# - {{package: github:seikika/seikika/packages/tools/{}@v{}{with}}}",
                tool.title,
                if count == 1 { "component" } else { "components" },
                tool.needs,
                tool.package,
                env!("CARGO_PKG_VERSION"),
            )
        });
        let lines: Vec<_> = lines.collect();
        format!(
            "# The catalog files name these tools. Remove the # to show one on its components' pages,\n\
             # then run `seikika install`. Settings and secrets: {GUIDE}\n{}",
            lines.join("\n")
        )
    }

    /// What `init` says about both.
    pub(super) fn report(&self) -> String {
        let docs = match self.documented {
            0 => format!(
                "Documentation: no component has the annotation {TECHDOCS}, which shows its docs folder"
            ),
            1 => "Documentation: shown for the component that has a docs folder".to_owned(),
            n => format!("Documentation: shown for the {n} components that name a docs folder"),
        };
        let tools = match self.tools.is_empty() {
            true => "no component names a tool yet. Annotations such as github.com/project-slug do"
                .to_owned(),
            false => {
                let each = self
                    .named()
                    .map(|(tool, count)| format!("{} ({count})", tool.title));
                format!(
                    "off. Your {DESCRIPTOR} files name {}. Their lines are under include in \
                     seikika.yaml, ready to use",
                    few(each)
                )
            }
        };
        format!(
            "{docs}. `readmes: true` in seikika.yaml adds every README.\n\
             Builds, incidents and code quality: {tools}. {GUIDE}"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The packages of this checkout, so that a renamed one or a new setting is noticed.
    #[test]
    fn each_tool_has_its_package_annotations_and_settings() {
        let packages =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/tools");
        for tool in &TOOLS {
            let file = packages.join(tool.package).join("seikika-package.yaml");
            let text = std::fs::read_to_string(&file).unwrap();
            for name in tool.annotations {
                assert!(text.contains(name), "{}: {name}", tool.package);
            }
            let package: Value = serde_norway::from_str(&text).unwrap();
            let with: Value = serde_norway::from_str(tool.with).unwrap();
            for (name, setting) in package["parameters"].as_object().unwrap() {
                let given = with.get(name).is_some();
                let needed = setting.get("default").is_none();
                assert!(given || !needed, "{}: {name} is not set", tool.package);
            }
            for name in with.as_object().into_iter().flat_map(|w| w.keys()) {
                assert!(package["parameters"].get(name).is_some(), "{name}");
            }
        }
    }

    #[test]
    fn only_components_with_an_annotation_count() {
        let entity = |kind: &str, annotations: Value| json!({"kind": kind, "metadata": {"annotations": annotations}});
        let mut extras = Extras::default();
        extras.count(&entity("Component", json!({"jira/project-key": "PAY"})));
        extras.count(&entity("Component", json!({TECHDOCS: "dir:."})));
        extras.count(&entity("Group", json!({"jira/project-key": "PAY"})));
        extras.count(&json!({"kind": "Component"}));
        let said = extras.report();
        assert!(said.contains("name Jira (1)."), "{said}");
        assert!(said.contains("shown for the component"), "{said}");
        let lines = extras.includes();
        assert!(lines.lines().all(|line| line.starts_with('#')), "{lines}");
        assert_eq!(lines.matches("packages/tools/").count(), 1);
    }
}
