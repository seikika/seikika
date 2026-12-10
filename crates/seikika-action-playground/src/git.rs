//! The in-memory Git worktree previews one policy and proposes it on a per-run branch.
//! A live replay may supply Git's index-bearing patch and the remote commit's object ID.
use super::Lab;
use serde_json::{Value, json};

const PATH: &str = "SECURITY.md";
const BRANCH: &str = "seikika/fix/<run id>";

fn policy(revision: u32) -> String {
    if revision == 1 {
        "Contact security@checkout.example".to_string()
    } else {
        format!("Contact incident-desk-{revision}@checkout.example")
    }
}

pub(super) fn effects(lab: &Lab) -> Vec<Value> {
    if lab.base_revision == Some(lab.revision) {
        return vec![];
    }
    let operation = if lab.live { "update" } else { "create" };
    let diff = lab.git_patch.clone().unwrap_or_else(|| {
        let content = policy(lab.revision);
        let header = format!("diff --git a/{PATH} b/{PATH}");
        if lab.live {
            let old = lab.base_revision.map(policy).unwrap_or_else(|| "Independent maintainer's policy".into());
            format!("{header}\n--- a/{PATH}\n+++ b/{PATH}\n@@ -1 +1 @@\n-{old}\n+{content}")
        } else {
            format!("{header}\nnew file mode 100644\n--- /dev/null\n+++ b/{PATH}\n@@ -0,0 +1 @@\n+{content}")
        }
    });
    vec![
        json!({"resource":format!("file:{PATH}"),"operation":operation,"diff":diff}),
        json!({"resource":format!("branch:{BRANCH}"),"operation":"propose","base":lab.base.as_deref().unwrap_or("origin/main")}),
    ]
}

pub(super) fn proposal(run_id: &str, exists: bool, base: Option<&str>, commit: &str) -> Value {
    let branch = BRANCH.replace("<run id>", run_id);
    json!({
        "branch": branch, "base": base.unwrap_or("origin/main"), "commit": commit, "pushed": true,
        "files":[{"operation":if exists { "update" } else { "create" },"path":PATH}]
    })
}
