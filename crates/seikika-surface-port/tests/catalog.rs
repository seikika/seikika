//! Verify the supervised Port binary over the public surface, with caller-specific visibility.

use seikika_authz::{Authorizer, Tuple};
use seikika_secrets::{SecretResolver, backends::EnvBackend};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

const SURFACE: &str = env!("CARGO_BIN_EXE_seikika-surface-port");
const CLIENT_SECRET: &str = "fixture-client-secret-distinct-and-long";
const SIGNING_KEY: &str = "fixture-signing-key-distinct-and-longer";

struct Permissions(Value);

#[async_trait::async_trait]
impl Authorizer for Permissions {
    async fn check(&self, subject: &str, relation: &str, object: &str) -> Result<bool, String> {
        Ok(match (subject, relation) {
            ("user:ada", _) => true,
            ("user:reader", "can_view") => !object.contains("team~2Fledger"),
            _ => false,
        })
    }

    async fn batch_check(&self, checks: &[Tuple]) -> Result<Vec<bool>, String> {
        let mut allowed = Vec::new();
        for (user, relation, object) in checks {
            allowed.push(self.check(user, relation, object).await?);
        }
        Ok(allowed)
    }

    async fn list_objects(&self, _: &str, _: &str, _: &str) -> Result<Vec<String>, String> {
        Ok(vec![])
    }
    fn model(&self) -> &Value {
        &self.0
    }
    async fn sync_tuples(&self, _: &[Tuple], _: &[Tuple]) -> Result<(), String> {
        Ok(())
    }
}

struct Portal {
    http: reqwest::Client,
    url: String,
}

impl Portal {
    async fn start() -> Self {
        let _ = seikika_secrets::set_global(SecretResolver::new(vec![Arc::new(
            EnvBackend::from_map(BTreeMap::from([
                ("port-client".into(), CLIENT_SECRET.into()),
                ("port-signing".into(), SIGNING_KEY.into()),
            ])),
        )]));
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/port-federation");
        let mut src = seikika_model::load::load(&root).unwrap();
        for c in src.document["connectors"].as_array_mut().unwrap() {
            c["runtime"] = json!("remote");
        }
        let base = &src.document["surfaces"][0]["config"];
        let exchange = json!({"path":"/v1/auth/access_token","clientId":"fixture-reader","clientSecret":"${secret:port-client}",
            "signingKey":"${secret:port-signing}", "user":"user:reader"});
        src.document["surfaces"] = json!([
            {"name":"port","package":SURFACE,"config":base,"tokenExchange":exchange},
            {"name":"other","package":SURFACE,"config":base,"tokenExchange":exchange},
        ]);
        let kind = src.document["kinds"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|k| k["name"] == "PortEntity")
            .unwrap();
        kind["fields"]["portProperties"]["facet"] = json!("owner");
        let (manifest, errors) = seikika_model::validate_manifest(&src.document, "seikika.yaml");
        assert!(errors.is_empty(), "{errors:?}");
        let model = "model\n  schema 1.1\ntype user\ntype portentity\n  relations\n    define can_view: [user]\n    define can_view_details: [user]\n";
        let permissions = Arc::new(Permissions(seikika_authz::fga_dsl::to_json(model).unwrap()));
        let store = Arc::new(seikika_store::SharedMem(Mutex::new(
            seikika_store::load_fixtures(&root).unwrap(),
        )));
        let authn = seikika_authz::authn::Authenticator::new(
            seikika_authz::authn::AuthConfig::from_env(seikika_authz::authn::Mode::Dev),
            None,
        );
        let state = seikika_api::app_state_with(
            manifest.unwrap(),
            &src.document,
            store,
            None,
            seikika_api::Config {
                debounce: Duration::from_millis(10),
                ..Default::default()
            },
            authn,
            Some(permissions),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(seikika_api::serve(state, listener));
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        let p = Self { http, url };
        for _ in 0..100 {
            let res = p.get("/blueprints").send().await.unwrap();
            if res.status() == 200
                && res.json::<Value>().await.unwrap()["blueprints"]
                    .as_array()
                    .is_some_and(|list| list.len() == 3)
            {
                return p;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("Port surface never ready");
    }

    fn path(&self, route: &str) -> String {
        format!("{}/x/port/v1{route}", self.url)
    }
    fn get(&self, route: &str) -> reqwest::RequestBuilder {
        self.http
            .get(self.path(route))
            .header("x-seikika-user", "ada")
    }
    fn search(&self, blueprint: &str) -> reqwest::RequestBuilder {
        self.http
            .post(self.path(&format!("/blueprints/{blueprint}/entities/search")))
            .header("x-seikika-user", "ada")
    }
    async fn value(request: reqwest::RequestBuilder, status: u16) -> Value {
        let response = request.send().await.unwrap();
        assert_eq!(response.status().as_u16(), status);
        response.json().await.unwrap()
    }
}

#[tokio::test]
async fn port_reads_select_page_and_project_the_federated_catalog() {
    let p = Portal::start().await;
    let by_id = Portal::value(
        p.get("/blueprints/acme__service/entities/team%2Fledger"),
        200,
    )
    .await;
    assert_eq!(by_id["entity"]["identifier"], "team/ledger");
    let billing = Portal::value(p.get("/blueprints/acme__service/entities/billing"), 200).await;
    assert_eq!(billing["entity"]["relations"]["upstream"], "team/ledger");
    let found = Portal::value(
        p.get("/blueprints/acme__service/entities?include=identifier&include=properties.language"),
        200,
    )
    .await;
    assert_eq!(
        found["entities"][0],
        json!({"identifier":"billing","properties":{"language":"Rust"}})
    );
    let one = Portal::value(p.search("acme__service").json(&json!({"limit":1})), 200).await;
    assert_eq!(one["entities"][0]["identifier"], "billing");
    let cursor = one["next"].as_str().unwrap();
    let two = Portal::value(
        p.search("acme__service")
            .json(&json!({"limit":1,"from":cursor})),
        200,
    )
    .await;
    assert_eq!(two["entities"][0]["identifier"], "team/ledger");
    assert!(two.get("next").is_none());
    Portal::value(
        p.search("globex__service").json(&json!({"from":cursor})),
        422,
    )
    .await;
    Portal::value(
        p.http
            .post(p.path("/blueprints/acme__service/entities/search"))
            .header("x-seikika-user", "reader")
            .json(&json!({"from":cursor})),
        422,
    )
    .await;
    let query = json!({"combinator":"and","rules":[{"property":"tier","operator":">","value":1},
        {"combinator":"or","rules":[{"property":"language","operator":"=","value":"Go"},
            {"property":"$identifier","operator":"=","value":"missing"}]}]});
    let result = Portal::value(p.search("acme__service").json(&json!({"query":query})), 200).await;
    assert_eq!(result["entities"].as_array().unwrap().len(), 1);
    assert_eq!(result["entities"][0]["identifier"], "team/ledger");
    let count = Portal::value(
        p.http
            .post(p.path("/blueprints/acme__service/entities/search/count"))
            .header("x-seikika-user", "ada")
            .json(&json!({"query":query})),
        200,
    )
    .await;
    assert_eq!(count, json!({"ok":true,"count":1}));
    let result = Portal::value(
        p.http
            .post(p.path("/entities/search"))
            .header("x-seikika-user", "ada")
            .json(&query),
        200,
    )
    .await;
    assert_eq!(result["matchingBlueprints"], json!(["acme__service"]));
    Portal::value(
        p.search("acme__service")
            .json(&json!({"query":{"operator":"notSupported","property":"$title"}})),
        422,
    )
    .await;
    Portal::value(p.get("/blueprints/nope"), 404).await;
    Portal::value(
        p.http
            .put(p.path("/blueprints"))
            .header("x-seikika-user", "ada")
            .json(&json!({})),
        501,
    )
    .await;
}

#[tokio::test]
async fn a_port_token_is_scoped_to_its_mount_and_uses_the_clients_catalog_permissions() {
    let p = Portal::start().await;
    Portal::value(p.http.get(p.path("/blueprints")), 401).await;
    let token_request = || p.http.post(p.path("/auth/access_token"));
    Portal::value(
        token_request().json(&json!({"clientId":"fixture-reader","clientSecret":"wrong"})),
        401,
    )
    .await;
    Portal::value(
        token_request().json(
            &json!({"clientId":"fixture-reader","clientSecret":CLIENT_SECRET,"user":"user:ada"}),
        ),
        422,
    )
    .await;
    let credentials = json!({"clientId":"fixture-reader","clientSecret":CLIENT_SECRET});
    let missing_json = Portal::value(token_request().body(credentials.to_string()), 415).await;
    assert_eq!(missing_json["error"], "json_required");
    let too_large = Portal::value(
        token_request().json(&json!({"clientId":"fixture-reader","clientSecret":"x".repeat(4096)})),
        413,
    )
    .await;
    assert_eq!(too_large["error"], "request_too_large");
    let wrong_id = Portal::value(
        token_request().json(&json!({"clientId":"other-reader","clientSecret":CLIENT_SECRET})),
        401,
    )
    .await;
    assert!(wrong_id.get("accessToken").is_none());
    let res = token_request()
        .json(&json!({"clientId":"fixture-reader","clientSecret":CLIENT_SECRET}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["cache-control"], "no-store");
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["expiresIn"], 300);
    assert_eq!(body["tokenType"], "Bearer");
    let token = body["accessToken"].as_str().unwrap();
    let public_api = p
        .http
        .get(p.path("/blueprints"))
        .bearer_auth(token)
        .send()
        .await
        .unwrap();
    assert_eq!(public_api.headers()["cache-control"], "private, no-store");
    let write = Portal::value(
        p.http
            .put(p.path("/blueprints/acme__service"))
            .bearer_auth(token)
            .json(&json!({"title":"Updated blueprint"})),
        501,
    )
    .await;
    assert_eq!(write["ok"], false);
    let list = Portal::value(
        p.http
            .get(p.path("/blueprints/acme__service/entities"))
            .bearer_auth(token),
        200,
    )
    .await;
    assert_eq!(list["entities"].as_array().unwrap().len(), 1);
    assert_eq!(list["entities"][0]["properties"], json!({}));
    assert_eq!(list["entities"][0]["relations"]["upstream"], Value::Null);
    Portal::value(
        p.http
            .get(p.path("/blueprints/acme__service/entities/team%2Fledger"))
            .bearer_auth(token),
        404,
    )
    .await;
    Portal::value(
        p.http
            .get(format!("{}/x/other/v1/blueprints", p.url))
            .bearer_auth(token),
        401,
    )
    .await;
    Portal::value(
        p.http
            .get(format!("{}/v1/entities", p.url))
            .bearer_auth(token),
        401,
    )
    .await;
    Portal::value(
        p.http
            .get(p.path("/blueprints"))
            .bearer_auth(format!("{token}a")),
        401,
    )
    .await;
}

#[test]
fn a_refused_config_names_the_setting() {
    let output = std::process::Command::new(SURFACE)
        .env("SEIKIKA_SURFACE_PROTOCOL", "v1")
        .env("SEIKIKA_SURFACE_KEY", "k".repeat(64))
        .env("SEIKIKA_API_URL", "http://127.0.0.1:9")
        .env("SEIKIKA_SURFACE_CONFIG", r#"{"includeImport":true}"#)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains("seikika-surface-port: invalid config: unknown field `includeImport`"),
        "{said}"
    );
}
