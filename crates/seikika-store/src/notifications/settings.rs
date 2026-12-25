//! What each person set for their own notifications: senders they muted, and whether to email them.

use super::{Document, FileInbox, address};
use crate::StoreError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// One person's settings. The default is what someone who set nothing has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Muted sources, as `connector:<name>`, sorted.
    pub muted: Vec<String>,
    /// Whether to email them, where the portal sends email.
    pub email: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            muted: vec![],
            email: true,
        }
    }
}

/// A change to someone's settings. What it leaves out stays as it is.
#[derive(Debug, Clone, Default)]
pub struct SettingsChange {
    /// Sources to mute.
    pub mute: Vec<String>,
    /// Sources to hear from again; wins over `mute`.
    pub unmute: Vec<String>,
    /// Turn email on or off.
    pub email: Option<bool>,
}

impl Settings {
    fn apply(&mut self, change: &SettingsChange) {
        let muted: BTreeSet<&String> = self
            .muted
            .iter()
            .chain(&change.mute)
            .filter(|s| !change.unmute.contains(s))
            .collect();
        self.muted = muted.into_iter().cloned().collect();
        self.email = change.email.unwrap_or(self.email);
    }
}

impl FileInbox {
    /// What `reader` set.
    pub fn settings(&self, reader: &str) -> Result<Settings, StoreError> {
        let mut doc = self.load()?;
        Ok(doc.settings.remove(&address(reader)).unwrap_or_default())
    }

    /// Change what `reader` set, and return the result.
    pub fn change_settings(
        &self,
        reader: &str,
        change: &SettingsChange,
    ) -> Result<Settings, StoreError> {
        let mut result = Settings::default();
        self.update(|doc: &mut Document| {
            let settings = doc.settings.entry(address(reader)).or_default();
            settings.apply(change);
            result = settings.clone();
            true
        })?;
        Ok(result)
    }
}

#[cfg(feature = "postgres")]
mod postgres {
    use super::*;
    use crate::PgStore;
    use crate::pg::err;
    use sqlx::Row;

    impl PgStore {
        /// What `reader` set in this portal.
        pub async fn notification_settings(
            &self,
            portal: &str,
            reader: &str,
        ) -> Result<Settings, StoreError> {
            let row = sqlx::query(
                "SELECT muted, email FROM seikika.notification_settings
                 WHERE portal = $1 AND reader = $2",
            )
            .bind(portal)
            .bind(address(reader))
            .fetch_optional(&self.pool)
            .await
            .map_err(err)?;
            Ok(row.map_or_else(Settings::default, |r| Settings {
                muted: r.get(0),
                email: r.get(1),
            }))
        }

        /// Change what `reader` set, and return the result. Changes made at once both hold.
        pub async fn change_notification_settings(
            &self,
            portal: &str,
            reader: &str,
            change: &SettingsChange,
        ) -> Result<Settings, StoreError> {
            let mut first = Settings::default();
            first.apply(change);
            let row = sqlx::query(
                "INSERT INTO seikika.notification_settings AS s (portal, reader, muted, email)
                 VALUES ($1, $2, $3, $4)
                 ON CONFLICT (portal, reader) DO UPDATE SET
                     muted = ARRAY(SELECT DISTINCT m FROM unnest(s.muted || EXCLUDED.muted) m
                                   WHERE m <> ALL($5) ORDER BY m),
                     email = coalesce($6, s.email)
                 RETURNING muted, email",
            )
            .bind(portal)
            .bind(address(reader))
            .bind(&first.muted)
            .bind(first.email)
            .bind(&change.unmute)
            .bind(change.email)
            .fetch_one(&self.pool)
            .await
            .map_err(err)?;
            Ok(Settings {
                muted: row.get(0),
                email: row.get(1),
            })
        }
    }
}
