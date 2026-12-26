//! Checks without OpenFGA, for a portal's checkout (`seikika run --approve` with no server).
//!
//! Membership follows from the tuples alone, through [`crate::graph`]. A check that module leaves
//! to OpenFGA is refused rather than guessed, so a checkout never grants more than the server
//! would.

use crate::graph::TupleGraph;
use serde_json::Value;

/// A model and its tuples, checked with no server.
pub struct Local(TupleGraph);

impl Local {
    /// `tuples` are `{user, relation, object}` objects, as the derived state holds them.
    pub fn new(model: &Value, tuples: &[Value]) -> Self {
        Self(TupleGraph::new(model, tuples))
    }

    /// Whether `user` has `relation` on `object`.
    pub fn check(&self, user: &str, relation: &str, object: &str) -> Result<bool, String> {
        self.0
            .check(user, relation, object)
            .map_err(|e| format!("cannot check {relation} on {object}: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fga_dsl::to_json;
    use serde_json::json;

    fn t(user: &str, relation: &str, object: &str) -> Value {
        json!({"user": user, "relation": relation, "object": object})
    }

    const GROUPS: &str = "model\n  schema 1.1\ntype user\ntype group\n  relations\n    define member: [user, user:*, group#member]\n";

    #[test]
    fn members_directly_and_through_nested_groups() {
        let m = to_json(GROUPS).unwrap();
        let tuples = vec![
            t("user:dave", "member", "group:security"),
            t("group:leads#member", "member", "group:security"),
            t("user:erin", "member", "group:leads"),
            t("group:security#member", "member", "group:leads"),
        ];
        let l = Local::new(&m, &tuples);
        assert!(l.check("user:dave", "member", "group:security").unwrap());
        assert!(l.check("user:erin", "member", "group:security").unwrap());
        assert!(!l.check("user:Erin", "member", "group:security").unwrap());
        assert!(l.check("user:dave", "member", "group:leads").unwrap());
        assert!(!l.check("user:carol", "member", "group:security").unwrap());
        assert!(!l.check("user:dave", "member", "group:other").unwrap());
    }

    #[test]
    fn wildcard_counts_users_of_its_type() {
        let m = to_json(GROUPS).unwrap();
        let tuples = vec![t("user:*", "member", "group:everyone")];
        let l = Local::new(&m, &tuples);
        assert!(l.check("user:anyone", "member", "group:everyone").unwrap());
        assert!(l.check("bot:x", "member", "group:everyone").is_err());
    }

    #[test]
    fn computed_and_from_relations() {
        let m = to_json(
            "model\n  schema 1.1\ntype user\ntype team\n  relations\n    define lead: [user]\n    define member: [user] or lead\ntype repo\n  relations\n    define owner: [team]\n    define writer: member from owner\n",
        )
        .unwrap();
        let tuples = vec![
            t("user:ann", "lead", "team:web"),
            t("team:web", "owner", "repo:site"),
        ];
        let l = Local::new(&m, &tuples);
        assert!(l.check("user:ann", "member", "team:web").unwrap());
        assert!(l.check("user:ann", "writer", "repo:site").unwrap());
        assert!(!l.check("user:bob", "writer", "repo:site").unwrap());
    }

    #[test]
    fn a_tuple_the_model_does_not_admit_grants_nothing() {
        let m = to_json(
            "model\n  schema 1.1\ntype user\ntype bot\ntype group\n  relations\n    define member: [user, group#member]\n    define lead: [user]\n",
        )
        .unwrap();
        let tuples = vec![
            t("bot:ci", "member", "group:security"),
            t("user:*", "member", "group:security"),
            t("group:web#lead", "member", "group:security"),
            t("user:ann", "lead", "group:web"),
        ];
        let l = Local::new(&m, &tuples);
        for who in ["bot:ci", "user:erin", "user:ann"] {
            assert!(!l.check(who, "member", "group:security").unwrap(), "{who}");
        }
    }

    #[test]
    fn exclusion_is_decided_and_unknown_relations_are_refused() {
        let m = to_json(
            "model\n  schema 1.1\ntype user\ntype group\n  relations\n    define blocked: [user]\n    define member: [user] but not blocked\n",
        )
        .unwrap();
        let tuples = vec![
            t("user:dave", "member", "group:security"),
            t("user:erin", "member", "group:security"),
            t("user:erin", "blocked", "group:security"),
        ];
        let l = Local::new(&m, &tuples);
        assert!(l.check("user:dave", "member", "group:security").unwrap());
        assert!(!l.check("user:erin", "member", "group:security").unwrap());
        assert!(
            l.check("user:dave", "admin", "group:security")
                .unwrap_err()
                .contains("no relation admin")
        );
    }
}
