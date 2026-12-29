//! Notification email: one plain-text message to one person, over the operator's SMTP server.

use super::message::{Message, Origin};
use super::outside::Attempt;
use lettre::message::header::{ContentType, Header, HeaderName, HeaderValue};
use lettre::message::{Mailbox, MessageBuilder};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::extension::ClientId;
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use sha2::{Digest, Sha256};
use std::time::Duration;

/// Longest wait for each answer of the mail server.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The operator's mail server and sender.
pub(super) struct Email {
    from: Mailbox,
    server: AsyncSmtpTransport<Tokio1Executor>,
}

/// Tells mail systems that no person wrote this, so none answers it automatically (RFC 3834).
#[derive(Clone)]
struct AutoSubmitted;

impl Header for AutoSubmitted {
    fn name() -> HeaderName {
        HeaderName::new_from_ascii_str("Auto-Submitted")
    }
    fn parse(_: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(Self)
    }
    fn display(&self) -> HeaderValue {
        HeaderValue::new(Self::name(), "auto-generated".into())
    }
}

impl Email {
    /// # Errors
    ///
    /// What is wrong with the sender or the server's address.
    pub fn new(
        from: &str,
        server: &str,
        account: Option<(String, String)>,
    ) -> Result<Self, String> {
        let from: Mailbox = from
            .parse()
            .map_err(|_| "its from is not an email address")?;
        let url = reqwest::Url::parse(server).map_err(|_| "its server is not an address")?;
        let host = url.host_str().unwrap_or_default();
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        let loopback = bare == "localhost"
            || bare
                .parse()
                .is_ok_and(|ip: std::net::IpAddr| ip.is_loopback());
        let mut transport = match url.scheme() {
            "smtps" => AsyncSmtpTransport::<Tokio1Executor>::relay(bare),
            // Nothing between this process and the server could read it.
            "smtp" if loopback => {
                Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(bare).port(587))
            }
            "smtp" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(bare),
            _ => return Err("its server must start with smtps:// or smtp://".into()),
        }
        .map_err(|_| "its server's name cannot be used for TLS")?
        .timeout(Some(TIMEOUT))
        // Without a name, the client greets as [127.0.0.1]. Google recommends a domain name.
        .hello_name(ClientId::Domain(from.email.domain().to_owned()));
        if let Some(port) = url.port() {
            transport = transport.port(port);
        }
        if let Some((name, password)) = account {
            transport = transport.credentials(Credentials::new(name, password));
        }
        Ok(Self {
            from,
            server: transport.build(),
        })
    }

    /// Send `message` to `address` once.
    pub async fn send(&self, message: &Message, origin: &Origin, address: &str) -> Attempt {
        let Ok(to) = address.parse::<Address>() else {
            return Attempt::Refused("the catalog's email is not an address".into());
        };
        let Ok(mail) = self.compose(message, origin, to) else {
            return Attempt::Refused("the message could not be written as an email".into());
        };
        // Try the server first: a failure here means that nothing was sent, while one in the
        // middle of sending leaves that open.
        match self.server.test_connection().await {
            Ok(true) => {}
            Ok(false) => return Attempt::NotSent("the mail server is not ready".into(), None),
            Err(e) => {
                let said = match e.status() {
                    Some(code) => format!("it answered {code}"),
                    None => cause(&e),
                };
                return Attempt::NotSent(format!("no session with the mail server: {said}"), None);
            }
        }
        match self.server.send(mail).await {
            Ok(_) => Attempt::Sent,
            Err(e) => {
                let said = match e.status() {
                    Some(code) => format!("the mail server answered {code}"),
                    None => "the mail server's connection broke while sending".into(),
                };
                if e.is_transient() {
                    Attempt::NotSent(said, None)
                } else if e.is_permanent() {
                    Attempt::Refused(said)
                } else {
                    Attempt::Unclear(said)
                }
            }
        }
    }

    fn compose(
        &self,
        message: &Message,
        origin: &Origin,
        to: Address,
    ) -> Result<lettre::Message, lettre::error::Error> {
        // The same for each attempt, so a mail system that sees one twice can keep one.
        let person: String = Sha256::digest(to.to_string().to_lowercase().as_bytes())
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect();
        let id = format!("<{}.{person}@{}>", message.id, self.from.email.domain());
        MessageBuilder::new()
            .from(self.from.clone())
            .to(Mailbox::new(None, to))
            .subject(format!("[{}] {}", origin.title, message.title))
            .message_id(Some(id))
            .header(AutoSubmitted)
            .header(ContentType::TEXT_PLAIN)
            .body(text(message, origin))
    }
}

fn text(message: &Message, origin: &Origin) -> String {
    let mut text = format!(
        "{}\n\nAbout: {}\nSent by: {}\nSeverity: {}\n",
        message.title,
        message.entity,
        message.sender(origin),
        message.severity
    );
    if let Some(url) = &message.url {
        text.push_str(&format!("\nRead it in the portal: {url}\n"));
    }
    let settings = origin
        .page("#notifications?view=settings")
        .map_or_else(String::new, |url| format!(": {url}"));
    text.push_str(&format!(
        "\n-- \nYou can turn these emails off in your notification settings in {}{settings}\n",
        origin.title
    ));
    text
}

/// Why there is no connection, such as `Connection refused` or a certificate that does not match.
fn cause(e: &lettre::transport::smtp::Error) -> String {
    let mut last: &dyn std::error::Error = e;
    while let Some(source) = last.source() {
        last = source;
    }
    last.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_plain_text_that_cannot_add_headers() {
        let email = Email::new(
            "Portal <portal@acme.example>",
            "smtp://127.0.0.1:2525",
            None,
        );
        let message = Message {
            id: "ntf_1_7".into(),
            title: "Web is down\r\nBcc: everyone@acme.example é".into(),
            severity: "high".into(),
            entity: "service:web".into(),
            connector: Some("pager".into()),
            event: None,
            at: String::new(),
            url: Some("https://portal.example/#notifications".into()),
        };
        let origin = Origin {
            title: "Acme".into(),
            url: Some("https://portal.example".into()),
        };
        let to: Address = "ann@acme.example".parse().unwrap();
        let mail = email.unwrap().compose(&message, &origin, to).unwrap();
        assert_eq!(mail.envelope().to().len(), 1);
        let raw = String::from_utf8(mail.formatted()).unwrap();
        let (headers, body) = raw.split_once("\r\n\r\n").unwrap();
        assert!(!headers.to_lowercase().contains("\nbcc:"), "{headers}");
        assert!(
            headers.contains("Auto-Submitted: auto-generated"),
            "{headers}"
        );
        assert!(headers.contains("Message-ID: <ntf_1_7."), "{headers}");
        assert!(headers.contains("text/plain"), "{headers}");
        assert!(body.contains("#notifications"), "{body}");
    }

    #[tokio::test]
    async fn a_server_that_does_not_answer_says_why() {
        let port = {
            let unused = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            unused.local_addr().unwrap().port()
        };
        let email = Email::new(
            "portal@acme.example",
            &format!("smtp://127.0.0.1:{port}"),
            None,
        );
        let e = email.unwrap().server.test_connection().await.unwrap_err();
        assert!(cause(&e).contains("refused"), "{}", cause(&e));
    }

    #[test]
    fn a_server_is_reached_over_tls_unless_it_is_this_machine() {
        let new = |server| Email::new("portal@acme.example", server, None).map(drop);
        for good in [
            "smtps://mail.example",
            "smtp://mail.example:2587",
            "smtp://[::1]:25",
        ] {
            assert_eq!(new(good), Ok(()), "{good}");
        }
        assert!(new("https://mail.example").is_err());
        assert!(Email::new("nobody", "smtps://mail.example", None).is_err());
    }
}
