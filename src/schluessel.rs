//! Verschlüsselung der Mailserver-Passwörter in der Datenbank (AES-256-GCM, Konzept Mandanten, Abschnitt 5).
//!
//! Gespeichert wird `v1:<Kennung>:<Nonce>:<Geheimtext>` (Base64 ohne Auffüllung). Die Kennung sind die ersten
//! 8 Hex-Zeichen des SHA-256 des Schlüssels: Ein falscher Schlüssel fällt auf, statt Unsinn zu entschlüsseln.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use rand::RngCore;
use sha2::Digest;

/// Der Schlüssel aus `NEWSLETTER_ENCRYPTION_KEY` (32 Byte, Base64).
#[derive(Clone)]
pub struct Schluessel {
    key: [u8; 32],
    kennung: String,
}

impl std::fmt::Debug for Schluessel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Schluessel({})", self.kennung)
    }
}

impl PartialEq for Schluessel {
    fn eq(&self, o: &Self) -> bool {
        self.kennung == o.kennung
    }
}
impl Eq for Schluessel {}

/// Gespeichertes Passwort lässt sich nicht lesen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lesefehler {
    /// Mit einem anderen Schlüssel verschlüsselt.
    AndererSchluessel,
    /// Kein gültiger Eintrag (beschädigt).
    Ungueltig,
}

impl std::fmt::Display for Lesefehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Lesefehler::AndererSchluessel => {
                "Das gespeicherte Passwort lässt sich nicht lesen (anderer Schlüssel). Bitte das Passwort neu eingeben."
            }
            Lesefehler::Ungueltig => {
                "Das gespeicherte Passwort ist beschädigt. Bitte das Passwort neu eingeben."
            }
        })
    }
}

impl Schluessel {
    /// Liest den Schlüssel (Base64, auch URL-sicher, genau 32 Byte).
    pub fn aus_text(text: &str) -> Result<Self, String> {
        let t = text.trim();
        let roh = STANDARD
            .decode(t)
            .or_else(|_| URL_SAFE_NO_PAD.decode(t.trim_end_matches('=')))
            .map_err(|_| {
                "NEWSLETTER_ENCRYPTION_KEY ist kein Base64-Wert (erzeugen mit: openssl rand -base64 32)"
                    .to_string()
            })?;
        let key: [u8; 32] = roh.try_into().map_err(|_| {
            "NEWSLETTER_ENCRYPTION_KEY muss genau 32 Byte lang sein (erzeugen mit: openssl rand -base64 32)"
                .to_string()
        })?;
        let kennung = hex8(&sha2::Sha256::digest(key));
        Ok(Schluessel { key, kennung })
    }

    /// Kennung des Schlüssels (erste 8 Hex-Zeichen seines SHA-256).
    pub fn kennung(&self) -> &str {
        &self.kennung
    }

    /// HMAC-SHA256 (hex) over `label` and `data`, keyed with a key derived from this one; proves that an answer
    /// comes from an installation with the same key (check of a customer address).
    pub fn mac(&self, label: &str, data: &str) -> String {
        use hmac::Mac;
        let derived = sha2::Sha256::new()
            .chain_update(b"newsletter-mac\n")
            .chain_update(self.key)
            .finalize();
        let mut m = <hmac::Hmac<sha2::Sha256> as hmac::KeyInit>::new_from_slice(&derived)
            .expect("HMAC takes any key length");
        m.update(label.as_bytes());
        m.update(b"\n");
        m.update(data.as_bytes());
        m.finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Verschlüsselt mit einer neuen Zufalls-Nonce.
    pub fn verschluesseln(&self, klartext: &str) -> String {
        let mut nonce = [0u8; 12];
        rand::rng().fill_bytes(&mut nonce);
        let ct = Aes256Gcm::new((&self.key).into())
            .encrypt(Nonce::from_slice(&nonce), klartext.as_bytes())
            .expect("AES-GCM verschlüsselt jede Länge unter 64 GiB");
        format!(
            "v1:{}:{}:{}",
            self.kennung,
            URL_SAFE_NO_PAD.encode(nonce),
            URL_SAFE_NO_PAD.encode(ct)
        )
    }

    /// Entschlüsselt einen Eintrag aus [`Schluessel::verschluesseln`].
    pub fn entschluesseln(&self, gespeichert: &str) -> Result<String, Lesefehler> {
        let teile: Vec<&str> = gespeichert.split(':').collect();
        let [v, kennung, nonce, ct] = teile[..] else {
            return Err(Lesefehler::Ungueltig);
        };
        if v != "v1" {
            return Err(Lesefehler::Ungueltig);
        }
        if kennung != self.kennung {
            return Err(Lesefehler::AndererSchluessel);
        }
        let nonce = URL_SAFE_NO_PAD
            .decode(nonce)
            .map_err(|_| Lesefehler::Ungueltig)?;
        let ct = URL_SAFE_NO_PAD
            .decode(ct)
            .map_err(|_| Lesefehler::Ungueltig)?;
        if nonce.len() != 12 {
            return Err(Lesefehler::Ungueltig);
        }
        let klar = Aes256Gcm::new((&self.key).into())
            .decrypt(Nonce::from_slice(&nonce), ct.as_ref())
            .map_err(|_| Lesefehler::Ungueltig)?;
        String::from_utf8(klar).map_err(|_| Lesefehler::Ungueltig)
    }
}

fn hex8(b: &[u8]) -> String {
    b.iter().take(4).map(|x| format!("{x:02x}")).collect()
}

/// Fester Schlüssel für Tests (nie im Betrieb).
#[cfg(any(test, feature = "testhilfen"))]
pub fn test_schluessel() -> Schluessel {
    Schluessel::aus_text("MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=").expect("Testschlüssel")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hin_und_zurueck_mit_neuer_nonce() {
        let k = test_schluessel();
        let a = k.verschluesseln("geheim äöü");
        let b = k.verschluesseln("geheim äöü");
        assert_ne!(a, b, "jede Verschlüsselung mit eigener Nonce");
        assert!(a.starts_with(&format!("v1:{}:", k.kennung())), "{a}");
        assert!(!a.contains("geheim"));
        assert_eq!(k.entschluesseln(&a).unwrap(), "geheim äöü");
        assert_eq!(k.entschluesseln(&b).unwrap(), "geheim äöü");
    }

    #[test]
    fn anderer_schluessel_und_beschaedigt() {
        let k = test_schluessel();
        let anderer = Schluessel::aus_text(&STANDARD.encode([7u8; 32])).unwrap();
        let g = k.verschluesseln("x");
        assert_eq!(
            anderer.entschluesseln(&g),
            Err(Lesefehler::AndererSchluessel)
        );
        // Gleiche Kennung, veränderter Geheimtext: die Prüfsumme schlägt an.
        let mut kaputt = g.clone();
        kaputt.pop();
        kaputt.push(if g.ends_with('A') { 'B' } else { 'A' });
        assert_eq!(k.entschluesseln(&kaputt), Err(Lesefehler::Ungueltig));
        assert_eq!(k.entschluesseln("klartext"), Err(Lesefehler::Ungueltig));
    }

    #[test]
    fn schluessel_muss_32_byte_base64_sein() {
        assert!(Schluessel::aus_text("zu-kurz").is_err());
        assert!(Schluessel::aus_text(&STANDARD.encode([1u8; 16])).is_err());
        let e = Schluessel::aus_text("@@@").unwrap_err();
        assert!(e.contains("openssl rand -base64 32"), "{e}");
        // URL-sicheres Base64 ohne Auffüllung geht auch.
        let k = Schluessel::aus_text(&URL_SAFE_NO_PAD.encode([9u8; 32])).unwrap();
        assert_eq!(k.kennung().len(), 8);
    }
}
