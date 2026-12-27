//! What a message outside the portal says: the title, what it is about, who sent it and a link.
//!
//! It leaves out the body and a connector's own link. A message that left the portal stays where it
//! went, whatever its reader may see later, so the rest is read in the portal, which checks again.

use seikika_store::notifications::Entry;
use serde_json::{Value, json};

/// This portal, as its messages name it.
#[derive(Debug, Clone)]
pub(super) struct Origin {
    /// The portal's title, on one line.
    pub title: String,
    /// `https://portal.example.com`, when the server knows it.
    pub url: Option<String>,
}

/// One notification, ready to send.
#[derive(Debug, Clone)]
pub(super) struct Message {
    /// The same for every attempt, and different once the notification changes.
    pub id: String,
    pub title: String,
    pub severity: String,
    pub entity: String,
    /// The connector that sent it; `None` for the portal's own.
    pub connector: Option<String>,
    pub event: Option<String>,
    pub at: String,
    /// Where to read and act on it.
    pub url: Option<String>,
}

/// Percent-encode as the UI's `encodeURIComponent` does.
fn component(raw: &str) -> String {
    let mut out = String::new();
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

impl Origin {
    /// The address of a page, such as `#notifications`.
    pub fn page(&self, fragment: &str) -> Option<String> {
        let url = self.url.as_deref()?.trim_end_matches('/');
        Some(format!("{url}/{fragment}"))
    }
}

impl Message {
    /// What `entry` says outside the portal.
    pub fn new(entry: &Entry, origin: &Origin) -> Self {
        let text = |key: &str| entry.message[key].as_str().map(str::to_owned);
        let page = match (text("run"), text("campaign")) {
            (None, Some(campaign)) => format!("#campaign/{}", component(&campaign)),
            (Some(run), _) => format!(
                "#actions?run={}&entity={}",
                component(&run),
                component(&entry.entity)
            ),
            (None, None) => "#notifications".into(),
        };
        Self {
            id: format!("{}_{}", entry.id, entry.revision),
            title: text("title").unwrap_or_default().replace('\n', " "),
            severity: text("severity").unwrap_or_else(|| "normal".into()),
            entity: entry.entity.clone(),
            connector: entry.source.strip_prefix("connector:").map(str::to_owned),
            event: text("event"),
            at: seikika_connect::hub::rfc3339(u64::try_from(entry.at).unwrap_or_default()),
            url: origin.page(&page),
        }
    }

    /// Who sent it, in words.
    pub fn sender(&self, origin: &Origin) -> String {
        match &self.connector {
            Some(name) => format!("{name}, through {}", origin.title),
            None => origin.title.clone(),
        }
    }

    /// The body of a `json` webhook request.
    pub fn event_body(&self, origin: &Origin) -> Value {
        let mut data = json!({
            "id": self.id, "title": self.title, "severity": self.severity, "entity": self.entity,
            "source": match &self.connector {
                Some(name) => json!({"type": "connector", "name": name}),
                None => json!({"type": "portal"}),
            },
            "portal": origin.title,
        });
        for (key, value) in [("event", &self.event), ("url", &self.url)] {
            if let Some(value) = value {
                data[key] = json!(value);
            }
        }
        json!({"type": "notification", "timestamp": self.at, "data": data})
    }

    /// The body of a `slack` webhook request. Slack reads `<…>` as links and mentions, so what a
    /// sender wrote is escaped and cannot notify a whole channel.
    pub fn slack_body(&self, origin: &Origin) -> Value {
        let escape = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        };
        let mut text = match self.severity.as_str() {
            "critical" => "Critical: ".to_owned(),
            "high" => "High: ".to_owned(),
            _ => String::new(),
        };
        text.push_str(&escape(&self.title));
        text.push_str(&format!(
            "\nAbout {}. Sent by {}.",
            escape(&self.entity),
            escape(&self.sender(origin))
        ));
        if let Some(url) = &self.url {
            text.push_str(&format!("\n<{}|Open in the portal>", escape(url)));
        }
        json!({"text": text})
    }
}
