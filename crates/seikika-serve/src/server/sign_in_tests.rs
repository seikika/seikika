//! The settings of browser sign-in: what each does, and what stops the server.

use super::{AuthConfig, MemorySessions, Mode, SignIn, sign_in_config};

#[test]
fn browser_sign_in_is_configured_whole_or_not_at_all() {
    let configured = |mode, vars: &[(&str, &str)]| {
        let mut auth = AuthConfig::from_env(mode);
        auth.issuer = Some("https://id.example".into());
        sign_in_config(&auth, |key| {
            let var = vars.iter().find(|(k, _)| *k == key);
            var.map(|(_, v)| (*v).to_owned())
        })
    };
    assert!(configured(Mode::Oidc, &[]).unwrap().is_none());
    let client = ("SEIKIKA_OIDC_CLIENT_ID", "portal");
    let config = configured(Mode::Oidc, &[client]).unwrap().unwrap();
    assert_eq!(config.scopes, ["email", "profile"]);
    assert_eq!(config.session_ttl.as_secs(), 12 * 3600);
    let given = [
        client,
        ("SEIKIKA_SESSION_TTL", "2d"),
        ("SEIKIKA_PUBLIC_URL", "https://portal.example"),
    ];
    let config = configured(Mode::Oidc, &given).unwrap().unwrap();
    assert_eq!(config.session_ttl.as_secs(), 2 * 24 * 3600);
    assert_eq!(config.public_url, "https://portal.example");
    for (mode, vars) in [
        (Mode::Token, vec![client]),
        (Mode::Dev, vec![client]),
        (Mode::Oidc, vec![("SEIKIKA_OIDC_CLIENT_SECRET", "s")]),
        (Mode::Oidc, vec![("SEIKIKA_SESSION_TTL", "1h")]),
        (Mode::Oidc, vec![client, ("SEIKIKA_SESSION_TTL", "soon")]),
        (Mode::Oidc, vec![client, ("SEIKIKA_SESSION_TTL", "1m")]),
        (Mode::Oidc, vec![client, ("SEIKIKA_SESSION_TTL", "31d")]),
        (Mode::Oidc, vec![client, ("SEIKIKA_GITHUB_CLIENT_ID", "g")]),
        (Mode::Token, vec![("SEIKIKA_GITHUB_CLIENT_SECRET", "s")]),
        (Mode::GitHub, vec![client]),
        (Mode::GitHub, vec![("SEIKIKA_SUBJECT_CLAIM", "login")]),
        (Mode::GitHub, vec![("SEIKIKA_SUBJECT_EXTERNAL_ID", "idp")]),
        (Mode::GitHub, vec![("SEIKIKA_AUDIENCE", "api")]),
        (Mode::GitHub, vec![("SEIKIKA_SESSION_TTL", "1m")]),
    ] {
        assert!(configured(mode, &vars).is_err(), "{vars:?}");
    }
    let app = ("SEIKIKA_GITHUB_CLIENT_ID", "g");
    let secret = ("SEIKIKA_GITHUB_CLIENT_SECRET", "s");
    let url = ("SEIKIKA_PUBLIC_URL", "https://portal.example");
    // GitHub mode is sign-in, so a part left out stops the server.
    for (vars, whole) in [
        (vec![app, secret, url], true),
        (vec![app, secret], false),
        (vec![app, url], false),
        (vec![secret, url], false),
    ] {
        let config = configured(Mode::GitHub, &vars).unwrap().unwrap();
        let made = SignIn::new(config, Box::<MemorySessions>::default());
        assert_eq!(made.is_ok(), whole, "{vars:?}");
    }
}
