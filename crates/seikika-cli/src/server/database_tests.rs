//! Tests of the start against PostgreSQL. A contract requires each test in `server.rs` to run in
//! CI's workspace job, which has no database, so they are here.

use super::tests::with_model;
use super::{AuthConfig, Authenticator, Holder, Mode, PgPats, start_authz};
use seikika_authz::authn;

/// A login can go to somebody else, and a token must not go with it.
#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this: it needs SEIKIKA_TEST_DATABASE_URL"]
async fn a_stored_token_answers_as_its_first_holder() {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").unwrap();
    let pg = seikika_store::PgStore::connect(&url).await.unwrap();
    let token = authn::new_pat().unwrap();
    let hash = authn::pat_hash(&token);
    let made = pg.create_token(&hash, "ada", None, None, None).await;
    made.unwrap();
    let mut config = AuthConfig::from_env(Mode::Token);
    config.static_pats.clear();
    let signed_in = Authenticator::new(config, Some(Box::new(PgPats(pg))));
    let person = |id: &str| Holder {
        user: "user:ada".into(),
        ids: vec![id.to_owned()],
    };
    let holder = async || {
        let bearer = |name: &str| (name == "authorization").then(|| format!("Bearer {token}"));
        let identity = signed_in.authenticate(bearer).await.unwrap();
        assert_eq!(identity.subject, "ada");
        identity.holder
    };
    assert_eq!(holder().await, None);
    // The second one has the login now.
    for id in ["idp:1", "idp:2"] {
        let named = |name: &str| (name == "ada").then(|| person(id));
        signed_in.hold_tokens(named).await.unwrap();
        assert_eq!(holder().await, Some(person("idp:1")));
    }
}

/// Either store could hold the permissions that people have now.
#[tokio::test]
#[ignore = "scripts/m2-acceptance.sh runs this: it needs SEIKIKA_TEST_DATABASE_URL"]
async fn a_database_that_names_two_openfga_stores_stops_the_start() {
    let url = std::env::var("SEIKIKA_TEST_DATABASE_URL").unwrap();
    let pg = seikika_store::PgStore::connect(&url).await.unwrap();
    let model =
        "model\n  schema 1.1\ntype user\ntype group\n  relations\n    define member: [user]\n";
    let (dir, manifest) = with_model(model);
    let mut tx = pg.authz_bootstrap().await.unwrap();
    let viewed = seikika_authz::openfga::install_tuple_view_on(&mut tx, "01VIEW").await;
    viewed.unwrap();
    let bound = seikika_store::PgStore::bind_authz_store(&mut tx, "demo", "01BOUND").await;
    bound.unwrap();
    tx.commit().await.unwrap();
    let started = start_authz(dir.path(), &manifest, Some(&pg), Some(&url)).await;
    let error = started.err().unwrap();
    assert!(error.contains("disagrees"), "{error}");
}
