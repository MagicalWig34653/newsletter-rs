//! Sperre nach gescheiterten Anmeldungen (Konzept Mehrfach-Newsletter 9.4, Werte wie thermoctl-fleet):
//! je Adresse 5 Fehlversuche in 15 Minuten → 15 Minuten gesperrt, je Konto 50 in 24 Stunden → 60 Minuten.
//! Im Speicher: Jede Replik zählt für sich (Standard ist eine), ein Neustart hebt die Sperren auf. Beim Wechsel auf den
//! Ersatz (bevorzugter Node ausgefallen oder zurück, Swarm mit `app-bevorzugt` und `app`) beginnen die Zähler der
//! Anmeldesperre neu, weil die andere Instanz sie nicht kennt. Bei mehreren Repliken begrenzt der TLS-Proxy
//! (deploy/proxy/nginx.conf.example, Ratelimit für die Anmeldung); kein gemeinsamer Zähler in der Datenbank.

use chrono::{DateTime, Duration, Utc};
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Clone, Copy)]
pub struct Regel {
    fehlversuche: usize,
    fenster_min: i64,
    sperre_min: i64,
}

pub const ADRESSE: Regel = Regel {
    fehlversuche: 5,
    fenster_min: 15,
    sperre_min: 15,
};

pub const KONTO: Regel = Regel {
    fehlversuche: 50,
    fenster_min: 24 * 60,
    sperre_min: 60,
};

#[derive(Default)]
struct Eintrag {
    versuche: Vec<DateTime<Utc>>,
    gesperrt_bis: Option<DateTime<Utc>>,
    /// Gerade in Prüfung: zählt wie ein Fehlversuch, sonst kämen gleichzeitige Anfragen an der Sperre vorbei.
    laufend: usize,
}

/// Ein laufender Versuch; der Platz wird beim Verwerfen wieder frei.
pub struct Versuch<'a> {
    sperren: &'a Sperren,
    schluessel: Vec<String>,
}

impl Drop for Versuch<'_> {
    fn drop(&mut self) {
        let mut m = self.sperren.0.lock().unwrap_or_else(|e| e.into_inner());
        for k in &self.schluessel {
            if let Some(e) = m.get_mut(k) {
                e.laufend = e.laufend.saturating_sub(1);
            }
        }
    }
}

#[derive(Default)]
pub struct Sperren(Mutex<HashMap<String, Eintrag>>);

impl Sperren {
    /// Ende der laufenden Sperre, falls es eine gibt.
    pub fn gesperrt_bis(&self, schluessel: &str, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.get(schluessel)?.gesperrt_bis.filter(|bis| *bis > now)
    }

    /// Belegt vor der Prüfung einen Versuch je Schlüssel. `Err(Stelle)`: Fehlversuche und laufende Prüfungen
    /// haben die Grenze dieses Schlüssels schon erreicht.
    pub fn versuch(
        &self,
        schluessel: &[(&str, Regel)],
        now: DateTime<Utc>,
    ) -> Result<Versuch<'_>, usize> {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for (i, (k, regel)) in schluessel.iter().enumerate() {
            let voll = m.get(*k).is_some_and(|e| {
                let gezaehlt = e
                    .versuche
                    .iter()
                    .filter(|t| now - **t < Duration::minutes(regel.fenster_min))
                    .count();
                gezaehlt + e.laufend >= regel.fehlversuche
            });
            if voll {
                return Err(i);
            }
        }
        for (k, _) in schluessel {
            m.entry(k.to_string()).or_default().laufend += 1;
        }
        Ok(Versuch {
            sperren: self,
            schluessel: schluessel.iter().map(|(k, _)| k.to_string()).collect(),
        })
    }

    /// Zählt einen Fehlversuch. `Some(Ende)` genau dann, wenn dieser Versuch die Sperre ausgelöst hat.
    pub fn fehlversuch(
        &self,
        schluessel: &str,
        regel: Regel,
        now: DateTime<Utc>,
    ) -> Option<DateTime<Utc>> {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if m.len() > 10_000 {
            m.retain(|_, e| {
                e.laufend > 0
                    || e.gesperrt_bis.is_some_and(|bis| bis > now)
                    || e.versuche
                        .last()
                        .is_some_and(|t| now - *t < Duration::hours(24))
            });
        }
        let e = m.entry(schluessel.to_string()).or_default();
        e.versuche
            .retain(|t| now - *t < Duration::minutes(regel.fenster_min));
        e.versuche.push(now);
        if e.versuche.len() < regel.fehlversuche {
            return None;
        }
        e.versuche.clear();
        let bis = now + Duration::minutes(regel.sperre_min);
        e.gesperrt_bis = Some(bis);
        Some(bis)
    }
}
