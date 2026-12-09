//! `webhook`: fire and forget (docs/design/action-runs.md §5). The connector protocol's `run`
//! command is POSTed to `url`, and a 2xx means only that it was delivered: the run is then checked
//! by its postcondition, or ends `unverified`, never `succeeded` on the webhook's word.

use super::{Context, Executor, Outcome, Preview};
use seikika_model::ci::Hosts;
use serde_json::{Value, json};
use std::sync::Arc;

/// A `webhook` executor.
#[derive(Debug, Clone)]
pub struct Webhook {
    pub url: String,
    /// The environment variable holding a bearer token, if one is sent.
    pub token_env: Option<String>,
}

pub(crate) fn parse(v: &Value, _: &Hosts) -> Result<Arc<dyn Executor>, String> {
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_owned);
    let webhook = Webhook {
        url: s("url").ok_or("executor.url is required")?,
        token_env: s("token"),
    };
    webhook.validate_transport()?;
    Ok(Arc::new(webhook))
}

impl Webhook {
    fn validate_transport(&self) -> Result<(), String> {
        if self.token_env.is_some()
            && !reqwest::Url::parse(&self.url)
                .is_ok_and(|url| crate::http::can_send_credentials(&url))
        {
            return Err("credentialed webhooks require HTTPS or loopback HTTP".into());
        }
        Ok(())
    }
}

impl Executor for Webhook {
    fn kind(&self) -> &'static str {
        "webhook"
    }

    fn preview(&self, _: &Context) -> Result<Preview, String> {
        Ok(Preview {
            effects: vec![
                json!({"resource": format!("webhook:{}", self.url), "operation": "post"}),
            ],
            ..Preview::default()
        })
    }

    fn run(&self, ctx: &Context, confirmed: &[Value]) -> Outcome {
        if let Err(error) = self.validate_transport() {
            return Outcome::failed(error);
        }
        let mut req = crate::http::client()
            .post(&self.url)
            .json(&run_command(ctx, confirmed));
        if let Some(var) = &self.token_env {
            match std::env::var(var) {
                Ok(t) => req = req.bearer_auth(t),
                Err(_) => return Outcome::failed(format!("set {var} to reach {}", self.url)),
            }
        }
        match crate::http::send(req) {
            Ok((st, _)) if st.is_success() => Outcome {
                status: "succeeded".into(),
                outputs: json!({"delivered": st.as_u16()}),
                error: None,
                progress: vec![],
                child: None,
            },
            Ok((st, text)) => {
                Outcome::failed(format!("{} answered {st}: {}", self.url, text.trim()))
            }
            Err(e) => Outcome::failed(format!("{}: {e}", self.url)),
        }
    }
}

/// The `run` command a connector would get for this run.
pub(crate) fn run_command(ctx: &Context, confirmed: &[Value]) -> Value {
    let run_id = ctx.run_id.clone().unwrap_or_default();
    let id: String = run_id.chars().filter(char::is_ascii_alphanumeric).collect();
    let mode = if ctx.actor.starts_with("user:") {
        "user"
    } else {
        "service"
    };
    let body = json!({"action": ctx.action, "action_version": ctx.action_version,
        "entity": ctx.entity, "inputs": ctx.inputs, "related": ctx.related,
        "identity": {"mode": mode, "principal": ctx.actor}, "run_id": run_id,
        "confirmed_effects": confirmed});
    crate::line::message(
        &format!("cmd_{id}"),
        &crate::line::Call::new("run", body, super::connector::RUN_TIMEOUT),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ci::fake;
    use serde_json::Map;

    fn ctx() -> Context {
        Context {
            run_id: Some("run_3".into()),
            portal: "org".into(),
            action: "notify".into(),
            action_version: "v1".into(),
            entity: json!({"id": "service:pay"}),
            inputs: Map::new(),
            actor: "user:ann".into(),
            approved_by: vec![],
            related: Map::new(),
            grant: None,
            cwd: std::env::temp_dir(),
            plan: None,
            idempotent: false,
        }
    }

    #[test]
    fn validates_the_destination_before_loading_a_token() {
        let config = json!({"url":"http://hooks.example/post", "token":"HOOK_TOKEN"});
        assert!(parse(&config, &Hosts::default()).is_err());
        let hook = Webhook {
            url: config["url"].as_str().unwrap().into(),
            token_env: Some("HOOK_TOKEN".into()),
        };
        assert!(
            hook.run(&ctx(), &[])
                .error
                .unwrap()
                .contains("require HTTPS")
        );
    }

    #[test]
    fn delivers_the_run_message_and_fails_on_a_refusal() {
        let (url, seen) = fake::serve("", vec![("POST /hook", 202, json!({}))]);
        let w = parse(&json!({"url": format!("{url}/hook")}), &Hosts::default()).unwrap();
        let out = w.run(&ctx(), &[]);
        assert_eq!(out.status, "succeeded", "{:?}", out.error);
        assert_eq!(out.outputs, json!({"delivered": 202}));
        let body: Value = serde_json::from_str(&seen.lock().unwrap()[0].2).unwrap();
        assert!(
            seikika_connect::core::check::problems(&body, None).is_empty(),
            "{body}"
        );
        assert_eq!(
            (body["command"].as_str(), body["run_id"].as_str()),
            (Some("run"), Some("run_3"))
        );
        let w = parse(
            &json!({"url": format!("{url}/elsewhere")}),
            &Hosts::default(),
        )
        .unwrap();
        assert_eq!(w.run(&ctx(), &[]).status, "failed");
        let w = parse(
            &json!({"url": url, "token": "SEIKIKA_TEST_NO_SUCH_VAR"}),
            &Hosts::default(),
        )
        .unwrap();
        assert!(
            w.run(&ctx(), &[])
                .error
                .unwrap()
                .contains("SEIKIKA_TEST_NO_SUCH_VAR")
        );
    }
}
