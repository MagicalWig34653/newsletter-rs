//! Absendername der Mails: Standard aus `NEWSLETTER_SENDER_NAME`, in der Verwaltung änderbar (Tabelle `settings`).
//! Alle Teile des Programms (Web, Versand, SMTP) halten dieselbe Instanz; eine Änderung gilt sofort ohne Neustart.

use crate::store::{Store, StoreError};
use std::sync::{Arc, RwLock};

const NAME: &str = "sender_name";

#[derive(Clone, Debug)]
pub struct Absender(Arc<RwLock<String>>);

impl From<&str> for Absender {
    fn from(s: &str) -> Self {
        Absender(Arc::new(RwLock::new(s.to_string())))
    }
}

impl From<String> for Absender {
    fn from(s: String) -> Self {
        Absender(Arc::new(RwLock::new(s)))
    }
}

/// Prüft einen neuen Absendernamen; die Meldung ist für die Person in der Verwaltung gedacht.
pub fn pruefen(name: &str) -> Result<String, &'static str> {
    let n = name.trim();
    if n.is_empty() {
        return Err("Bitte einen Namen eintragen.");
    }
    if n.chars().count() > 80 {
        return Err("Der Name darf höchstens 80 Zeichen lang sein.");
    }
    if n.chars().any(char::is_control) {
        return Err("Der Name darf keine Zeilenumbrüche oder Steuerzeichen enthalten.");
    }
    Ok(n.to_string())
}

impl Absender {
    pub fn get(&self) -> String {
        self.0.read().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn set(&self, name: &str) {
        if let Ok(mut g) = self.0.write() {
            *g = name.to_string();
        }
    }

    /// Standard aus der Konfiguration; ein in der Verwaltung gespeicherter Name hat Vorrang.
    pub async fn laden(standard: &str, store: &Store) -> Result<Self, StoreError> {
        let a = Absender::from(standard);
        if let Some(n) = store.einstellung_lesen(NAME).await? {
            a.set(&n);
        }
        Ok(a)
    }

    /// Wie `laden`, aber ohne Fehler: Läuft die Migration als eigener Job, fehlt die Tabelle beim Start noch.
    /// Dann gilt vorerst der Standard, und im Hintergrund wird nachgeladen, sobald das Schema steht.
    pub async fn laden_nachsichtig(standard: &str, store: &Store) -> Self {
        let a = Absender::from(standard);
        if let Ok(Some(n)) = store.einstellung_lesen(NAME).await {
            a.set(&n);
            return a;
        }
        if store.einstellung_lesen(NAME).await.is_err() {
            let (a2, st) = (a.clone(), store.clone());
            tokio::spawn(async move {
                for _ in 0..360 {
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    if let Ok(v) = st.einstellung_lesen(NAME).await {
                        if let Some(n) = v {
                            a2.set(&n);
                        }
                        return;
                    }
                }
            });
        }
        a
    }

    /// Speichert den Namen und übernimmt ihn sofort.
    pub async fn speichern(&self, store: &Store, name: &str) -> Result<(), StoreError> {
        store.einstellung_setzen(NAME, name).await?;
        self.set(name);
        Ok(())
    }
}

impl Store {
    pub async fn einstellung_lesen(&self, name: &str) -> Result<Option<String>, StoreError> {
        Ok(
            sqlx::query_scalar("SELECT value FROM settings WHERE name = ?")
                .bind(name)
                .fetch_optional(self.pool())
                .await?,
        )
    }

    pub async fn einstellung_setzen(&self, name: &str, wert: &str) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO settings (name, value) VALUES (?, ?) \
             ON DUPLICATE KEY UPDATE value = VALUES(value)",
        )
        .bind(name)
        .bind(wert)
        .execute(self.pool())
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_wird_geprueft() {
        assert_eq!(pruefen("  Praxis am See ").unwrap(), "Praxis am See");
        assert!(pruefen("   ").is_err());
        assert!(pruefen("Zeile\numbruch").is_err());
        assert!(pruefen(&"x".repeat(81)).is_err());
    }

    #[test]
    fn klone_teilen_den_namen() {
        let a = Absender::from("Eins");
        let b = a.clone();
        a.set("Zwei");
        assert_eq!(b.get(), "Zwei");
    }
}
