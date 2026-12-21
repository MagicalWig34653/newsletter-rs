//! Mail servers and senders of the installation (card 9BF35111): exactly one is the default of all, a customer may
//! be assigned another one. Passwort verschlüsselt ([`crate::schluessel`]), Versandgrenzen je Mailserver. Einmalige Übernahme der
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
    /// The customer `mandant_id` sends over this server (its assignment, else the default of all).
    pub used_here: bool,
    /// The default of the whole installation (card 9BF35111).
    pub default_for_all: bool,
    pub updated_at: NaiveDateTime,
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

    /// For the UI: everything but the password for whoever manages all servers; for everybody else only name,
    /// sender and limits, never where it connects to or with which account.
    pub fn json(&self, s: &Schluessel, in_use: u64, operator: bool) -> serde_json::Value {
        if operator {
            self.full_json(s, in_use)
        } else {
            self.customer_json(in_use)
        }
    }

    /// The server as a newsletter's people see it: no target, no account, no password state.
    pub fn customer_json(&self, in_use: u64) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "bezeichnung": self.bezeichnung,
            "absender_name": self.absender_name,
            "absender_adresse": self.absender_adresse,
            "antwort_an": self.antwort_an,
            "pro_minute": self.grenzen.per_minute,
            "pro_stunde": self.grenzen.per_hour,
            "pro_tag": self.grenzen.per_day,
            "standard": self.default_for_all,
            "used_here": self.used_here,
            "in_benutzung": in_use,
        })
    }

    /// Everything but the password; only for whoever manages all servers.
    pub fn full_json(&self, s: &Schluessel, in_benutzung: u64) -> serde_json::Value {
        let lesbar = self
            .passwort
            .as_deref()
            .map(|p| s.entschluesseln(p).err().map(|e| e.to_string()));
        serde_json::json!({
            "id": self.id,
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
            "standard": self.default_for_all,
            "used_here": self.used_here,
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
    /// On creation: becomes the default of all (the first server always does).
    pub standard: bool,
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

/// The servers as one customer sees them: all of them, with the one it sends over marked.
const SELECT: &str = "SELECT customer_id AS mandant_id, id, label, host, port, tls, username, password, \
                      sender_name, sender_address, reply_to, per_minute, per_hour, per_day, updated_at, \
                      CAST(is_default AS SIGNED) AS is_default, \
                      CAST(is_installation_default AS SIGNED) AS is_installation_default \
                      FROM customer_mailservers";

/// One server regardless of any customer (`mandant_id` 0, used by nobody in particular).
const SELECT_SERVER: &str = "SELECT CAST(0 AS UNSIGNED) AS mandant_id, id, bezeichnung AS label, host, port, tls, \
                             benutzer AS username, passwort AS password, absender_name AS sender_name, \
                             absender_adresse AS sender_address, antwort_an AS reply_to, pro_minute AS per_minute, \
                             pro_stunde AS per_hour, pro_tag AS per_day, updated_at, CAST(0 AS SIGNED) AS is_default, \
                             CAST(standard IS NOT NULL AS SIGNED) AS is_installation_default \
                             FROM mailserver WHERE id = ?";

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
        used_here: r.try_get::<i64, _>("is_default")? != 0,
        default_for_all: r.try_get::<i64, _>("is_installation_default")? != 0,
        updated_at: r.try_get("updated_at")?,
    })
}

impl Store {
    /// All mail servers as the customer sees them, the default of all first.
    pub async fn mailserver_liste(&self, mandant: u64) -> Result<Vec<Mailserver>, StoreError> {
        let q = format!(
            "{SELECT} WHERE customer_id = ? ORDER BY is_installation_default = 0, label, id"
        );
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

    /// One server, seen by no customer in particular.
    pub async fn installation_server(&self, id: u64) -> Result<Mailserver, StoreError> {
        match sqlx::query(SELECT_SERVER)
            .bind(id)
            .fetch_optional(self.pool())
            .await?
        {
            Some(r) => aus_zeile(&r),
            None => Err(StoreError::NotFound),
        }
    }

    /// The server a customer sends over (its assignment, else the default of all); `None` without any server.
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

    /// Der Mailserver eines Versands: der eingetragene, sonst der des Kunden.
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

    /// Unfinished sends of the customer `m.mandant_id` over this server.
    pub async fn mailserver_in_benutzung(&self, m: &Mailserver) -> Result<u64, StoreError> {
        // nl-frei: Kundenebene (`mailserver.verwalten`): zählt Versände je Mailserver
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM campaigns WHERE mandant_id = ? AND status <> 'done' \
             AND (mailserver_id = ? OR (mailserver_id IS NULL AND ?))",
        )
        .bind(m.mandant_id)
        .bind(m.id)
        .bind(m.used_here)
        .fetch_one(self.pool())
        .await?;
        Ok(n as u64)
    }

    /// The customers assigned to this server, by name (for whoever manages all servers).
    pub async fn assigned_to(&self, id: u64) -> Result<Vec<String>, StoreError> {
        Ok(sqlx::query_scalar(
            "SELECT name FROM mandanten WHERE default_global_mailserver_id = ? ORDER BY name, id",
        )
        .bind(id)
        .fetch_all(self.pool())
        .await?)
    }

    /// The customer's own assignment; `None` = it follows the default of all.
    pub async fn assignment(&self, customer: u64) -> Result<Option<u64>, StoreError> {
        Ok(
            sqlx::query_scalar("SELECT default_global_mailserver_id FROM mandanten WHERE id = ?")
                .bind(customer)
                .fetch_optional(self.pool())
                .await?
                .flatten(),
        )
    }

    /// Creates a server of the installation; the first one, or one created with `standard`, is the default of all.
    pub async fn mailserver_anlegen(
        &self,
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
        let default: Option<u64> =
            sqlx::query_scalar("SELECT id FROM mailserver WHERE standard = 1 FOR UPDATE")
                .fetch_optional(&mut *tx)
                .await?;
        let make_default = e.standard || default.is_none();
        let id = sqlx::query(
            "INSERT INTO mailserver (mandant_id, bezeichnung, host, port, tls, benutzer, passwort, absender_name, \
             absender_adresse, antwort_an, pro_minute, pro_stunde, pro_tag, created_at, updated_at) \
             VALUES (NULL, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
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
        .bind(millis(now))
        .bind(millis(now))
        .execute(&mut *tx)
        .await?
        .last_insert_id();
        if make_default {
            set_default(&mut tx, default, id).await?;
        }
        tx.commit().await?;
        Ok(id)
    }

    /// Changes a server. An empty password keeps the stored one; without an account it is removed. Sends approved
    /// over it keep what was tested, and pause when it now connects elsewhere.
    pub async fn mailserver_aendern(
        &self,
        id: u64,
        e: &Eingabe,
        s: &Schluessel,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let (checked, tls) = e.pruefen()?;
        let old = self.installation_server(id).await?;
        let password = kept_password(&old, &checked, tls, s);
        sqlx::query(
            "UPDATE mailserver SET bezeichnung = ?, host = ?, port = ?, tls = ?, benutzer = ?, passwort = ?, \
             absender_name = ?, absender_adresse = ?, antwort_an = ?, pro_minute = ?, pro_stunde = ?, pro_tag = ?, \
             updated_at = ? WHERE id = ?",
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
        .execute(self.pool())
        .await?;
        self.hold_sends(&old).await
    }

    /// Makes a server the default of all. Drafts of customers without an assignment move along (they then need
    /// a new test mail); approved sends keep their server.
    pub async fn mailserver_zum_standard(&self, id: u64) -> Result<Mailserver, StoreError> {
        let m = self.installation_server(id).await?;
        let mut tx = self.pool().begin().await?;
        let before: Option<u64> =
            sqlx::query_scalar("SELECT id FROM mailserver WHERE standard = 1 FOR UPDATE")
                .fetch_optional(&mut *tx)
                .await?;
        if before != Some(id) {
            set_default(&mut tx, before, id).await?;
            if let Some(before) = before {
                // nl-frei: Systemlauf: the default of all changes, drafts that followed it move along
                sqlx::query(
                    "UPDATE campaigns c JOIN mandanten k ON k.id = c.mandant_id SET c.mailserver_id = ? \
                     WHERE c.status = 'draft' AND c.mailserver_id = ? AND k.default_global_mailserver_id IS NULL",
                )
                .bind(id)
                .bind(before)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
        Ok(m)
    }

    /// Chooses the server a customer sends over; `None` or the default of all = follow the default. Its drafts
    /// move along (they then need a new test mail); approved sends keep their server.
    pub async fn assign_mail_server(
        &self,
        customer: u64,
        server: Option<u64>,
    ) -> Result<Option<Mailserver>, StoreError> {
        let chosen = match server {
            Some(id) => Some(self.installation_server(id).await?),
            None => None,
        };
        let mut tx = self.pool().begin().await?;
        sqlx::query("SELECT id FROM mandanten WHERE id = ? FOR UPDATE")
            .bind(customer)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StoreError::NotFound)?;
        let assignment = chosen.as_ref().filter(|m| !m.default_for_all).map(|m| m.id);
        sqlx::query("UPDATE mandanten SET default_global_mailserver_id = ? WHERE id = ?")
            .bind(assignment)
            .bind(customer)
            .execute(&mut *tx)
            .await?;
        // nl-frei: Kundenebene (`mailserver.verwalten`): the customer's drafts follow its server
        sqlx::query(
            "UPDATE campaigns SET mailserver_id = \
             (SELECT id FROM customer_mailservers WHERE customer_id = ? AND is_default) \
             WHERE mandant_id = ? AND status = 'draft'",
        )
        .bind(customer)
        .bind(customer)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        self.mailserver_standard(customer).await
    }

    /// Deletes a server nobody needs: not the default of all, not one assigned to a customer, not one an
    /// unfinished send goes over. Finished sends keep their report.
    pub async fn mailserver_loeschen(&self, id: u64) -> Result<Mailserver, StoreError> {
        let m = self.installation_server(id).await?;
        if m.default_for_all {
            return Err(ungueltig(
                "Das ist der Standard. Bitte zuerst einen anderen Mailserver zum Standard machen.",
            ));
        }
        let mut tx = self.pool().begin().await?;
        sqlx::query("SELECT id FROM mailserver WHERE id = ? FOR UPDATE")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        // nl-frei: Kundenebene (`mailserver.verwalten`, operator): only customer names
        let used: Vec<String> = sqlx::query_scalar(
            "SELECT k.name FROM mandanten k WHERE k.default_global_mailserver_id = ? \
             OR EXISTS (SELECT 1 FROM campaigns c WHERE c.mandant_id = k.id AND c.mailserver_id = ? \
                        AND c.status <> 'done') ORDER BY k.name, k.id",
        )
        .bind(id)
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        if !used.is_empty() {
            return Err(StoreError::State(format!(
                "Noch in Benutzung bei: {}. Dort bitte zuerst einen anderen Mailserver wählen und offene Versände \
                 abschließen.",
                used.join(", ")
            )));
        }
        sqlx::query("DELETE FROM mailserver WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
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

/// Moves the default of all from `before` to `id` (the unique key allows only one).
async fn set_default(
    c: &mut sqlx::MySqlConnection,
    before: Option<u64>,
    id: u64,
) -> Result<(), StoreError> {
    if let Some(before) = before {
        sqlx::query("UPDATE mailserver SET standard = NULL WHERE id = ?")
            .bind(before)
            .execute(&mut *c)
            .await?;
    }
    sqlx::query("UPDATE mailserver SET standard = 1 WHERE id = ?")
        .bind(id)
        .execute(&mut *c)
        .await?;
    // An assignment to the new default is the same as following it.
    sqlx::query("UPDATE mandanten SET default_global_mailserver_id = NULL WHERE default_global_mailserver_id = ?")
        .bind(id)
        .execute(&mut *c)
        .await?;
    Ok(())
}

/// What a send keeps from the configuration it was tested with.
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
    /// The configuration that must deliver a test mail before a used server is switched to it: a new target,
    /// password or sender. Empty if nobody uses the server or nothing of that changes.
    pub async fn untested_configs(
        &self,
        id: u64,
        e: &Eingabe,
        s: &Schluessel,
    ) -> Result<Vec<Mailserver>, StoreError> {
        let old = self.installation_server(id).await?;
        // nl-frei: Kundenebene (`mailserver.verwalten`, operator): only whether anybody uses it
        let used: bool = sqlx::query_scalar(
            "SELECT ? OR EXISTS (SELECT 1 FROM mandanten WHERE default_global_mailserver_id = ?) \
             OR EXISTS (SELECT 1 FROM campaigns WHERE mailserver_id = ? AND status <> 'done')",
        )
        .bind(old.default_for_all)
        .bind(id)
        .bind(id)
        .fetch_one(self.pool())
        .await?;
        if !used {
            return Ok(Vec::new());
        }
        let (checked, tls) = e.pruefen()?;
        let mut new = old.clone();
        new.passwort = kept_password(&old, &checked, tls, s);
        new.bezeichnung = checked.bezeichnung;
        new.host = checked.host;
        new.port = u16::try_from(checked.port).unwrap_or_default();
        new.tls = tls;
        new.benutzer = checked.benutzer;
        new.absender_name = checked.absender_name;
        new.absender_adresse = checked.absender_adresse;
        new.antwort_an = checked.antwort_an;
        let changed = SendConfig::of(&old) != SendConfig::of(&new)
            || e.passwort.as_deref().is_some_and(|p| !p.is_empty());
        Ok(if changed { vec![new] } else { Vec::new() })
    }

    /// Pauses released sends whose tested server now connects elsewhere; drafts need a new test mail.
    async fn hold_sends(&self, before: &Mailserver) -> Result<(), StoreError> {
        let now = self.installation_server(before.id).await?;
        let (old, new) = (SendConfig::of(before), SendConfig::of(&now));
        if old != new {
            // nl-frei: Systemlauf: the operator changed a server, every draft on it has to be tested again
            sqlx::query("UPDATE campaigns SET tested_hash = NULL WHERE status = 'draft' AND mailserver_id = ?")
                .bind(before.id)
                .execute(self.pool())
                .await?;
        }
        if !old.same_target(&new) {
            // nl-frei: Systemlauf: the operator changed a server, its released sends wait for a deliberate resume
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
    let vorhanden: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mailserver")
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
             VALUES (NULL, ?, ?, ?, ?, ?, ?, ?, ?, '', ?, ?, ?, 1, ?, ?)",
        )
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
    crate::mailer::Mail {
        to: an.to_string(),
        subject: format!("Test-Mail über „{}“", m.bezeichnung),
        body: format!(
            "Guten Tag,\n\ndiese Test-Mail kommt über den Mailserver „{}“.\n\
             Absender: {} <{}>\n\n\
             Ist sie angekommen, ist der Mailserver richtig eingerichtet.\n",
            m.bezeichnung, m.absender_name, m.absender_adresse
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
