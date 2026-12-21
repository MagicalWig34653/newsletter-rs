//! Mailserver und Absender als Datensätze (Konzept Mandanten): mehrere je Mandant, genau einer ist Standard,
//! Passwort verschlüsselt ([`crate::schluessel`]), Versandgrenzen je Mailserver. Einmalige Übernahme der
//! bisherigen Werte aus der Umgebung ([`env_uebernehmen`]).

use crate::config::SmtpTls;
use crate::schluessel::Schluessel;
use crate::store::{Store, StoreError, millis};
use crate::versand::Limits;
use chrono::{DateTime, NaiveDateTime, Utc};
use sqlx::Row;

/// Stufe 1 kennt nur den Mandanten 1 (Konzept, Abschnitt 8).
pub const MANDANT: u64 = 1;

/// Ein Mailserver, wie er in der Datenbank steht. `passwort` ist verschlüsselt.
#[derive(Clone, PartialEq, Eq)]
pub struct Mailserver {
    pub id: u64,
    pub mandant_id: u64,
    pub bezeichnung: String,
    pub host: String,
    pub port: u16,
    pub tls: SmtpTls,
    pub benutzer: String,
    pub passwort: Option<String>,
    pub absender_name: String,
    pub absender_adresse: String,
    pub antwort_an: String,
    pub grenzen: Limits,
    pub standard: bool,
    pub updated_at: NaiveDateTime,
    /// Shared server of the operator. `mandant_id` is then the customer it is seen by (0 for the operator view).
    pub global: bool,
}

impl std::fmt::Debug for Mailserver {
    // Auch das verschlüsselte Passwort gehört nicht ins Log.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mailserver")
            .field("id", &self.id)
            .field("bezeichnung", &self.bezeichnung)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("tls", &self.tls)
            .field("benutzer", &self.benutzer)
            .field("passwort", &self.passwort.as_ref().map(|_| "***"))
            .field("absender", &self.absender_adresse)
            .finish()
    }
}

impl Mailserver {
    /// Braucht der Server ein Passwort, das noch fehlt? (z. B. nach der Übernahme ohne `SMTP_PASS`)
    pub fn passwort_fehlt(&self) -> bool {
        !self.benutzer.is_empty() && self.passwort.is_none()
    }

    /// Ob der gespeicherte Absendername die heutige Prüfung nicht bestünde.
    pub fn absender_mit_adresse(&self) -> bool {
        name_mit_adresse(&self.absender_name)
    }

    /// Für die Oberfläche: alles außer dem Passwort; stattdessen nur, ob eines gespeichert ist und ob es sich
    /// mit dem aktuellen Schlüssel lesen lässt.
    pub fn json(&self, s: &Schluessel, in_benutzung: u64) -> serde_json::Value {
        if self.global {
            return self.customer_json(in_benutzung);
        }
        self.full_json(s, in_benutzung)
    }

    /// A shared server as a customer sees it: no target, no account, no password state.
    pub fn customer_json(&self, in_use: u64) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "global": true,
            "bezeichnung": self.bezeichnung,
            "absender_name": self.absender_name,
            "absender_adresse": self.absender_adresse,
            "antwort_an": self.antwort_an,
            "pro_minute": self.grenzen.per_minute,
            "pro_stunde": self.grenzen.per_hour,
            "pro_tag": self.grenzen.per_day,
            "standard": self.standard,
            "in_benutzung": in_use,
        })
    }

    /// Everything but the password; for a shared server only the operator may get this.
    pub fn full_json(&self, s: &Schluessel, in_benutzung: u64) -> serde_json::Value {
        let lesbar = self
            .passwort
            .as_deref()
            .map(|p| s.entschluesseln(p).err().map(|e| e.to_string()));
        serde_json::json!({
            "id": self.id,
            "global": self.global,
            "bezeichnung": self.bezeichnung,
            "host": self.host,
            "port": self.port,
            "tls": tls_text(self.tls),
            "benutzer": self.benutzer,
            "passwort_gespeichert": self.passwort.is_some(),
            "passwort_fehlt": self.passwort_fehlt(),
            "passwort_problem": lesbar.clone().flatten(),
            // Eine Wahrheit für Karte und Dialog: gespeichert, fehlt oder nicht lesbar (leer ohne Anmeldung).
            "passwort_status": match (&lesbar, self.passwort_fehlt()) {
                (Some(Some(_)), _) => "nicht lesbar",
                (Some(None), _) => "gespeichert",
                (None, true) => "fehlt",
                (None, false) => "",
            },
            "absender_name": self.absender_name,
            // Früher gespeicherte Namen werden nicht geändert, nur benannt.
            "absender_hinweis": self.absender_mit_adresse().then_some(
                "Der Absendername enthält eine E-Mail-Adresse oder die Zeichen < >. In Postfächern wirkt das wie \
                 eine Fälschung. Bitte über „Bearbeiten“ nur den Namen eintragen, zum Beispiel „Praxis Muster“.",
            ),
            "absender_adresse": self.absender_adresse,
            "antwort_an": self.antwort_an,
            "pro_minute": self.grenzen.per_minute,
            "pro_stunde": self.grenzen.per_hour,
            "pro_tag": self.grenzen.per_day,
            "standard": self.standard,
            "in_benutzung": in_benutzung,
        })
    }
}

pub fn tls_text(t: SmtpTls) -> &'static str {
    match t {
        SmtpTls::Required => "required",
        SmtpTls::Wrapper => "wrapper",
        SmtpTls::None => "none",
    }
}

pub fn tls_lesen(t: &str) -> Option<SmtpTls> {
    match t.trim().to_ascii_lowercase().as_str() {
        "required" => Some(SmtpTls::Required),
        "wrapper" => Some(SmtpTls::Wrapper),
        "none" => Some(SmtpTls::None),
        _ => None,
    }
}

/// Eingabe zum Anlegen oder Ändern. `passwort`: `None` oder leer = unverändert lassen.
#[derive(Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub struct Eingabe {
    pub bezeichnung: String,
    pub host: String,
    pub port: u32,
    pub tls: String,
    pub benutzer: String,
    pub passwort: Option<String>,
    pub absender_name: String,
    pub absender_adresse: String,
    pub antwort_an: String,
    pub pro_minute: u32,
    pub pro_stunde: u32,
    pub pro_tag: u32,
    pub standard: bool,
    /// Create as a shared server of the operator.
    pub global: bool,
    /// Shared servers only: usable by every customer. `None` leaves it unchanged.
    pub all_customers: Option<bool>,
    /// Shared servers only: releases and own senders per customer. `None` leaves them unchanged.
    pub customers: Option<Vec<ReleaseInput>>,
}

/// One customer of a shared server.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub struct ReleaseInput {
    pub customer_id: u64,
    pub released: bool,
    pub sender_name: String,
    pub sender_address: String,
    pub reply_to: String,
}

/// State of a shared server at one customer, for the operator.
#[derive(Debug, Clone, serde::Serialize, sqlx::FromRow)]
pub struct Release {
    pub customer_id: u64,
    pub name: String,
    pub released: bool,
    pub sender_name: String,
    pub sender_address: String,
    pub reply_to: String,
    pub is_default: bool,
    #[sqlx(try_from = "i64")]
    pub open_campaigns: u64,
}

impl std::fmt::Debug for Eingabe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Eingabe")
            .field("bezeichnung", &self.bezeichnung)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("tls", &self.tls)
            .field("benutzer", &self.benutzer)
            .field("passwort", &self.passwort.as_ref().map(|_| "***"))
            .finish()
    }
}

/// Liegt die Adresse im eigenen Rechner oder in einem nicht öffentlichen Netz?
fn ist_intern(ip: std::net::IpAddr) -> bool {
    use std::net::{IpAddr, Ipv4Addr};
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            a.is_loopback()
                || a.is_private()
                || a.is_link_local()
                || a.is_unspecified()
                || a.is_broadcast()
                || a.is_multicast()
                || (o[0] == 100 && (64..128).contains(&o[1]))
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || o[0] == 0
        }
        IpAddr::V6(a) => {
            if let Some(v4) = a.to_ipv4_mapped() {
                return ist_intern(IpAddr::V4(v4));
            }
            let s = a.segments();
            let eingebettet = |hoch: u16, tief: u16| {
                ist_intern(IpAddr::V4(Ipv4Addr::new(
                    (hoch >> 8) as u8,
                    hoch as u8,
                    (tief >> 8) as u8,
                    tief as u8,
                )))
            };
            a.is_loopback()
                || a.is_unspecified()
                || a.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 // eindeutig lokal fc00::/7
                || (s[0] & 0xffc0) == 0xfe80 // Link-Local
                || (s[0] & 0xffc0) == 0xfec0 // Site-Local (veraltet)
                || s[..6] == [0; 6] // IPv4-kompatibel ::a.b.c.d (veraltet)
                || (s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] && eingebettet(s[6], s[7])) // NAT64
                || (s[0] == 0x2002 && eingebettet(s[1], s[2])) // 6to4
        }
    }
}

/// Auflösung von Name und Port zu Adressen (in Tests ersetzbar).
pub type AufloeserFn = dyn Fn(&str, u16) -> Vec<std::net::IpAddr> + Send + Sync;

/// Warum ein Ziel nicht benutzt wird.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZielFehler {
    NichtGefunden,
    Intern,
}

impl std::fmt::Display for ZielFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ZielFehler::NichtGefunden => {
                "Die Adresse des Mailservers lässt sich nicht finden. Bitte den Namen prüfen."
            }
            ZielFehler::Intern => {
                "Die Adresse des Mailservers liegt im eigenen oder in einem privaten Netz. Bitte die öffentliche \
                 Adresse des Mailservers eingeben, zum Beispiel smtp.example.org. Ein eigenes Relay im Haus gibt \
                 der Betreiber unter „Server“ frei."
            }
        })
    }
}

/// Löst das Ziel eines Mailservers einmal auf und prüft das Ergebnis. Ohne Freigabe des Betreibers (Seite „Server“;
/// in Tests der Testhaken) sind Adressen im eigenen Rechner, in privaten und in Link-Local-Netzen nicht erlaubt, auch
/// nicht über einen Namen, der dorthin auflöst; sonst ließe sich über Test-Mail und Versand das Netz des Betreibers
/// abtasten. Wer verbindet, nimmt die zurückgegebene Adresse (IPv4 zuerst) und löst nicht noch einmal auf: ein zweites
/// Auflösen könnte eine andere, innere Adresse liefern (DNS-Rebinding). `aufloeser` ersetzt in Tests das System-DNS.
pub async fn ziel_aufloesen(
    host: &str,
    port: u16,
    intern_erlaubt: bool,
    aufloeser: Option<&AufloeserFn>,
) -> Result<Vec<std::net::IpAddr>, ZielFehler> {
    let roh = host.trim().trim_start_matches('[').trim_end_matches(']');
    let mut adressen: Vec<std::net::IpAddr> = match roh.parse::<std::net::IpAddr>() {
        Ok(ip) => vec![ip],
        Err(_) => match aufloeser {
            Some(f) => f(roh, port),
            None => tokio::net::lookup_host((roh, port))
                .await
                .map(|a| a.map(|s| s.ip()).collect())
                .unwrap_or_default(),
        },
    };
    if adressen.is_empty() {
        return Err(ZielFehler::NichtGefunden);
    }
    if !intern_erlaubt && adressen.iter().copied().any(ist_intern) {
        return Err(ZielFehler::Intern);
    }
    adressen.sort_by_key(|a| a.is_ipv6());
    Ok(adressen)
}

/// Prüft das Ziel beim Anlegen, Ändern und vor der Test-Mail (Fehlertext für die Oberfläche).
pub async fn ziel_pruefen(host: &str, port: u32, intern_erlaubt: bool) -> Result<(), StoreError> {
    if intern_erlaubt || host.trim().is_empty() {
        return Ok(());
    }
    let Ok(port) = u16::try_from(port) else {
        return Ok(()); // die übrigen Prüfungen lehnen den Port ab
    };
    ziel_aufloesen(host, port, false, None)
        .await
        .map(|_| ())
        .map_err(|e| ungueltig(&e.to_string()))
}

/// Höchstwert einer Versandgrenze.
const MAX_GRENZE: u32 = 1_000_000;

fn ungueltig(t: &str) -> StoreError {
    StoreError::State(t.to_string())
}

/// Steht im Absendernamen eine E-Mail-Adresse oder eine spitze Klammer? Postfächer zeigen dann „Name <a@b>“ vor der
/// eigentlichen Adresse, was wie eine Fälschung wirkt. Ein „@“ ohne Adresse dahinter („Praxis @ Muster“) ist ein Name.
fn name_mit_adresse(name: &str) -> bool {
    name.contains(['<', '>'])
        || name
            .split(|c: char| c.is_whitespace() || "()[],;:\"'„“".contains(c))
            .any(|wort| {
                wort.split_once('@').is_some_and(|(vorn, hinten)| {
                    !vorn.is_empty() && hinten.trim_end_matches('.').contains('.')
                })
            })
}

fn adresse_ok(a: &str) -> bool {
    !a.contains(['\r', '\n']) && a.parse::<lettre::Address>().is_ok()
}

impl Eingabe {
    /// The stored values of a server as input; the empty password keeps the stored one.
    pub fn of(m: &Mailserver) -> Eingabe {
        Eingabe {
            bezeichnung: m.bezeichnung.clone(),
            host: m.host.clone(),
            port: m.port.into(),
            tls: tls_text(m.tls).to_string(),
            benutzer: m.benutzer.clone(),
            passwort: None,
            absender_name: m.absender_name.clone(),
            absender_adresse: m.absender_adresse.clone(),
            antwort_an: m.antwort_an.clone(),
            pro_minute: m.grenzen.per_minute,
            pro_stunde: m.grenzen.per_hour,
            pro_tag: m.grenzen.per_day,
            global: true,
            ..Default::default()
        }
    }

    /// Prüft und bereinigt die Eingabe; Fehlertexte in einfacher Sprache.
    pub fn pruefen(&self) -> Result<(Eingabe, SmtpTls), StoreError> {
        let mut e = self.clone();
        for f in [
            &mut e.bezeichnung,
            &mut e.host,
            &mut e.benutzer,
            &mut e.absender_name,
            &mut e.absender_adresse,
            &mut e.antwort_an,
        ] {
            *f = f.trim().to_string();
        }
        let steuer = |s: &str| s.chars().any(char::is_control);
        if e.bezeichnung.is_empty() || e.bezeichnung.chars().count() > 100 || steuer(&e.bezeichnung)
        {
            return Err(ungueltig(
                "Bitte eine Bezeichnung mit höchstens 100 Zeichen eingeben.",
            ));
        }
        if e.absender_name.is_empty()
            || e.absender_name.chars().count() > 200
            || steuer(&e.absender_name)
        {
            return Err(ungueltig(
                "Bitte einen Absendernamen mit höchstens 200 Zeichen eingeben.",
            ));
        }
        if name_mit_adresse(&e.absender_name) {
            return Err(ungueltig(
                "In den Absendernamen gehört nur der Name, zum Beispiel „Praxis Muster“: keine E-Mail-Adresse \
                 und keine Zeichen < >. Die Adresse steht im Feld „E-Mail-Adresse“.",
            ));
        }
        if !adresse_ok(&e.absender_adresse) {
            return Err(ungueltig(
                "Die Absenderadresse ist keine gültige E-Mail-Adresse.",
            ));
        }
        if !e.antwort_an.is_empty() && !adresse_ok(&e.antwort_an) {
            return Err(ungueltig(
                "„Antworten gehen an“ ist keine gültige E-Mail-Adresse (oder leer lassen).",
            ));
        }
        let host_ok = !e.host.is_empty()
            && e.host.len() <= 253
            && e.host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'));
        if !host_ok {
            return Err(ungueltig(
                "Bitte die Adresse des Mailservers eingeben, zum Beispiel smtp.example.org.",
            ));
        }
        if !(1..=65535).contains(&e.port) {
            return Err(ungueltig("Der Port muss eine Zahl von 1 bis 65535 sein."));
        }
        if e.benutzer.chars().count() > 254 || steuer(&e.benutzer) {
            return Err(ungueltig("Der Benutzername ist zu lang."));
        }
        let tls =
            tls_lesen(&e.tls).ok_or_else(|| ungueltig("Bitte eine Verschlüsselung auswählen."))?;
        if tls == SmtpTls::None && !e.benutzer.is_empty() {
            return Err(ungueltig(
                "Ohne Verschlüsselung gingen Benutzer und Passwort lesbar durchs Netz. Bitte eine \
                 Verschlüsselung wählen; „ohne“ geht nur bei Testservern ohne Anmeldung.",
            ));
        }
        if let Some(p) = &e.passwort
            && p.chars().count() > 500
        {
            return Err(ungueltig("Das Passwort ist zu lang."));
        }
        if [e.pro_minute, e.pro_stunde, e.pro_tag]
            .iter()
            .any(|g| *g > MAX_GRENZE)
        {
            return Err(ungueltig(
                "Eine Versandgrenze ist zu groß (höchstens 1.000.000; 0 = keine Grenze).",
            ));
        }
        e.tls = tls_text(tls).to_string();
        Ok((e, tls))
    }
}

/// The servers one customer sees (own and released shared ones).
const SELECT: &str = "SELECT customer_id AS mandant_id, id, label, host, port, tls, username, password, \
                      sender_name, sender_address, reply_to, per_minute, per_hour, per_day, updated_at, \
                      CAST(is_global AS SIGNED) AS is_global, CAST(is_default AS SIGNED) AS is_default \
                      FROM customer_mailservers";

/// Shared servers as the operator manages them.
const SELECT_GLOBAL: &str = "SELECT CAST(0 AS UNSIGNED) AS mandant_id, id, bezeichnung AS label, host, port, tls, \
                             benutzer AS username, passwort AS password, absender_name AS sender_name, \
                             absender_adresse AS sender_address, antwort_an AS reply_to, pro_minute AS per_minute, \
                             pro_stunde AS per_hour, pro_tag AS per_day, \
                             updated_at, CAST(1 AS SIGNED) AS is_global, CAST(0 AS SIGNED) AS is_default \
                             FROM mailserver WHERE mandant_id IS NULL";

fn aus_zeile(r: &sqlx::mysql::MySqlRow) -> Result<Mailserver, StoreError> {
    let tls: String = r.try_get("tls")?;
    Ok(Mailserver {
        id: r.try_get("id")?,
        mandant_id: r.try_get("mandant_id")?,
        bezeichnung: r.try_get("label")?,
        host: r.try_get("host")?,
        port: r.try_get("port")?,
        tls: tls_lesen(&tls).unwrap_or(SmtpTls::Required),
        benutzer: r.try_get("username")?,
        passwort: r.try_get("password")?,
        absender_name: r.try_get("sender_name")?,
        absender_adresse: r.try_get("sender_address")?,
        antwort_an: r.try_get("reply_to")?,
        grenzen: Limits {
            per_minute: r.try_get("per_minute")?,
            per_hour: r.try_get("per_hour")?,
            per_day: r.try_get("per_day")?,
        },
        standard: r.try_get::<i64, _>("is_default")? != 0,
        updated_at: r.try_get("updated_at")?,
        global: r.try_get::<i64, _>("is_global")? != 0,
    })
}

impl Store {
    /// Alle Mailserver eines Mandanten, Standard zuerst.
    pub async fn mailserver_liste(&self, mandant: u64) -> Result<Vec<Mailserver>, StoreError> {
        let q = format!("{SELECT} WHERE customer_id = ? ORDER BY is_default = 0, label, id");
        sqlx::query(sqlx::AssertSqlSafe(q))
            .bind(mandant)
            .fetch_all(self.pool())
            .await?
            .iter()
            .map(aus_zeile)
            .collect()
    }

    pub async fn mailserver(&self, id: u64) -> Result<Mailserver, StoreError> {
        let q = format!("{SELECT} WHERE customer_id = ? AND id = ?");
        match sqlx::query(sqlx::AssertSqlSafe(q))
            .bind(self.mandant())
            .bind(id)
            .fetch_optional(self.pool())
            .await?
        {
            Some(r) => aus_zeile(&r),
            None => Err(StoreError::NotFound),
        }
    }

    /// Der Standard-Mailserver des Mandanten; `None`, solange keiner eingerichtet ist.
    pub async fn mailserver_standard(
        &self,
        mandant: u64,
    ) -> Result<Option<Mailserver>, StoreError> {
        let q = format!("{SELECT} WHERE customer_id = ? AND is_default");
        match sqlx::query(sqlx::AssertSqlSafe(q))
            .bind(mandant)
            .fetch_optional(self.pool())
            .await?
        {
            Some(r) => Ok(Some(aus_zeile(&r)?)),
            None => Ok(None),
        }
    }

    /// Der Mailserver eines Newsletters: der gewählte, sonst der Standard.
    pub async fn mailserver_fuer(
        &self,
        gewaehlt: Option<u64>,
    ) -> Result<Option<Mailserver>, StoreError> {
        if let Some(id) = gewaehlt {
            match self.mailserver(id).await {
                Ok(m) => return Ok(Some(m)),
                Err(StoreError::NotFound) => {}
                Err(e) => return Err(e),
            }
        }
        self.mailserver_standard(self.mandant()).await
    }

    /// Zahl der nicht fertig verschickten Newsletter, die diesen Mailserver nutzen (auch über „Standard“).
    pub async fn mailserver_in_benutzung(&self, m: &Mailserver) -> Result<u64, StoreError> {
        // nl-frei: Kundenebene (`mailserver.verwalten`): zählt Versände je Mailserver
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM campaigns WHERE mandant_id = ? AND status <> 'done' \
             AND (mailserver_id = ? OR (mailserver_id IS NULL AND ?))",
        )
        .bind(m.mandant_id)
        .bind(m.id)
        .bind(m.standard)
        .fetch_one(self.pool())
        .await?;
        Ok(n as u64)
    }

    /// Legt einen Mailserver an; der erste eines Mandanten wird immer Standard.
    pub async fn mailserver_anlegen(
        &self,
        mandant: u64,
        e: &Eingabe,
        s: &Schluessel,
        now: DateTime<Utc>,
    ) -> Result<u64, StoreError> {
        let (e, _) = e.pruefen()?;
        let passwort = e
            .passwort
            .as_deref()
            .filter(|p| !p.is_empty() && !e.benutzer.is_empty())
            .map(|p| s.verschluesseln(p));
        let mut tx = self.pool().begin().await?;
        sqlx::query("SELECT id FROM mandanten WHERE id = ? FOR UPDATE")
            .bind(mandant)
            .fetch_one(&mut *tx)
            .await?;
        let hat_standard: Option<u64> =
            sqlx::query_scalar("SELECT id FROM mailserver WHERE mandant_id = ? AND standard = 1")
                .bind(mandant)
                .fetch_optional(&mut *tx)
                .await?;
        let standard = e.standard || hat_standard.is_none();
        if standard {
            sqlx::query("UPDATE mailserver SET standard = NULL WHERE mandant_id = ?")
                .bind(mandant)
                .execute(&mut *tx)
                .await?;
        }
        if e.standard {
            clear_global_default(&mut tx, mandant).await?;
        }
        let r = sqlx::query(
            "INSERT INTO mailserver (mandant_id, bezeichnung, host, port, tls, benutzer, passwort, absender_name, \
             absender_adresse, antwort_an, pro_minute, pro_stunde, pro_tag, standard, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(mandant)
        .bind(&e.bezeichnung)
        .bind(&e.host)
        .bind(e.port)
        .bind(&e.tls)
        .bind(&e.benutzer)
        .bind(passwort)
        .bind(&e.absender_name)
        .bind(&e.absender_adresse)
        .bind(&e.antwort_an)
        .bind(e.pro_minute)
        .bind(e.pro_stunde)
        .bind(e.pro_tag)
        .bind(standard.then_some(1u8))
        .bind(millis(now))
        .bind(millis(now))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(r.last_insert_id())
    }

    /// Ändert einen Mailserver. Leeres Passwort = unverändert; ohne Benutzer wird es entfernt.
    /// Den Standard abwählen geht nicht (erst einen anderen zum Standard machen).
    pub async fn mailserver_aendern(
        &self,
        id: u64,
        e: &Eingabe,
        s: &Schluessel,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let (e, tls) = e.pruefen()?;
        let alt = self.mailserver(id).await?;
        if alt.global {
            return Err(StoreError::NotFound);
        }
        if alt.standard && !e.standard {
            return Err(ungueltig(
                "Dieser Mailserver ist der Standard. Bitte zuerst einen anderen zum Standard machen.",
            ));
        }
        let passwort = kept_password(&alt, &e, tls, s);
        let mut tx = self.pool().begin().await?;
        if e.standard && !alt.standard {
            sqlx::query("UPDATE mailserver SET standard = NULL WHERE mandant_id = ?")
                .bind(alt.mandant_id)
                .execute(&mut *tx)
                .await?;
            clear_global_default(&mut tx, alt.mandant_id).await?;
        }
        sqlx::query(
            "UPDATE mailserver SET bezeichnung = ?, host = ?, port = ?, tls = ?, benutzer = ?, passwort = ?, \
             absender_name = ?, absender_adresse = ?, antwort_an = ?, pro_minute = ?, pro_stunde = ?, pro_tag = ?, \
             standard = IF(?, 1, standard), updated_at = ? WHERE id = ?",
        )
        .bind(&e.bezeichnung)
        .bind(&e.host)
        .bind(e.port)
        .bind(&e.tls)
        .bind(&e.benutzer)
        .bind(passwort)
        .bind(&e.absender_name)
        .bind(&e.absender_adresse)
        .bind(&e.antwort_an)
        .bind(e.pro_minute)
        .bind(e.pro_stunde)
        .bind(e.pro_tag)
        .bind(e.standard)
        .bind(millis(now))
        .bind(id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Macht einen Mailserver zum Standard des Mandanten; der bisherige verliert ihn. A shared server is only
    /// referenced, the own default stays marked underneath.
    pub async fn mailserver_zum_standard(&self, id: u64) -> Result<Mailserver, StoreError> {
        let m = self.mailserver(id).await?;
        let mut tx = self.pool().begin().await?;
        if m.global {
            // Same lock as the release change, so a withdrawal cannot slip in between.
            let visible: Option<u64> = sqlx::query_scalar(
                "SELECT m.id FROM mailserver m LEFT JOIN mailserver_customers mc \
                 ON mc.mailserver_id = m.id AND mc.customer_id = ? \
                 WHERE m.id = ? AND (m.all_customers = 1 OR mc.released = 1) FOR UPDATE",
            )
            .bind(m.mandant_id)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
            if visible.is_none() {
                return Err(StoreError::NotFound);
            }
            sqlx::query("UPDATE mandanten SET default_global_mailserver_id = ? WHERE id = ?")
                .bind(id)
                .bind(m.mandant_id)
                .execute(&mut *tx)
                .await?;
        } else {
            clear_global_default(&mut tx, m.mandant_id).await?;
            sqlx::query("UPDATE mailserver SET standard = NULL WHERE mandant_id = ?")
                .bind(m.mandant_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE mailserver SET standard = 1 WHERE id = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(m)
    }

    /// Löscht einen Mailserver; nicht den Standard (und damit nie den letzten) und keinen, über den noch ein
    /// Newsletter verschickt wird. Fertige Newsletter verlieren nur den Verweis.
    pub async fn mailserver_loeschen(&self, id: u64) -> Result<Mailserver, StoreError> {
        let m = self.mailserver(id).await?;
        if m.global {
            return Err(StoreError::NotFound);
        }
        let anzahl: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM customer_mailservers WHERE customer_id = ?")
                .bind(m.mandant_id)
                .fetch_one(self.pool())
                .await?;
        if anzahl <= 1 {
            return Err(ungueltig(
                "Das ist der einzige Mailserver. Ohne ihn gingen keine Mails hinaus; bitte erst einen anderen anlegen.",
            ));
        }
        if m.standard {
            return Err(ungueltig(
                "Das ist der Standard-Mailserver. Bitte zuerst einen anderen zum Standard machen.",
            ));
        }
        let n = self.mailserver_in_benutzung(&m).await?;
        if n > 0 {
            return Err(StoreError::State(format!(
                "Über diesen Mailserver {} noch {n} Newsletter verschickt. Erst wenn {} fertig {}, lässt er sich löschen.",
                if n == 1 { "wird" } else { "werden" },
                if n == 1 { "er" } else { "sie" },
                if n == 1 { "ist" } else { "sind" },
            )));
        }
        sqlx::query("DELETE FROM mailserver WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(m)
    }

    /// Gesendete und gerade in Arbeit befindliche Mails der letzten Minute, Stunde und 24 Stunden je
    /// Mailserver (Newsletter ohne gewählten Mailserver zählen beim Standard). Grundlage der Drosselung.
    pub async fn send_counts_je_mailserver(
        &self,
        now: DateTime<Utc>,
    ) -> Result<std::collections::HashMap<u64, crate::versand::SendCounts>, StoreError> {
        // nl-frei: Kundenebene (`mailserver.verwalten`): Mengengrenzen je Mailserver, nur Zahlen
        let zeilen: Vec<(Option<u64>, i64, i64, i64)> = sqlx::query_as(
            "SELECT COALESCE(c.mailserver_id, s.id) AS ms, \
               CAST(COALESCE(SUM(d.status = 'sending' OR d.sent_at > ?), 0) AS SIGNED), \
               CAST(COALESCE(SUM(d.status = 'sending' OR d.sent_at > ?), 0) AS SIGNED), \
               CAST(COALESCE(SUM(d.status = 'sending' OR d.sent_at > ?), 0) AS SIGNED) \
             FROM deliveries d JOIN campaigns c ON c.id = d.campaign_id \
             LEFT JOIN customer_mailservers s ON s.customer_id = c.mandant_id AND s.is_default \
             WHERE d.status = 'sending' OR d.sent_at > ? GROUP BY ms",
        )
        .bind(millis(now - chrono::Duration::minutes(1)))
        .bind(millis(now - chrono::Duration::hours(1)))
        .bind(millis(now - chrono::Duration::days(1)))
        .bind(millis(now - chrono::Duration::days(1)))
        .fetch_all(self.pool())
        .await?;
        let confirmations: Vec<(u64, i64, i64, i64)> = sqlx::query_as(
            "SELECT s.id, \
               CAST(COALESCE(SUM(q.sent_at > ? OR q.sent_at IS NULL), 0) AS SIGNED), \
               CAST(COALESCE(SUM(q.sent_at > ? OR q.sent_at IS NULL), 0) AS SIGNED), \
               CAST(COALESCE(SUM(q.sent_at > ? OR q.sent_at IS NULL), 0) AS SIGNED) \
             FROM confirmation_queue q JOIN customer_mailservers s ON s.customer_id = q.mandant_id AND s.is_default \
             WHERE q.sent_at > ? OR q.locked_at IS NOT NULL GROUP BY s.id",
        )
        .bind(millis(now - chrono::Duration::minutes(1)))
        .bind(millis(now - chrono::Duration::hours(1)))
        .bind(millis(now - chrono::Duration::days(1)))
        .bind(millis(now - chrono::Duration::days(1)))
        .fetch_all(self.pool())
        .await?;
        let mut counts: std::collections::HashMap<u64, crate::versand::SendCounts> = zeilen
            .into_iter()
            .filter_map(|(ms, m, h, d)| {
                ms.map(|ms| {
                    (
                        ms,
                        crate::versand::SendCounts {
                            minute: m as u64,
                            hour: h as u64,
                            day: d as u64,
                        },
                    )
                })
            })
            .collect();
        for (server, minute, hour, day) in confirmations {
            let c = counts.entry(server).or_default();
            c.minute += minute as u64;
            c.hour += hour as u64;
            c.day += day as u64;
        }
        Ok(counts)
    }
}

/// Ein gespeichertes Passwort gilt nur für das Ziel, für das es eingegeben wurde: Wechselt Server, Port oder
/// Benutzer (oder fällt die Verschlüsselung weg), muss es neu eingegeben werden.
fn kept_password(alt: &Mailserver, e: &Eingabe, tls: SmtpTls, s: &Schluessel) -> Option<String> {
    let ziel_gleich = alt.host.eq_ignore_ascii_case(&e.host)
        && u32::from(alt.port) == e.port
        && alt.benutzer == e.benutzer
        && !(alt.tls != SmtpTls::None && tls == SmtpTls::None);
    if e.benutzer.is_empty() {
        return None;
    }
    match e.passwort.as_deref().filter(|p| !p.is_empty()) {
        Some(p) => Some(s.verschluesseln(p)),
        None if ziel_gleich => alt.passwort.clone(),
        None => None,
    }
}

async fn clear_global_default(
    c: &mut sqlx::MySqlConnection,
    customer: u64,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE mandanten SET default_global_mailserver_id = NULL WHERE id = ?")
        .bind(customer)
        .execute(c)
        .await?;
    Ok(())
}

/// Customers for whom the server is still needed: it is their default or an unfinished campaign uses it.
async fn customers_using(
    c: &mut sqlx::MySqlConnection,
    server: u64,
) -> Result<Vec<(u64, String)>, StoreError> {
    // nl-frei: Kundenebene (`mailserver.verwalten`, operator): only customer names
    Ok(sqlx::query_as(
        "SELECT k.id, k.name FROM mandanten k WHERE k.default_global_mailserver_id = ? \
         OR EXISTS (SELECT 1 FROM campaigns c WHERE c.mandant_id = k.id AND c.mailserver_id = ? \
                    AND c.status <> 'done') ORDER BY k.name, k.id",
    )
    .bind(server)
    .bind(server)
    .fetch_all(c)
    .await?)
}

fn still_used(names: Vec<String>) -> StoreError {
    StoreError::State(format!(
        "Noch in Benutzung bei: {}. Dort bitte zuerst einen anderen Standard wählen und offene Versände \
         abschließen oder umstellen.",
        names.join(", ")
    ))
}

/// Writes releases and senders of a shared server; a customer in use keeps access.
async fn share(c: &mut sqlx::MySqlConnection, server: u64, e: &Eingabe) -> Result<(), StoreError> {
    let before: u8 =
        sqlx::query_scalar("SELECT all_customers FROM mailserver WHERE id = ? FOR UPDATE")
            .bind(server)
            .fetch_one(&mut *c)
            .await?;
    let all = e.all_customers.unwrap_or(before != 0);
    sqlx::query("UPDATE mailserver SET all_customers = ? WHERE id = ?")
        .bind(all)
        .bind(server)
        .execute(&mut *c)
        .await?;
    if let Some(list) = &e.customers {
        sqlx::query("DELETE FROM mailserver_customers WHERE mailserver_id = ?")
            .bind(server)
            .execute(&mut *c)
            .await?;
        for r in list {
            let (name, address, reply) = (
                r.sender_name.trim(),
                r.sender_address.trim(),
                r.reply_to.trim(),
            );
            if name.len() > 200 || name_mit_adresse(name) {
                return Err(ungueltig(
                    "Als Absendername bitte nur den Namen eintragen, ohne E-Mail-Adresse.",
                ));
            }
            if [address, reply]
                .iter()
                .any(|a| !a.is_empty() && !adresse_ok(a))
            {
                return Err(ungueltig(
                    "Eine Absender- oder Antwortadresse eines Newsletters ist keine gültige E-Mail-Adresse.",
                ));
            }
            sqlx::query(
                "INSERT INTO mailserver_customers (mailserver_id, customer_id, released, sender_name, \
                 sender_address, reply_to) VALUES (?, ?, ?, NULLIF(?, ''), NULLIF(?, ''), NULLIF(?, ''))",
            )
            .bind(server)
            .bind(r.customer_id)
            .bind(r.released)
            .bind(name)
            .bind(address)
            .bind(reply)
            .execute(&mut *c)
            .await?;
        }
    }
    let lost: Vec<String> = {
        let used = customers_using(&mut *c, server).await?;
        let mut lost = Vec::new();
        for (customer, name) in used {
            let visible: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM customer_mailservers WHERE customer_id = ? AND id = ?",
            )
            .bind(customer)
            .bind(server)
            .fetch_one(&mut *c)
            .await?;
            if visible == 0 {
                lost.push(name);
            }
        }
        lost
    };
    if !lost.is_empty() {
        return Err(still_used(lost));
    }
    // Newsletters of customers without access fall back to their default.
    sqlx::query(
        "UPDATE newsletters n SET n.mailserver_id = NULL WHERE n.mailserver_id = ? AND NOT EXISTS \
         (SELECT 1 FROM customer_mailservers v WHERE v.customer_id = n.mandant_id AND v.id = ?)",
    )
    .bind(server)
    .bind(server)
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// What a send has to keep from the tested configuration of a shared server.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SendConfig {
    pub host: String,
    pub port: u16,
    pub tls: String,
    pub username: String,
    pub sender_name: String,
    pub sender_address: String,
    pub reply_to: String,
}

impl SendConfig {
    pub fn of(m: &Mailserver) -> SendConfig {
        SendConfig {
            host: m.host.to_ascii_lowercase(),
            port: m.port,
            tls: tls_text(m.tls).to_string(),
            username: m.benutzer.clone(),
            sender_name: m.absender_name.clone(),
            sender_address: m.absender_adresse.clone(),
            reply_to: m.antwort_an.clone(),
        }
    }

    pub fn same_target(&self, other: &SendConfig) -> bool {
        (&self.host, self.port, &self.tls, &self.username)
            == (&other.host, other.port, &other.tls, &other.username)
    }

    /// The server as it was tested: the current password, the sender of back then.
    pub fn apply(&self, m: &mut Mailserver) {
        m.absender_name.clone_from(&self.sender_name);
        m.absender_adresse.clone_from(&self.sender_address);
        m.antwort_an.clone_from(&self.reply_to);
    }
}

impl Store {
    /// The configurations that must deliver a test mail before a used shared server is switched to them: a new
    /// target, password or sender. Empty if nobody uses the server or nothing of that changes.
    pub async fn untested_configs(
        &self,
        id: u64,
        e: &Eingabe,
        s: &Schluessel,
        base: bool,
    ) -> Result<Vec<Mailserver>, StoreError> {
        let old = self.global_server(id).await?;
        let (_, releases) = self.global_releases(id).await?;
        if !releases
            .iter()
            .any(|r| r.is_default || r.open_campaigns != 0)
        {
            return Ok(Vec::new());
        }
        let mut new = old.clone();
        if base {
            let (checked, tls) = e.pruefen()?;
            new.passwort = kept_password(&old, &checked, tls, s);
            new.bezeichnung = checked.bezeichnung;
            new.host = checked.host;
            new.port = u16::try_from(checked.port).unwrap_or_default();
            new.tls = tls;
            new.benutzer = checked.benutzer;
            new.absender_name = checked.absender_name;
            new.absender_adresse = checked.absender_adresse;
            new.antwort_an = checked.antwort_an;
        }
        let mut configs = Vec::new();
        if SendConfig::of(&old) != SendConfig::of(&new)
            || e.passwort.as_deref().is_some_and(|p| !p.is_empty() && base)
        {
            configs.push(new.clone());
        }
        // Own senders of customers who use the server.
        for input in e.customers.iter().flatten() {
            let Some(r) = releases.iter().find(|r| {
                r.customer_id == input.customer_id && (r.is_default || r.open_campaigns != 0)
            }) else {
                continue;
            };
            let after = [
                input.sender_name.trim(),
                input.sender_address.trim(),
                input.reply_to.trim(),
            ];
            if after == [&r.sender_name, &r.sender_address, &r.reply_to] {
                continue;
            }
            let mut m = new.clone();
            for (field, own) in [
                &mut m.absender_name,
                &mut m.absender_adresse,
                &mut m.antwort_an,
            ]
            .into_iter()
            .zip(after)
            {
                if !own.is_empty() {
                    own.clone_into(field);
                }
            }
            configs.push(m);
        }
        Ok(configs)
    }

    /// Pauses released sends whose tested server now connects elsewhere; drafts need a new test mail.
    async fn hold_sends(&self, before: &Mailserver) -> Result<(), StoreError> {
        let now = self.global_server(before.id).await?;
        let (old, new) = (SendConfig::of(before), SendConfig::of(&now));
        if old != new {
            // nl-frei: Systemlauf: operator changed a shared server, every draft on it has to be tested again
            sqlx::query("UPDATE campaigns SET tested_hash = NULL WHERE status = 'draft' AND mailserver_id = ?")
                .bind(before.id)
                .execute(self.pool())
                .await?;
        }
        if !old.same_target(&new) {
            // nl-frei: Systemlauf: operator changed a shared server, its released sends wait for a deliberate resume
            sqlx::query(
                "UPDATE campaigns SET status = 'paused', pause_reason = 'mail_server_changed' \
                 WHERE mailserver_id = ? AND status IN ('approved', 'sending') AND approved_config IS NOT NULL",
            )
            .bind(before.id)
            .execute(self.pool())
            .await?;
        }
        Ok(())
    }
}

/// Sends a test mail over every configuration to the person who changes the server; the first failure stops.
pub async fn test_configs(
    mailer: &dyn crate::mailer::Mailer,
    configs: &[Mailserver],
    to: &str,
) -> Result<(), StoreError> {
    for m in configs {
        mailer.send(m, test_mail(m, to)).await.map_err(|e| {
            ungueltig(&format!(
                "Nicht gespeichert: Die Test-Mail über die neuen Angaben ging nicht raus. {}",
                fehler_einfach(&e.to_string())
            ))
        })?;
    }
    Ok(())
}

/// Shared servers: managed by the operator only; the caller checks that.
impl Store {
    pub async fn global_servers(&self) -> Result<Vec<Mailserver>, StoreError> {
        let q = format!("{SELECT_GLOBAL} ORDER BY label, id");
        sqlx::query(sqlx::AssertSqlSafe(q))
            .fetch_all(self.pool())
            .await?
            .iter()
            .map(aus_zeile)
            .collect()
    }

    pub async fn global_server(&self, id: u64) -> Result<Mailserver, StoreError> {
        let q = format!("{SELECT_GLOBAL} AND id = ?");
        match sqlx::query(sqlx::AssertSqlSafe(q))
            .bind(id)
            .fetch_optional(self.pool())
            .await?
        {
            Some(r) => aus_zeile(&r),
            None => Err(StoreError::NotFound),
        }
    }

    /// Every customer with its release, sender and use of this shared server.
    pub async fn global_releases(&self, id: u64) -> Result<(bool, Vec<Release>), StoreError> {
        let all: u8 = sqlx::query_scalar(
            "SELECT all_customers FROM mailserver WHERE id = ? AND mandant_id IS NULL",
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await?
        .ok_or(StoreError::NotFound)?;
        // nl-frei: Kundenebene (`mailserver.verwalten`, operator): only counts per customer
        let list = sqlx::query_as(
            "SELECT k.id AS customer_id, k.name, CAST(COALESCE(mc.released, 0) AS SIGNED) AS released, \
               COALESCE(mc.sender_name, '') AS sender_name, COALESCE(mc.sender_address, '') AS sender_address, \
               COALESCE(mc.reply_to, '') AS reply_to, \
               CAST(COALESCE(k.default_global_mailserver_id = ?, 0) AS SIGNED) AS is_default, \
               (SELECT COUNT(*) FROM campaigns c WHERE c.mandant_id = k.id AND c.status <> 'done' \
                AND c.mailserver_id = ?) AS open_campaigns \
             FROM mandanten k LEFT JOIN mailserver_customers mc ON mc.customer_id = k.id AND mc.mailserver_id = ? \
             ORDER BY k.id",
        )
        .bind(id)
        .bind(id)
        .bind(id)
        .fetch_all(self.pool())
        .await?;
        Ok((all != 0, list))
    }

    pub async fn global_create(
        &self,
        e: &Eingabe,
        s: &Schluessel,
        now: DateTime<Utc>,
    ) -> Result<u64, StoreError> {
        let (checked, _) = e.pruefen()?;
        let password = checked
            .passwort
            .as_deref()
            .filter(|p| !p.is_empty() && !checked.benutzer.is_empty())
            .map(|p| s.verschluesseln(p));
        let mut tx = self.pool().begin().await?;
        let id = sqlx::query(
            "INSERT INTO mailserver (mandant_id, bezeichnung, host, port, tls, benutzer, passwort, absender_name, \
             absender_adresse, antwort_an, pro_minute, pro_stunde, pro_tag, created_at, updated_at) \
             VALUES (NULL, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&checked.bezeichnung)
        .bind(&checked.host)
        .bind(checked.port)
        .bind(&checked.tls)
        .bind(&checked.benutzer)
        .bind(password)
        .bind(&checked.absender_name)
        .bind(&checked.absender_adresse)
        .bind(&checked.antwort_an)
        .bind(checked.pro_minute)
        .bind(checked.pro_stunde)
        .bind(checked.pro_tag)
        .bind(millis(now))
        .bind(millis(now))
        .execute(&mut *tx)
        .await?
        .last_insert_id();
        share(&mut tx, id, e).await?;
        tx.commit().await?;
        Ok(id)
    }

    pub async fn global_update(
        &self,
        id: u64,
        e: &Eingabe,
        s: &Schluessel,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let old = self.global_server(id).await?;
        self.write_shared(&old, e, s, now, false).await
    }

    /// Turns a customer's own server into a shared one of the operator. Id, password and newsletters stay; the
    /// former owner keeps it as default if it was theirs, and `share` refuses to take it away from them.
    pub async fn global_adopt(
        &self,
        own: &Mailserver,
        e: &Eingabe,
        s: &Schluessel,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        self.write_shared(own, e, s, now, true).await
    }

    async fn write_shared(
        &self,
        old: &Mailserver,
        e: &Eingabe,
        s: &Schluessel,
        now: DateTime<Utc>,
        adopt: bool,
    ) -> Result<(), StoreError> {
        let (checked, tls) = e.pruefen()?;
        let password = kept_password(old, &checked, tls, s);
        let id = old.id;
        // Nobody tests settings that change while an own server is turned into a shared one: they stay as they are.
        let mut new = old.clone();
        new.passwort.clone_from(&password);
        new.host.clone_from(&checked.host);
        new.port = u16::try_from(checked.port).unwrap_or_default();
        new.tls = tls;
        new.benutzer.clone_from(&checked.benutzer);
        new.absender_name.clone_from(&checked.absender_name);
        new.absender_adresse.clone_from(&checked.absender_adresse);
        new.antwort_an.clone_from(&checked.antwort_an);
        let tested = SendConfig::of(old);
        if adopt
            && (tested != SendConfig::of(&new)
                || e.passwort.as_deref().is_some_and(|p| !p.is_empty())
                || e.customers.iter().flatten().any(|r| {
                    r.customer_id == old.mandant_id
                        && !(r.sender_name.is_empty()
                            && r.sender_address.is_empty()
                            && r.reply_to.is_empty())
                }))
        {
            return Err(ungueltig(
                "Beim Freigeben für mehrere Newsletter bleiben Zugangsdaten und Absender, wie sie sind. Bitte zuerst so \
                 speichern und sie danach ändern.",
            ));
        }
        let mut tx = self.pool().begin().await?;
        if adopt {
            // Same lock order as choosing a default, so both cannot interleave.
            sqlx::query("SELECT id FROM mandanten WHERE id = ? FOR UPDATE")
                .bind(old.mandant_id)
                .fetch_one(&mut *tx)
                .await?;
            let moved = sqlx::query(
                "UPDATE mailserver SET mandant_id = NULL, standard = NULL WHERE id = ? AND mandant_id = ?",
            )
            .bind(id)
            .bind(old.mandant_id)
            .execute(&mut *tx)
            .await?;
            if moved.rows_affected() == 0 {
                return Err(StoreError::NotFound);
            }
            // Sends approved over the own server keep what was tested, like those over a shared one.
            // nl-frei: Systemlauf: the operator takes over the server together with its released sends
            sqlx::query(
                "UPDATE campaigns SET approved_config = ?, mailserver_id = ? WHERE mandant_id = ? \
                 AND status IN ('approved', 'sending', 'paused') AND approved_config IS NULL \
                 AND (mailserver_id = ? OR (mailserver_id IS NULL AND ?))",
            )
            .bind(serde_json::to_string(&tested).unwrap_or_default())
            .bind(id)
            .bind(old.mandant_id)
            .bind(id)
            .bind(old.standard)
            .execute(&mut *tx)
            .await?;
            if old.standard {
                sqlx::query("UPDATE mandanten SET default_global_mailserver_id = ? WHERE id = ?")
                    .bind(id)
                    .bind(old.mandant_id)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        sqlx::query(
            "UPDATE mailserver SET bezeichnung = ?, host = ?, port = ?, tls = ?, benutzer = ?, passwort = ?, \
             absender_name = ?, absender_adresse = ?, antwort_an = ?, pro_minute = ?, pro_stunde = ?, pro_tag = ?, \
             updated_at = ? WHERE id = ? AND mandant_id IS NULL",
        )
        .bind(&checked.bezeichnung)
        .bind(&checked.host)
        .bind(checked.port)
        .bind(&checked.tls)
        .bind(&checked.benutzer)
        .bind(password)
        .bind(&checked.absender_name)
        .bind(&checked.absender_adresse)
        .bind(&checked.antwort_an)
        .bind(checked.pro_minute)
        .bind(checked.pro_stunde)
        .bind(checked.pro_tag)
        .bind(millis(now))
        .bind(id)
        .execute(&mut *tx)
        .await?;
        share(&mut tx, id, e).await?;
        tx.commit().await?;
        self.hold_sends(old).await
    }

    /// Changes releases and senders only.
    pub async fn global_share(&self, id: u64, e: &Eingabe) -> Result<(), StoreError> {
        self.global_server(id).await?;
        let mut tx = self.pool().begin().await?;
        share(&mut tx, id, e).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Deletes a shared server nobody needs any more.
    pub async fn global_delete(&self, id: u64) -> Result<Mailserver, StoreError> {
        let m = self.global_server(id).await?;
        let mut tx = self.pool().begin().await?;
        sqlx::query("SELECT id FROM mailserver WHERE id = ? FOR UPDATE")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        let used = customers_using(&mut tx, id).await?;
        if !used.is_empty() {
            return Err(still_used(used.into_iter().map(|u| u.1).collect()));
        }
        sqlx::query("DELETE FROM mailserver WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(m)
    }
}

/// Ergebnis der einmaligen Übernahme beim Start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uebernahme {
    /// Mailserver aus der Umgebung angelegt (ID).
    Angelegt(u64),
    /// Erster Start ohne Werte in der Umgebung: nichts angelegt, ab jetzt gilt die Verwaltung.
    Nichts,
    /// Schon früher übernommen; Werte in der Umgebung gelten nicht mehr (`true` = es stehen noch welche da).
    SchonErledigt(bool),
}

/// Übernimmt beim ersten Start einmalig die Werte aus der Umgebung als ersten Mailserver des Mandanten 1 und
/// merkt sich das (auch ohne Werte). Unter Zeilensperre: zwei gleichzeitig startende Instanzen legen nichts
/// doppelt an. Bestehende Newsletter ohne Mailserver bekommen den neuen.
pub async fn env_uebernehmen(
    store: &Store,
    env: Option<&Eingabe>,
    s: &Schluessel,
    now: DateTime<Utc>,
) -> Result<Uebernahme, StoreError> {
    let mut tx = store.pool().begin().await?;
    let erledigt: Option<NaiveDateTime> =
        sqlx::query_scalar("SELECT env_uebernommen FROM mandanten WHERE id = ? FOR UPDATE")
            .bind(MANDANT)
            .fetch_one(&mut *tx)
            .await?;
    if erledigt.is_some() {
        tx.commit().await?;
        return Ok(Uebernahme::SchonErledigt(env.is_some()));
    }
    let vorhanden: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mailserver WHERE mandant_id = ?")
        .bind(MANDANT)
        .fetch_one(&mut *tx)
        .await?;
    let mut ergebnis = Uebernahme::Nichts;
    if let (Some(e), 0) = (env, vorhanden) {
        let (e, _) = e.pruefen().map_err(|f| {
            StoreError::State(format!(
                "Werte aus SMTP_* und NEWSLETTER_SENDER_NAME lassen sich nicht übernehmen: {f}"
            ))
        })?;
        let passwort = e
            .passwort
            .as_deref()
            .filter(|p| !p.is_empty() && !e.benutzer.is_empty())
            .map(|p| s.verschluesseln(p));
        let r = sqlx::query(
            "INSERT INTO mailserver (mandant_id, bezeichnung, host, port, tls, benutzer, passwort, absender_name, \
             absender_adresse, antwort_an, pro_minute, pro_stunde, pro_tag, standard, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, '', ?, ?, ?, 1, ?, ?)",
        )
        .bind(MANDANT)
        .bind(&e.bezeichnung)
        .bind(&e.host)
        .bind(e.port)
        .bind(&e.tls)
        .bind(&e.benutzer)
        .bind(passwort)
        .bind(&e.absender_name)
        .bind(&e.absender_adresse)
        .bind(e.pro_minute)
        .bind(e.pro_stunde)
        .bind(e.pro_tag)
        .bind(millis(now))
        .bind(millis(now))
        .execute(&mut *tx)
        .await?;
        let id = r.last_insert_id();
        // nl-frei: Systemlauf: Übernahme des Mailservers aus der Umgebung beim Start
        sqlx::query(
            "UPDATE campaigns SET mailserver_id = ? WHERE mandant_id = ? AND mailserver_id IS NULL",
        )
        .bind(id)
        .bind(MANDANT)
        .execute(&mut *tx)
        .await?;
        ergebnis = Uebernahme::Angelegt(id);
    }
    sqlx::query("UPDATE mandanten SET env_uebernommen = ? WHERE id = ?")
        .bind(millis(now))
        .bind(MANDANT)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(ergebnis)
}

/// Test-Mail eines Mailservers an die angemeldete Person.
pub fn test_mail(m: &Mailserver, an: &str) -> crate::mailer::Mail {
    let target = if m.global {
        String::new()
    } else {
        format!(" ({})", m.host)
    };
    crate::mailer::Mail {
        to: an.to_string(),
        subject: format!("Test-Mail über „{}“", m.bezeichnung),
        body: format!(
            "Guten Tag,\n\ndiese Test-Mail kommt über den Mailserver „{}“{}.\n\
             Absender: {} <{}>\n\n\
             Ist sie angekommen, ist der Mailserver richtig eingerichtet.\n",
            m.bezeichnung, target, m.absender_name, m.absender_adresse
        ),
        headers: vec![],
        html: None,
        inline: vec![],
    }
}

/// Eingabe für Tests: Mailserver ohne Anmeldung und Verschlüsselung, Grenzen großzügig (nie im Betrieb).
#[cfg(any(test, feature = "testhilfen"))]
pub fn test_eingabe(bezeichnung: &str, host: &str, port: u16, absender_adresse: &str) -> Eingabe {
    Eingabe {
        bezeichnung: bezeichnung.into(),
        host: host.into(),
        port: port.into(),
        tls: "none".into(),
        benutzer: String::new(),
        passwort: None,
        absender_name: "Beispielpraxis".into(),
        absender_adresse: absender_adresse.into(),
        antwort_an: String::new(),
        pro_minute: 100_000,
        pro_stunde: 100_000,
        pro_tag: 100_000,
        standard: true,
        ..Default::default()
    }
}

/// Grund eines gescheiterten Versands über einen Mailserver in einfacher Sprache (für die Test-Mail).
pub fn fehler_einfach(roh: &str) -> String {
    let r = roh.to_ascii_lowercase();
    let hat = |w: &[&str]| w.iter().any(|x| r.contains(x));
    if r.contains("passwort") {
        // Eigene Meldungen (Passwort fehlt oder lässt sich nicht lesen) sind schon in einfacher Sprache.
        return roh.trim_start_matches("SMTP: ").to_string();
    }
    if hat(&[
        "(535)",
        "(534)",
        "(530)",
        "authentication",
        "credentials",
        "auth",
    ]) {
        "Der Mailserver hat die Anmeldung abgelehnt. Bitte Benutzername und Passwort prüfen.".into()
    } else if hat(&["tls", "certificate", "handshake", "starttls"]) {
        "Die Verschlüsselung passt nicht zu diesem Mailserver. Bitte „Verschlüsselung“ und Port prüfen \
         (üblich: STARTTLS mit Port 587 oder TLS mit Port 465)."
            .into()
    } else if hat(&[
        "connection",
        "network",
        "timed out",
        "timeout",
        "dns",
        "resolve",
        "refused",
    ]) {
        "Der Mailserver ist nicht erreichbar. Bitte Server-Adresse und Port prüfen.".into()
    } else if hat(&["(550)", "(553)", "(554)", "sender", "from"]) {
        "Der Mailserver hat den Absender abgelehnt. Bitte prüfen, ob die Absenderadresse zu diesem Postfach passt."
            .into()
    } else {
        "Der Mailserver hat die Test-Mail nicht angenommen. Bitte die Angaben prüfen.".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Interne Bereiche, auch über die selteneren IPv6-Schreibweisen (Verpacken einer IPv4-Adresse).
    #[test]
    fn interne_adressen_auch_in_ipv6_sonderbereichen() {
        for intern in [
            "127.0.0.1",
            "10.1.2.3",
            "169.254.1.1",
            "::1",
            "fd00::1",
            "fe80::1",
            "fec0::1",         // Site-Local
            "::ffff:10.0.0.1", // IPv4-abgebildet
            "::10.0.0.1",      // IPv4-kompatibel
            "64:ff9b::a00:1",  // NAT64 -> 10.0.0.1
            "64:ff9b::7f00:1", // NAT64 -> 127.0.0.1
            "2002:a00:1::1",   // 6to4 -> 10.0.0.1
            "2002:7f00:1::1",  // 6to4 -> 127.0.0.1
        ] {
            assert!(ist_intern(intern.parse().unwrap()), "{intern} ist intern");
        }
        for oeffentlich in [
            "93.184.216.34",
            "2606:2800:220:1:248:1893:25c8:1946",
            "64:ff9b::5db8:d822", // NAT64 -> 93.184.216.34
            "2002:5db8:d822::1",  // 6to4 -> 93.184.216.34
        ] {
            assert!(
                !ist_intern(oeffentlich.parse().unwrap()),
                "{oeffentlich} ist öffentlich"
            );
        }
    }

    fn eingabe() -> Eingabe {
        Eingabe {
            bezeichnung: " Hauptpostfach ".into(),
            host: "smtp.example.test".into(),
            port: 587,
            tls: "required".into(),
            benutzer: "news@example.test".into(),
            passwort: Some("geheim".into()),
            absender_name: "Beispielpraxis".into(),
            absender_adresse: "news@example.test".into(),
            antwort_an: String::new(),
            pro_minute: 10,
            pro_stunde: 60,
            pro_tag: 500,
            standard: false,
            ..Default::default()
        }
    }

    #[test]
    fn pruefen_bereinigt_und_lehnt_ab() {
        let (e, tls) = eingabe().pruefen().unwrap();
        assert_eq!(e.bezeichnung, "Hauptpostfach");
        assert_eq!(tls, SmtpTls::Required);
        let falsch = |f: &dyn Fn(&mut Eingabe)| {
            let mut e = eingabe();
            f(&mut e);
            e.pruefen().unwrap_err().to_string()
        };
        assert!(falsch(&|e| e.absender_adresse = "kein-at".into()).contains("Absenderadresse"));
        assert!(falsch(&|e| e.absender_name = "A\r\nBcc: x".into()).contains("Absendernamen"));
        for name in [
            "Praxis <",
            "a@example.test",
            "Praxis,a@example.test",
            "mailto:a@example.test",
            "„a@example.test.“",
        ] {
            assert!(
                falsch(&|e| e.absender_name = name.into()).contains("Praxis Muster"),
                "{name}"
            );
        }
        for name in [
            "Praxis Muster",
            "Praxis @ Muster",
            "Dr. med. A. Muster & Co.",
            "Café@Home",
        ] {
            let mut e = test_eingabe("x", "mail.example.org", 25, "a@example.test");
            e.absender_name = name.into();
            assert!(e.pruefen().is_ok(), "{name}");
        }
        assert!(falsch(&|e| e.port = 0).contains("Port"));
        assert!(falsch(&|e| e.host = "smtp example".into()).contains("Mailservers"));
        assert!(falsch(&|e| e.tls = "none".into()).contains("Verschlüsselung"));
        assert!(falsch(&|e| e.tls = "quatsch".into()).contains("Verschlüsselung"));
        assert!(falsch(&|e| e.antwort_an = "x".into()).contains("Antworten"));
        // Ohne Benutzer ist „ohne Verschlüsselung“ erlaubt (Testserver).
        let mut e = eingabe();
        e.tls = "none".into();
        e.benutzer.clear();
        assert!(e.pruefen().is_ok());
    }

    #[test]
    fn debug_zeigt_kein_passwort() {
        let t = format!("{:?}", eingabe());
        assert!(!t.contains("geheim"), "{t}");
    }

    #[test]
    fn fehler_in_einfacher_sprache() {
        assert!(
            fehler_einfach("SMTP: permanent error (535): 5.7.8 Authentication failed")
                .contains("Anmeldung")
        );
        assert!(
            fehler_einfach("SMTP: Connection error: Connection refused (os error 61)")
                .contains("nicht erreichbar")
        );
        assert!(
            fehler_einfach("SMTP: tls error: invalid peer certificate").contains("Verschlüsselung")
        );
        assert!(fehler_einfach("SMTP: Das Passwort fehlt").starts_with("Das Passwort"));
    }
}
