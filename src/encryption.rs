//! Encryption of the mail server passwords in the database (AES-256-GCM, concept customers, section 5).
//!
//! Stored as `v1:<key id>:<nonce>:<ciphertext>` (Base64 without padding). The key id is the first 8 hex characters
//! of the SHA-256 of the key: a wrong key is noticed instead of decrypting garbage.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use rand::RngCore;
use sha2::Digest;

/// The key from `NEWSLETTER_ENCRYPTION_KEY` (32 bytes, Base64).
#[derive(Clone)]
pub struct EncryptionKey {
    key: [u8; 32],
    id: String,
}

impl std::fmt::Debug for EncryptionKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "EncryptionKey({})", self.id)
    }
}

impl PartialEq for EncryptionKey {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id
    }
}
impl Eq for EncryptionKey {}

/// A stored password cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecryptError {
    /// Encrypted with a different key.
    OtherKey,
    /// Not a valid entry (damaged).
    Invalid,
}

impl std::fmt::Display for DecryptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            DecryptError::OtherKey => {
                "Das gespeicherte Passwort lässt sich nicht lesen (anderer Schlüssel). Bitte das Passwort neu eingeben."
            }
            DecryptError::Invalid => {
                "Das gespeicherte Passwort ist beschädigt. Bitte das Passwort neu eingeben."
            }
        })
    }
}

impl EncryptionKey {
    /// Reads the key (Base64, URL-safe too, exactly 32 bytes).
    pub fn from_text(text: &str) -> Result<Self, String> {
        let t = text.trim();
        let raw = STANDARD
            .decode(t)
            .or_else(|_| URL_SAFE_NO_PAD.decode(t.trim_end_matches('=')))
            .map_err(|_| {
                "NEWSLETTER_ENCRYPTION_KEY ist kein Base64-Wert (erzeugen mit: openssl rand -base64 32)"
                    .to_string()
            })?;
        let key: [u8; 32] = raw.try_into().map_err(|_| {
            "NEWSLETTER_ENCRYPTION_KEY muss genau 32 Byte lang sein (erzeugen mit: openssl rand -base64 32)"
                .to_string()
        })?;
        let id = crate::hilfe::hex(&sha2::Sha256::digest(key)[..4]);
        Ok(EncryptionKey { key, id })
    }

    /// Id of the key (first 8 hex characters of its SHA-256).
    pub fn id(&self) -> &str {
        &self.id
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
        crate::hilfe::hex(&m.finalize().into_bytes())
    }

    /// Encrypts with a fresh random nonce.
    pub fn encrypt(&self, plaintext: &str) -> String {
        let mut nonce = [0u8; 12];
        rand::rng().fill_bytes(&mut nonce);
        let ct = Aes256Gcm::new((&self.key).into())
            .encrypt(Nonce::from_slice(&nonce), plaintext.as_bytes())
            .expect("AES-GCM encrypts any length below 64 GiB");
        format!(
            "v1:{}:{}:{}",
            self.id,
            URL_SAFE_NO_PAD.encode(nonce),
            URL_SAFE_NO_PAD.encode(ct)
        )
    }

    /// Decrypts an entry written by [`EncryptionKey::encrypt`].
    pub fn decrypt(&self, stored: &str) -> Result<String, DecryptError> {
        let parts: Vec<&str> = stored.split(':').collect();
        let [v, id, nonce, ct] = parts[..] else {
            return Err(DecryptError::Invalid);
        };
        if v != "v1" {
            return Err(DecryptError::Invalid);
        }
        if id != self.id {
            return Err(DecryptError::OtherKey);
        }
        let nonce = URL_SAFE_NO_PAD
            .decode(nonce)
            .map_err(|_| DecryptError::Invalid)?;
        let ct = URL_SAFE_NO_PAD
            .decode(ct)
            .map_err(|_| DecryptError::Invalid)?;
        if nonce.len() != 12 {
            return Err(DecryptError::Invalid);
        }
        let clear = Aes256Gcm::new((&self.key).into())
            .decrypt(Nonce::from_slice(&nonce), ct.as_ref())
            .map_err(|_| DecryptError::Invalid)?;
        String::from_utf8(clear).map_err(|_| DecryptError::Invalid)
    }
}

/// Fixed key for tests (never in production).
#[cfg(any(test, feature = "testhilfen"))]
pub fn test_key() -> EncryptionKey {
    EncryptionKey::from_text("MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=").expect("test key")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_with_fresh_nonce() {
        let k = test_key();
        let a = k.encrypt("secret äöü");
        let b = k.encrypt("secret äöü");
        assert_ne!(a, b, "every encryption has its own nonce");
        assert!(a.starts_with(&format!("v1:{}:", k.id())), "{a}");
        assert!(!a.contains("secret"));
        assert_eq!(k.decrypt(&a).unwrap(), "secret äöü");
        assert_eq!(k.decrypt(&b).unwrap(), "secret äöü");
    }

    #[test]
    fn other_key_and_damaged() {
        let k = test_key();
        let other = EncryptionKey::from_text(&STANDARD.encode([7u8; 32])).unwrap();
        let g = k.encrypt("x");
        assert_eq!(other.decrypt(&g), Err(DecryptError::OtherKey));
        // Same key id, altered ciphertext: the authentication tag catches it.
        let mut broken = g.clone();
        broken.pop();
        broken.push(if g.ends_with('A') { 'B' } else { 'A' });
        assert_eq!(k.decrypt(&broken), Err(DecryptError::Invalid));
        assert_eq!(k.decrypt("plaintext"), Err(DecryptError::Invalid));
    }

    #[test]
    fn key_must_be_32_bytes_base64() {
        assert!(EncryptionKey::from_text("too-short").is_err());
        assert!(EncryptionKey::from_text(&STANDARD.encode([1u8; 16])).is_err());
        let e = EncryptionKey::from_text("@@@").unwrap_err();
        assert!(e.contains("openssl rand -base64 32"), "{e}");
        // URL-safe Base64 without padding works too.
        let k = EncryptionKey::from_text(&URL_SAFE_NO_PAD.encode([9u8; 32])).unwrap();
        assert_eq!(k.id().len(), 8);
    }
}
