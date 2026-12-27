//! Webhook requests: where one may go, how it is signed, and what the answer means.
//!
//! The portal runs inside a private network, so a webhook must not become a way to reach it. Every
//! address a name resolves to has to be public, the request goes to exactly those addresses, and
//! redirects are not followed. An operator can allow single internal receivers by host and port.

use super::message::{Message, Origin};
use super::outside::Attempt;
use aws_lc_rs::hmac;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use reqwest::{StatusCode, Url};
use seikika_model::manifest::WebhookFormat;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

/// Longest wait for a receiver's whole answer.
const TIMEOUT: Duration = Duration::from_secs(20);

/// Internal receivers an operator allowed, as lower-case host and port.
pub type Internal = Vec<(String, u16)>;

/// Read `SEIKIKA_NOTIFY_INTERNAL`: `host:port`, separated by commas.
///
/// # Errors
///
/// An entry that is not a host and a port.
pub fn parse_internal(raw: &str) -> Result<Internal, String> {
    raw.split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            entry
                .rsplit_once(':')
                .filter(|(host, _)| !host.is_empty() && !host.contains('/'))
                .and_then(|(host, port)| Some((bare(host), port.parse().ok()?)))
                .ok_or_else(|| {
                    format!("SEIKIKA_NOTIFY_INTERNAL takes host:port entries, not {entry:?}")
                })
        })
        .collect()
}

/// A host without the brackets of an IPv6 address, in lower case.
fn bare(host: &str) -> String {
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase()
}

/// One receiver, with its secrets resolved.
pub(super) struct Webhook {
    url: Url,
    key: Option<hmac::Key>,
    format: WebhookFormat,
}

impl Webhook {
    /// # Errors
    ///
    /// What is wrong with the address or the key, without repeating either.
    pub fn new(url: &str, secret: Option<&str>, format: WebhookFormat) -> Result<Self, String> {
        let url = Url::parse(url).map_err(|_| "its url is not a web address")?;
        if !matches!(url.scheme(), "https" | "http") || url.host_str().is_none() {
            return Err("its url is not a web address".into());
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err("its url may not hold a user name or password".into());
        }
        let key = match (format, secret) {
            (WebhookFormat::Slack, _) => None,
            (WebhookFormat::Json, None) => return Err("its secret could not be resolved".into()),
            (WebhookFormat::Json, Some(secret)) => Some(signing_key(secret)?),
        };
        Ok(Self { url, key, format })
    }

    /// Whether the receiver can recognize a request it already had.
    pub fn repeatable(&self) -> bool {
        self.format == WebhookFormat::Json
    }

    /// Send `message` once.
    pub async fn send(&self, message: &Message, origin: &Origin, internal: &Internal) -> Attempt {
        let host = bare(self.url.host_str().unwrap_or_default());
        let port = self.url.port_or_known_default().unwrap_or_default();
        let allowed = internal.contains(&(host.clone(), port));
        if self.url.scheme() != "https" && !allowed {
            return Attempt::Refused("its url must use https".into());
        }
        let addresses = match resolve(&host, port).await {
            Ok(found) => found,
            Err(e) => return e,
        };
        if !addresses.iter().all(|a| reachable(a.ip(), allowed)) {
            return Attempt::Refused(
                "its url leads to an internal address; an operator can allow one with SEIKIKA_NOTIFY_INTERNAL".into(),
            );
        }
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .resolve_to_addrs(self.url.host_str().unwrap_or_default(), &addresses)
            .timeout(TIMEOUT)
            .build();
        let Ok(client) = client else {
            return Attempt::NotSent("the request could not be prepared".into(), None);
        };
        let body = match self.format {
            WebhookFormat::Json => message.event_body(origin),
            WebhookFormat::Slack => message.slack_body(origin),
        }
        .to_string();
        let mut request = client
            .post(self.url.clone())
            .header("content-type", "application/json")
            .header("user-agent", "Seikika");
        if let Some(key) = &self.key {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            request = request
                .header("webhook-id", &message.id)
                .header("webhook-timestamp", now)
                .header("webhook-signature", sign(key, &message.id, now, &body));
        }
        match request.body(body).send().await {
            Ok(answer) => judge(answer.status(), answer.headers().get("retry-after")),
            Err(e) if e.is_connect() => {
                Attempt::NotSent("no secure connection to the receiver".into(), None)
            }
            Err(e) if e.is_timeout() => {
                Attempt::Unclear("the receiver did not answer in time".into())
            }
            Err(_) => Attempt::Unclear("the connection broke before an answer".into()),
        }
    }
}

/// The key of a `whsec_…` secret.
fn signing_key(secret: &str) -> Result<hmac::Key, String> {
    secret
        .trim()
        .strip_prefix("whsec_")
        .and_then(|encoded| STANDARD.decode(encoded).ok())
        .filter(|key| (24..=64).contains(&key.len()))
        .map(|key| hmac::Key::new(hmac::HMAC_SHA256, &key))
        .ok_or_else(|| "its secret must be whsec_ and 24 to 64 random bytes in base64".into())
}

/// The `webhook-signature` of a body, by the Standard Webhooks specification.
fn sign(key: &hmac::Key, id: &str, timestamp: u64, body: &str) -> String {
    let tag = hmac::sign(key, format!("{id}.{timestamp}.{body}").as_bytes());
    format!("v1,{}", STANDARD.encode(tag.as_ref()))
}

async fn resolve(host: &str, port: u16) -> Result<Vec<SocketAddr>, Attempt> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    let found = tokio::time::timeout(TIMEOUT, tokio::net::lookup_host((host, port))).await;
    match found {
        Ok(Ok(found)) => Some(found.collect::<Vec<_>>()).filter(|a| !a.is_empty()),
        _ => None,
    }
    .ok_or_else(|| Attempt::NotSent("the receiver's name could not be resolved".into(), None))
}

/// Whether a request may go to `ip`. `allowed` is an operator's word for this host and port, which
/// never covers link-local addresses, where cloud providers hand out credentials.
fn reachable(ip: IpAddr, allowed: bool) -> bool {
    let ip = ip.to_canonical();
    if !allowed {
        return public(ip);
    }
    let metadata = match ip {
        IpAddr::V4(ip) => ip.is_link_local() || ip == Ipv4Addr::new(100, 100, 100, 200),
        IpAddr::V6(ip) => {
            ip.is_unicast_link_local()
                || ip == Ipv6Addr::new(0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x254)
                || ip.segments()[..6] == [0x64, 0xff9b, 0, 0, 0, 0]
        }
    };
    !(metadata || ip.is_unspecified() || ip.is_multicast())
}

/// IPv4 networks that are not the public internet, from IANA's special-purpose registry.
const SPECIAL_V4: [([u8; 4], u32); 15] = [
    ([0, 0, 0, 0], 8),
    ([10, 0, 0, 0], 8),
    ([100, 64, 0, 0], 10),
    ([127, 0, 0, 0], 8),
    ([169, 254, 0, 0], 16),
    ([172, 16, 0, 0], 12),
    ([192, 0, 0, 0], 24),
    ([192, 0, 2, 0], 24),
    ([192, 88, 99, 0], 24),
    ([192, 168, 0, 0], 16),
    ([198, 18, 0, 0], 15),
    ([198, 51, 100, 0], 24),
    ([203, 0, 113, 0], 24),
    // Multicast, then reserved and broadcast.
    ([224, 0, 0, 0], 4),
    ([240, 0, 0, 0], 4),
];

/// Networks inside global unicast (`2000::/3`) that are special, or carry an IPv4 address or a
/// tunnel inside. Nothing outside `2000::/3` is public.
const SPECIAL_V6: [([u16; 2], u32); 4] = [
    ([0x2001, 0], 23),
    ([0x2001, 0xdb8], 32),
    ([0x2002, 0], 16),
    ([0x3fff, 0], 20),
];

/// Whether `ip` is an address on the public internet. Anything not known to be one is not.
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let ip = ip.to_bits();
            !SPECIAL_V4
                .iter()
                .any(|(net, len)| (ip ^ u32::from_be_bytes(*net)) >> (32 - len) == 0)
        }
        IpAddr::V6(ip) => {
            let [a, b, ..] = ip.segments();
            let head = |a: u16, b: u16| (u32::from(a) << 16) | u32::from(b);
            a >> 13 == 1
                && !SPECIAL_V6
                    .iter()
                    .any(|(net, len)| (head(a, b) ^ head(net[0], net[1])) >> (32 - len) == 0)
        }
    }
}

/// What an answer means. Only its status counts; its body is never read.
fn judge(status: StatusCode, retry_after: Option<&reqwest::header::HeaderValue>) -> Attempt {
    let said = format!("the receiver answered {}", status.as_u16());
    match status.as_u16() {
        200..=299 => Attempt::Sent,
        408 | 429 | 503 => {
            let wait = retry_after
                .and_then(|v| v.to_str().ok()?.trim().parse().ok())
                .map(|seconds: u64| Duration::from_secs(seconds.min(3600)));
            Attempt::NotSent(said, wait)
        }
        300..=399 => Attempt::Refused(format!("{said}: redirects are not followed")),
        500..=599 => Attempt::Unclear(said),
        _ => Attempt::Refused(said),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signature_matches_the_specification() {
        // The key and message of the specification's symmetric example.
        let key = signing_key("whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw").unwrap();
        let signed = sign(
            &key,
            "msg_p5jXN8AQM9LWM0D4loKWxJek",
            1_614_265_330,
            r#"{"test": 2432232314}"#,
        );
        assert_eq!(signed, "v1,g0hM9SsE+OTPJTGt/tmIKtSyZlE3uFJELVlNIOLJ1OE=");
        for bad in [
            "",
            "whsec_",
            "whsec_c2hvcnQ=",
            "MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw",
        ] {
            assert!(signing_key(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_public_addresses_are_reached() {
        for internal in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "192.0.0.192",
            "198.18.0.1",
            "198.19.255.1",
            "172.31.0.1",
            "203.0.113.9",
            "224.0.0.1",
            "240.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "::7f00:1",
            "64:ff9b::a00:1",
            "fe80::1",
            "fc00::1",
            "fd00:ec2::254",
            "ff02::1",
            "2001::1",
            "2001:db8::1",
            "2002:7f00:1::",
            "3fff::1",
        ] {
            assert!(!reachable(internal.parse().unwrap(), false), "{internal}");
        }
        for public in [
            "1.1.1.1",
            "93.184.215.14",
            "2606:4700::1111",
            "2a00:1450::1",
        ] {
            assert!(reachable(public.parse().unwrap(), false), "{public}");
        }
        assert!(reachable("10.0.0.5".parse().unwrap(), true));
        for never in [
            "169.254.169.254",
            "::ffff:169.254.169.254",
            "fe80::1",
            "fd00:ec2::254",
        ] {
            assert!(!reachable(never.parse().unwrap(), true), "{never}");
        }
    }

    #[test]
    fn internal_receivers_are_named_by_host_and_port() {
        assert_eq!(
            parse_internal("Hooks.internal:8080, [::1]:9000,").unwrap(),
            [
                ("hooks.internal".to_owned(), 8080),
                ("::1".to_owned(), 9000)
            ]
        );
        for bad in ["hooks.internal", "http://a:1", "a:port", ":80"] {
            assert!(parse_internal(bad).is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn a_url_that_names_an_internal_address_is_refused_however_it_is_written() {
        let origin = Origin {
            title: "Portal".into(),
            url: None,
        };
        let entry = seikika_store::notifications::Entry {
            id: "ntf_1".into(),
            source: "portal".into(),
            revision: 1,
            recipients: vec![],
            entity: "service:web".into(),
            message: serde_json::json!({"title": "t"}),
            at: 0,
            read: false,
        };
        let message = Message::new(&entry, &origin);
        for url in [
            "https://127.0.0.1/",
            "https://2130706433/",
            "https://0x7f.1/",
            "https://[::1]/",
            "https://[::ffff:169.254.169.254]/",
            "https://localhost/",
            "http://1.1.1.1/",
        ] {
            let hook = Webhook::new(url, None, WebhookFormat::Slack).unwrap();
            let sent = hook.send(&message, &origin, &vec![]).await;
            assert!(matches!(sent, Attempt::Refused(_)), "{url}: {sent:?}");
        }
    }
}
