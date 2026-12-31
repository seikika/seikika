//! The words that a closed setting takes, as 0.21.0 documented and accepted them. A deployment that
//! names one stops at startup when a release refuses it, and one that changes its meaning can open
//! a portal. A word may be added here with each release and never taken away.

use seikika_api::decisions::Checks;
use seikika_authz::authn::Mode;

#[test]
fn every_way_to_sign_in_of_0_21_0_is_still_the_same() {
    for (word, mode) in [
        ("dev", Mode::Dev),
        ("token", Mode::Token),
        ("iap-google", Mode::IapGoogle),
        ("cloudflare-access", Mode::CloudflareAccess),
        ("oidc", Mode::Oidc),
        ("github", Mode::GitHub),
    ] {
        assert_eq!(Mode::parse(word), Ok(mode), "SEIKIKA_AUTH_MODE={word}");
    }
    assert!(Mode::parse("none").is_err());
}

#[test]
fn every_way_to_check_permissions_of_0_21_0_is_still_the_same() {
    for (word, checks) in [
        ("", Checks::Snapshot),
        ("snapshot", Checks::Snapshot),
        ("verify", Checks::Verify),
        ("openfga", Checks::OpenFga),
    ] {
        let parsed = Checks::parse(word);
        assert_eq!(parsed, Ok(checks), "SEIKIKA_AUTHZ_CHECKS={word}");
    }
    assert!(Checks::parse("off").is_err());
}
