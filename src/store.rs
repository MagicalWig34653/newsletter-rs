//! Datenbank (MariaDB/MySQL): Kontakte und ihre Zustandswechsel.

use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use sqlx::mysql::{MySqlPool, MySqlPoolOptions};

macro_rules! select_contact {
    ($where:literal) => {
        concat!(
            "SELECT id, mandant_id, email, status, source, consent_text_version, signup_at, signup_ip, confirmed_at, confirm_ip, ",
            // nl-frei: Öffentlicher Weg: Anmeldung, Bestätigung, Abmeldung, Spiegel von Stufe B und die Suche nach der Adresse beim Anlegen (`ziel_pruefen`)
            "unsubscribed_at, confirm_expires_at, unsubscribe_token FROM contacts WHERE ",
            $where
        )
    };
}

pub const STATUS_PENDING: &str = "pending";
pub const STATUS_SUBSCRIBED: &str = "subscribed";
pub const STATUS_UNSUBSCRIBED: &str = "unsubscribed";
/// Dauerhaft unzustellbar (z. B. aus einem Import); bekommt wie abgemeldet nie eine Mail.
pub const STATUS_CLEANED: &str = "cleaned";
/// Nur vorgemerkt (Tag), kein Newsletter; bekommt nie einen Versand.
pub const STATUS_OHNE: &str = "ohne";

/// Mindestabstand zweier Bestätigungs- bzw. Abmelde-Link-Mails an denselben Empfänger.
pub fn notify_gap() -> Duration {
    Duration::minutes(15)
}

/// Höchstzahl solcher Mails je Empfänger und Art in 24 Stunden.
pub const NOTIFY_PER_DAY: i64 = 5;

/// Gültigkeit eines Bestätigungslinks.
pub fn confirm_ttl() -> Duration {
    Duration::days(7)
}

/// Fehler der Datenbankschicht.
#[derive(Debug)]
pub enum StoreError {
    NotFound,
    Expired,
    /// Aktion im aktuellen Zustand nicht möglich (z. B. Newsletter schon freigegeben).
    State(String),
    /// The acting person may not do this (limits of `crate::rechte`).
    Forbidden(String),
    Db(sqlx::Error),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::NotFound => f.write_str("nicht gefunden"),
            StoreError::Expired => f.write_str("abgelaufen"),
            StoreError::State(e) | StoreError::Forbidden(e) => f.write_str(e),
            StoreError::Db(e) => write!(f, "Datenbank: {e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<sqlx::Error> for StoreError {
    fn from(e: sqlx::Error) -> Self {
        StoreError::Db(e)
    }
}

/// Ein Kontakt, wie er in der Datenbank steht.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Contact {
    pub id: u64,
    /// Kunde, dem dieser Kontakt gehört.
    pub mandant_id: u64,
    pub email: String,
    pub status: String,
    pub source: String,
    pub consent_text_version: Option<String>,
    pub signup_at: Option<NaiveDateTime>,
    /// IP-Adresse bei der Anmeldung (Einwilligungsnachweis).
    pub signup_ip: Option<String>,
    pub confirmed_at: Option<NaiveDateTime>,
    /// IP-Adresse bei der Bestätigung (Einwilligungsnachweis).
    pub confirm_ip: Option<String>,
    pub unsubscribed_at: Option<NaiveDateTime>,
    pub confirm_expires_at: Option<NaiveDateTime>,
    pub unsubscribe_token: Option<String>,
}

/// Eingaben einer Anmeldung.
#[derive(Debug, Clone)]
pub struct SignupInput {
    pub email: String,
    pub source: String,
    pub consent_version: String,
    /// IP-Adresse des Aufrufers.
    pub ip: String,
    pub now: DateTime<Utc>,
}

/// Zugriff auf die Datenbank.
#[derive(Clone)]
pub struct Store {
    pool: MySqlPool,
    /// Der Kunde, in dessen Daten Listen, Suchen und Anlegen arbeiten (siehe [`Store::fuer`]).
    mandant: u64,
    /// The signup protection of this installation, shared by everything that holds this store.
    signup_guard:
        std::sync::Arc<tokio::sync::OnceCell<std::sync::Arc<crate::signup_guard::Module>>>,
}

impl Store {
    /// Verbindet sich und spielt die Migrationen ein.
    pub async fn connect(url: &str) -> Result<Self, StoreError> {
        let s = Self::connect_ohne_migration(url).await?;
        s.migrate().await?;
        Ok(s)
    }

    /// Verbindet sich, ohne Migrationen einzuspielen (Swarm: das erledigt der Einmal-Job
    /// `newsletter migrate`; bis dahin meldet `/ready` 503).
    pub async fn connect_ohne_migration(url: &str) -> Result<Self, StoreError> {
        let pool = MySqlPoolOptions::new()
            .max_connections(10)
            .acquire_timeout(std::time::Duration::from_secs(5))
            .connect(url)
            .await?;
        Ok(Store {
            pool,
            mandant: crate::mailserver::MANDANT,
            signup_guard: Default::default(),
        })
    }

    /// Derselbe Zugriff, auf die Daten eines Kunden beschränkt. Ohne Aufruf: der erste Kunde.
    pub fn fuer(&self, mandant: u64) -> Store {
        Store {
            pool: self.pool.clone(),
            mandant,
            signup_guard: self.signup_guard.clone(),
        }
    }

    pub(crate) fn signup_guard_cell(
        &self,
    ) -> &tokio::sync::OnceCell<std::sync::Arc<crate::signup_guard::Module>> {
        &self.signup_guard
    }

    pub fn mandant(&self) -> u64 {
        self.mandant
    }

    /// Sind alle Migrationen dieses Programms eingespielt? Neuere aus einer späteren Version stören
    /// nicht (expand/contract): so läuft auch der Rückweg auf das vorige Abbild.
    pub async fn schema_aktuell(&self) -> Result<bool, StoreError> {
        let da: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM information_schema.tables \
             WHERE table_schema = DATABASE() AND table_name = '_sqlx_migrations'",
        )
        .fetch_one(&self.pool)
        .await?;
        if da == 0 {
            return Ok(false);
        }
        let eingespielt: Vec<i64> =
            sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success = 1")
                .fetch_all(&self.pool)
                .await?;
        let migrated = sqlx::migrate!("./migrations")
            .iter()
            .filter(|m| !m.migration_type.is_down_migration())
            .all(|m| eingespielt.contains(&m.version));
        // The tables alone grant nothing: rights count as current only once they are converted.
        Ok(migrated && crate::access_conversion::done(&self.pool).await?)
    }

    /// Spielt die Migrationen unter einer benannten Sperre ein, damit mehrere gleichzeitig startende
    /// Instanzen nicht kollidieren (die Sperre von sqlx wartet unter MariaDB nicht zuverlässig).
    pub async fn migrate(&self) -> Result<(), StoreError> {
        let mut conn = self.pool.acquire().await?;
        let got: Option<i64> =
            sqlx::query_scalar("SELECT GET_LOCK(CONCAT('migration:', DATABASE()), 120)")
                .fetch_one(&mut *conn)
                .await?;
        if got != Some(1) {
            return Err(StoreError::Db(sqlx::Error::Protocol(
                "Sperre für die Migration nicht erhalten".into(),
            )));
        }
        // Die Sperre hält diese Verbindung (bis nach der Prüfung); die Migration läuft über eine zweite aus dem Pool.
        let res = self.migrieren_und_pruefen().await;
        sqlx::query("DO RELEASE_LOCK(CONCAT('migration:', DATABASE()))")
            .execute(&mut *conn)
            .await?;
        res
    }

    async fn migrieren_und_pruefen(&self) -> Result<(), StoreError> {
        // Bericht vor der Migration (Konzept Mehrfach-Newsletter 3, Schritt 1): Kontakte je Status.
        let da: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = DATABASE() AND table_name = 'contacts'",
        )
        .fetch_one(&self.pool)
        .await?;
        if da > 0 {
            // nl-frei: Systemlauf: Bericht vor der Migration, Kontakte je Status
            let je: Vec<(String, i64)> = sqlx::query_as(
                "SELECT status, COUNT(*) FROM contacts GROUP BY status ORDER BY status",
            )
            .fetch_all(&self.pool)
            .await?;
            // Vor 0014 gibt es noch keine Kunden: dann zählt nur die Installation selbst als einer.
            let kunden: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = DATABASE() AND table_name = 'mandanten'",
            )
            .fetch_one(&self.pool)
            .await?;
            let kunden: i64 = if kunden > 0 {
                sqlx::query_scalar("SELECT COUNT(*) FROM mandanten")
                    .fetch_one(&self.pool)
                    .await?
            } else {
                1
            };
            // „Vor der Migration: N Kunden“ liest die Rückweg-Sperre von update.sh (kunden_aus_bericht).
            let text: Vec<String> = je.iter().map(|(s, n)| format!("{s} {n}")).collect();
            tracing::info!(
                "Vor der Migration: {kunden} Kunden, Kontakte je Status: {}", // old-wording: update.sh reads this line
                if text.is_empty() {
                    "keine".into()
                } else {
                    text.join(", ")
                }
            );
        }
        // Before the first change: is the stock fit for roles? If not, the database stays as the previous version
        // left it, which keeps running.
        if !crate::access_conversion::done(&self.pool).await? {
            let preflight = crate::access_preflight::run(&self.pool).await?;
            if !preflight.passes() {
                return Err(StoreError::State(preflight.report()));
            }
        }
        sqlx::migrate!("./migrations")
            .run(&self.pool)
            .await
            .map_err(|e| StoreError::Db(e.into()))?;
        crate::benutzer::mitgliedschaften_nachziehen(self).await?;
        self.adopt_previous_server_choice().await?;
        crate::access_conversion::run(self).await?;
        // Photos of the table `fotos` (also those stored by the previous image after a way back) become media.
        self.adopt_photos().await?;
        self.repair_media_sizes().await?;
        // Newsletter 1 je Kunde, Abos aus contacts, Ausgaben zuordnen. Im Swarm laufen beim Update noch alte
        // Repliken, die `contacts` ohne `abos` schreiben: eine Abweichung wird darum erst nach erneutem Abgleich
        // gemeldet (drei Versuche).
        let mut p = crate::newsletter::Pruefung::default();
        for versuch in 0..3 {
            if versuch > 0 {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            }
            crate::newsletter::abgleichen(self).await?;
            p = crate::newsletter::pruefen(self).await?;
            if p.abweichungen.is_empty() {
                break;
            }
        }
        for z in &p.zeilen {
            tracing::info!("Check figures: {z}");
        }
        if !p.abweichungen.is_empty() {
            return Err(StoreError::State(format!(
                "Prüfzahlen der Newsletter weichen ab: {}. Nichts ist verloren (die Kontakte bleiben unverändert). \
                 Bitte das Update erneut ausführen (Swarm: `deploy/swarm/update.sh`, sonst `newsletter migrate`); bleibt die Meldung, den Rückweg mit `update.sh --rollback` \
                 nehmen oder die Sicherung vor dem Update einspielen.",
                p.abweichungen.join("; ")
            )));
        }
        Ok(())
    }

    pub fn pool(&self) -> &MySqlPool {
        &self.pool
    }

    pub async fn ping(&self) -> Result<(), StoreError> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    /// Was `adresse_aendern` mit dieser Adresse täte, ohne etwas zu ändern (für die Rückfrage vor der Mail).
    pub async fn adresse_fall(&self, id: u64, email: &str) -> Result<AdressFall, StoreError> {
        // nl-frei: Aufrufer hat `kontakt_gate` bestanden (Rückfrage vor der Mail)
        let (status, alt, offen): (String, String, Option<String>) = sqlx::query_as(
            "SELECT status, email, request_email FROM contacts WHERE id = ? AND mandant_id = ?",
        )
        .bind(id)
        .bind(self.mandant)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(StoreError::NotFound)?;
        if status != STATUS_SUBSCRIBED && status != STATUS_PENDING {
            return Ok(AdressFall::Abgelehnt);
        }
        let key = norm_key(email);
        if key == norm_key(&alt) {
            return Ok(if offen.is_some() {
                AdressFall::Verwerfen
            } else {
                AdressFall::Abgelehnt
            });
        }
        // nl-frei: Aufrufer hat `kontakt_gate` bestanden: nur die Zahl, ob die Adresse beim Kunden schon belegt ist
        let belegt: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM contacts WHERE mandant_id = ? AND email_norm = ?",
        )
        .bind(self.mandant)
        .bind(&key)
        .fetch_one(&self.pool)
        .await?;
        Ok(if belegt > 0 {
            AdressFall::Abgelehnt
        } else if status == STATUS_PENDING {
            AdressFall::Ersetzen { alt }
        } else {
            AdressFall::Wechsel { alt }
        })
    }

    /// Neue Adresse durch Mitarbeiter, sie braucht die Bestätigung. Bei Angemeldeten bleibt bis dahin die
    /// alte; eine nie bestätigte Adresse wird sofort ersetzt. Anmeldung und Einwilligung bleiben stehen.
    /// Liefert das Bestätigungs-Token oder `None`, wenn mit der bisherigen Adresse ein offener Wechsel
    /// verworfen wurde.
    pub async fn adresse_aendern(
        &self,
        id: u64,
        email: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<String>, StoreError> {
        let mut tx = self.pool.begin().await?;
        // nl-frei: Aufrufer hat `kontakt_gate` bestanden
        let (status, alt, offen): (String, String, Option<String>) = sqlx::query_as(
            "SELECT status, email, request_email FROM contacts WHERE id = ? AND mandant_id = ? FOR UPDATE",
        )
        .bind(id)
        .bind(self.mandant)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::NotFound)?;
        let abgelehnt = |t: &str| Err(StoreError::State(t.into()));
        if status == STATUS_OHNE {
            return abgelehnt(
                "Diese Adresse ist nur vorgemerkt. Die Person kann sich mit der neuen Adresse selbst vormerken.",
            );
        }
        if status != STATUS_SUBSCRIBED && status != STATUS_PENDING {
            return abgelehnt(
                "Abgemeldete und nicht mehr erreichbare Empfänger bekommen keine neue Adresse.",
            );
        }
        let key = norm_key(email);
        if key == norm_key(&alt) {
            if offen.is_none() {
                return abgelehnt("Das ist schon die Adresse dieses Empfängers.");
            }
            // nl-frei: Aufrufer hat `kontakt_gate` bestanden
            sqlx::query(
                "UPDATE contacts SET request_email = NULL, confirm_token = NULL, \
                 confirm_expires_at = NULL WHERE id = ?",
            )
            .bind(id)
            .execute(&mut *tx)
            .await?;
            crate::newsletter::abo_abgleichen(&mut tx, id).await?;
            tx.commit().await?;
            return Ok(None);
        }
        // nl-frei: Aufrufer hat `kontakt_gate` bestanden
        let belegt: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM contacts WHERE mandant_id = ? AND email_norm = ?",
        )
        .bind(self.mandant)
        .bind(&key)
        .fetch_one(&mut *tx)
        .await?;
        if belegt > 0 {
            return abgelehnt("Diese Adresse steht schon in der Liste.");
        }
        let token = crate::links::new_token();
        // Nie bestätigt (Tippfehler beim Eintragen): nichts, was weiter gelten müsste.
        let q = if status == STATUS_PENDING {
            adresse_notieren(&mut tx, id, &alt, email, None, now).await?;
            // nl-frei: Aufrufer hat `kontakt_gate` bestanden
            "UPDATE contacts SET email = ?, confirm_token = ?, confirm_expires_at = ? WHERE id = ?"
        } else {
            // nl-frei: Aufrufer hat `kontakt_gate` bestanden
            "UPDATE contacts SET request_email = ?, confirm_token = ?, confirm_expires_at = ? WHERE id = ?"
        };
        sqlx::query(q)
            .bind(email)
            .bind(&token)
            .bind(millis(now + confirm_ttl()))
            .bind(id)
            .execute(&mut *tx)
            .await?;
        crate::newsletter::abo_abgleichen(&mut tx, id).await?;
        if status == STATUS_PENDING {
            // Der Link an die alte (falsche) Adresse gilt nicht mehr; der neue gehört zu einem wartenden Abo.
            // nl-frei: Aufrufer hat `kontakt_gate` bestanden
            sqlx::query(
                "UPDATE abos SET confirm_token = NULL, confirm_expires_at = NULL WHERE contact_id = ?",
            )
            .bind(id)
            .execute(&mut *tx)
            .await?;
            // nl-frei: Aufrufer hat `kontakt_gate` bestanden
            sqlx::query(
                "UPDATE abos SET confirm_token = ?, confirm_expires_at = ? WHERE contact_id = ? \
                 AND status = 'pending' ORDER BY id LIMIT 1",
            )
            .bind(&token)
            .bind(millis(now + confirm_ttl()))
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(Some(token))
    }

    /// Kontakt einer angemeldeten Adresse für eine Mail mit neuem Abmelde-Link. `NotFound`, wenn die
    /// Adresse nicht angemeldet ist oder die Grenze je Empfänger erreicht ist (dann keine Mail).
    pub async fn unsubscribe_link_contact(
        &self,
        email: &str,
        now: DateTime<Utc>,
    ) -> Result<Contact, StoreError> {
        let mut tx = self.pool.begin().await?;
        let c = sqlx::query_as::<_, Contact>(select_contact!(
            "mandant_id = ? AND email_norm = ? AND status = 'subscribed' FOR UPDATE"
        ))
        .bind(self.mandant)
        .bind(norm_key(email))
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StoreError::NotFound)?;
        if !notify(&mut tx, c.id, "abmeldelink", now).await? {
            return Err(StoreError::NotFound);
        }
        tx.commit().await?;
        Ok(c)
    }

    pub async fn contact_by_email(&self, email: &str) -> Result<Contact, StoreError> {
        sqlx::query_as::<_, Contact>(select_contact!("mandant_id = ? AND email_norm = ?"))
            .bind(self.mandant)
            .bind(norm_key(email))
            .fetch_optional(&self.pool)
            .await?
            .ok_or(StoreError::NotFound)
    }
}

/// Was eine neue Adresse für einen Empfänger bedeutet: nichts zu fragen (`Verwerfen`, `Abgelehnt`: es geht keine
/// Mail raus), die nie bestätigte Adresse wird sofort ersetzt, oder die alte gilt bis zur Bestätigung weiter.
#[derive(Debug, PartialEq, Eq)]
pub enum AdressFall {
    Verwerfen,
    Abgelehnt,
    Ersetzen { alt: String },
    Wechsel { alt: String },
}

pub(crate) async fn adresse_notieren(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    contact_id: u64,
    alt: &str,
    neu: &str,
    confirm_ip: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO email_changes (contact_id, at, old_email, new_email, confirm_ip) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(contact_id)
    .bind(millis(now))
    .bind(alt)
    .bind(neu)
    .bind(confirm_ip)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Vergleichsschlüssel einer (normalisierten) Adresse, wie die Spalte `email_norm` ihn für ASCII bildet.
/// Der Vergleich ist exakt (utf8mb4_bin): Zeichen außerhalb von ASCII werden nicht auf ASCII abgebildet.
pub fn norm_key(email: &str) -> String {
    email.to_ascii_lowercase()
}

/// Zeitpunkt in UTC, auf Millisekunden gekürzt (Genauigkeit der Spalten).
pub(crate) fn millis(t: DateTime<Utc>) -> NaiveDateTime {
    let n = t.naive_utc();
    n - Duration::nanoseconds(i64::from(n.and_utc().timestamp_subsec_nanos() % 1_000_000))
}

/// Grenze je Empfänger und Mailart: höchstens eine Mail je [`notify_gap`] und [`NOTIFY_PER_DAY`] in
/// 24 Stunden. Liefert `true` und vermerkt die Mail, wenn sie raus darf. Erwartet die Zeile des Kontakts
/// gesperrt (`FOR UPDATE`), damit gleichzeitige Anfragen nacheinander zählen.
/// Ob für diesen Empfänger gerade keine Mail dieser Art mehr rausgehen darf (Mindestabstand oder Tageshöchstzahl).
pub(crate) async fn notify_gesperrt<'e, E: sqlx::MySqlExecutor<'e>>(
    ex: E,
    contact_id: u64,
    kind: &str,
    now: DateTime<Utc>,
) -> Result<bool, StoreError> {
    let (n, last): (i64, Option<NaiveDateTime>) = sqlx::query_as(
        "SELECT COUNT(*), MAX(sent_at) FROM notify_log WHERE contact_id = ? AND kind = ? AND sent_at > ?",
    )
    .bind(contact_id)
    .bind(kind)
    .bind(millis(now - Duration::days(1)))
    .fetch_one(ex)
    .await?;
    Ok(n >= NOTIFY_PER_DAY || last.is_some_and(|l| millis(now) - l < notify_gap()))
}

pub(crate) async fn notify(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    contact_id: u64,
    kind: &str,
    now: DateTime<Utc>,
) -> Result<bool, StoreError> {
    if notify_gesperrt(&mut **tx, contact_id, kind, now).await? {
        return Ok(false);
    }
    sqlx::query("DELETE FROM notify_log WHERE sent_at < ? LIMIT 100")
        .bind(millis(now - Duration::days(2)))
        .execute(&mut **tx)
        .await?;
    // nl-frei: Öffentlicher Weg: Anmeldung, Bestätigung, Abmeldung und Spiegel von Stufe B, keine Sicht der Verwaltung
    sqlx::query("INSERT INTO notify_log (contact_id, kind, sent_at) VALUES (?, ?, ?)")
        .bind(contact_id)
        .bind(kind)
        .bind(millis(now))
        .execute(&mut **tx)
        .await?;
    Ok(true)
}

/// At most one mail of this kind per person in 24 hours (the info mail to a known address): `true` and noted when it
/// may go out. Locks the person's row, so simultaneous requests count one after the other.
pub(crate) async fn notify_daily(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    contact_id: u64,
    kind: &str,
    now: DateTime<Utc>,
) -> Result<bool, StoreError> {
    // nl-frei: Öffentlicher Weg: Eintragung über ein Formular; die Nummer stammt aus der Suche nach der Adresse des Kunden
    sqlx::query("SELECT id FROM contacts WHERE id = ? FOR UPDATE")
        .bind(contact_id)
        .fetch_optional(&mut **tx)
        .await?;
    let recent: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notify_log WHERE contact_id = ? AND kind = ? AND sent_at > ?",
    )
    .bind(contact_id)
    .bind(kind)
    .bind(millis(now - Duration::days(1)))
    .fetch_one(&mut **tx)
    .await?;
    if recent > 0 {
        return Ok(false);
    }
    // nl-frei: Öffentlicher Weg: Eintragung über ein Formular, keine Sicht der Verwaltung
    sqlx::query("INSERT INTO notify_log (contact_id, kind, sent_at) VALUES (?, ?, ?)")
        .bind(contact_id)
        .bind(kind)
        .bind(millis(now))
        .execute(&mut **tx)
        .await?;
    Ok(true)
}

pub(crate) async fn contact_by_id<'e, E: sqlx::MySqlExecutor<'e>>(
    ex: E,
    id: u64,
) -> Result<Contact, StoreError> {
    Ok(sqlx::query_as::<_, Contact>(select_contact!("id = ?"))
        .bind(id)
        .fetch_one(ex)
        .await?)
}

/// Test helpers with a real database: a fresh database per test, removed again when the test run ends.
///
/// A test run is one test process. Its databases are named `t_<run>_<random>` and its temporary folder
/// `newsletter-testrun-<run>`. They are dropped when the process ends (also with failing tests). After an abort the
/// next run removes them: a run holds the database lock `newsletter_testrun_<run>` and a file lock in its folder for
/// as long as it lives, so only leftovers of dead runs are touched.
#[cfg(any(test, feature = "testhilfen"))]
pub mod testdb {
    use super::Store;
    use sqlx::Connection;
    use sqlx::mysql::MySqlConnection;
    use std::fs::File;
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    const FOLDER_PREFIX: &str = "newsletter-testrun-";
    /// Databases without a run in their name (older test code) are removed once nothing in them is newer.
    const UNNAMED_RUN_MIN_AGE: Duration = Duration::from_secs(6 * 3600);

    struct Run {
        id: String,
        folder: PathBuf,
        /// Held until the process dies.
        _folder_lock: File,
    }

    static RUN: OnceLock<Run> = OnceLock::new();
    static FINISH: AtomicBool = AtomicBool::new(false);
    static FINISHED: AtomicBool = AtomicBool::new(false);

    unsafe extern "C" {
        fn atexit(callback: extern "C" fn()) -> std::ffi::c_int;
    }

    fn server_url() -> String {
        std::env::var("TEST_DATABASE_URL")
            .expect("TEST_DATABASE_URL fehlt (z. B. mysql://root:pw@127.0.0.1:3306); make test startet eine MariaDB")
            .trim_end_matches('/')
            .to_string()
    }

    fn random(len: usize) -> String {
        crate::links::new_token().replace(['-', '_'], "x")[..len].to_lowercase()
    }

    /// Erwartet `TEST_DATABASE_URL` (Server-Adresse mit Rechten zum Anlegen von Datenbanken).
    pub async fn fresh() -> Store {
        Store::connect(&fresh_url().await)
            .await
            .expect("Store öffnen")
    }

    /// Legt eine leere Datenbank an und liefert ihre Adresse.
    pub async fn fresh_url() -> String {
        let base = server_url();
        let name = format!("t_{}_{}", current_run().id, random(8));
        let pool = sqlx::mysql::MySqlPoolOptions::new()
            .max_connections(1)
            .connect(&base)
            .await
            .expect("Verbindung zur Test-MariaDB");
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&pool)
            .await
            .expect("Datenbank anlegen");
        pool.close().await;
        format!("{base}/{name}")
    }

    /// The temporary folder of this test run; use it instead of `std::env::temp_dir()`.
    pub fn temp_dir() -> PathBuf {
        current_run().folder.clone()
    }

    /// Starts the run on first use: locks, removes leftovers of dead runs and registers the cleanup.
    fn current_run() -> &'static Run {
        RUN.get_or_init(|| {
            let id = random(12);
            let (folder, lock) = create_folder(&id);
            let (ready, is_ready) = std::sync::mpsc::channel();
            let (base, run_id) = (server_url(), id.clone());
            let own_folder = folder.clone();
            // Own thread and runtime: the lock connection has to outlive the runtime of every single test.
            std::thread::spawn(move || {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("runtime")
                    .block_on(keep(&base, &run_id, &own_folder, ready));
            });
            is_ready
                .recv()
                .expect("Verbindung zur Test-MariaDB (Aufräumen)");
            // SAFETY: `finish` is a plain function without arguments that does not unwind.
            unsafe { atexit(finish) };
            Run {
                id,
                folder,
                _folder_lock: lock,
            }
        })
    }

    /// Runs at the end of the process. Only atomics and sleep: thread locals may be gone already.
    extern "C" fn finish() {
        FINISH.store(true, Ordering::SeqCst);
        let start = Instant::now();
        while !FINISHED.load(Ordering::SeqCst) && start.elapsed() < Duration::from_secs(600) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    async fn keep(base: &str, id: &str, folder: &Path, ready: std::sync::mpsc::Sender<()>) {
        let mut conn = MySqlConnection::connect(base)
            .await
            .expect("Verbindung zur Test-MariaDB");
        sqlx::query("SELECT GET_LOCK(?, 0)")
            .bind(lock_name(id))
            .execute(&mut conn)
            .await
            .expect("lock of the test run");
        // Never wait forever for a database somebody still uses; the next run tries again.
        let _ = sqlx::query("SET SESSION lock_wait_timeout = 10")
            .execute(&mut conn)
            .await;
        sweep_dead_runs(&mut conn).await;
        sweep_unnamed(&mut conn, "t\\_%", UNNAMED_RUN_MIN_AGE).await;
        let _ = ready.send(());

        let mut pinged = Instant::now();
        while !FINISH.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(50)).await;
            if pinged.elapsed() > Duration::from_secs(30) {
                let _ = conn.ping().await;
                pinged = Instant::now();
            }
        }
        for name in databases(&mut conn, &format!("t\\_{id}\\_%")).await {
            drop_database(&mut conn, &name).await;
        }
        let _ = std::fs::remove_dir_all(folder);
        FINISHED.store(true, Ordering::SeqCst);
    }

    /// Removes databases and temporary folders of runs that are gone. Every run does this when it starts; a test
    /// that kills a run itself calls it right away.
    pub async fn sweep_dead_runs(conn: &mut MySqlConnection) {
        sweep_runs(conn).await;
        sweep_folders(&std::env::temp_dir());
    }

    fn lock_name(id: &str) -> String {
        format!("newsletter_testrun_{id}")
    }

    async fn databases(conn: &mut MySqlConnection, like: &str) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT CAST(schema_name AS CHAR) FROM information_schema.schemata WHERE schema_name LIKE ?",
        )
        .bind(like)
        .fetch_all(conn)
        .await
        .expect("list of test databases")
    }

    async fn drop_database(conn: &mut MySqlConnection, name: &str) {
        // Another run may sweep the same leftover at the same time.
        let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP DATABASE IF EXISTS `{name}`"
        )))
        .execute(conn)
        .await;
    }

    fn is_random(part: &str, len: usize) -> bool {
        part.len() == len
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    }

    /// Removes the databases of runs that no longer hold their lock.
    async fn sweep_runs(conn: &mut MySqlConnection) {
        for name in databases(conn, "t\\_%").await {
            let Some((id, rest)) = name.strip_prefix("t_").and_then(|n| n.split_once('_')) else {
                continue;
            };
            if !is_random(id, 12) || !is_random(rest, 8) {
                continue;
            }
            let dead: i64 = sqlx::query_scalar("SELECT IS_USED_LOCK(?) IS NULL")
                .bind(lock_name(id))
                .fetch_one(&mut *conn)
                .await
                .unwrap_or(0);
            if dead == 1 {
                drop_database(conn, &name).await;
            }
        }
    }

    /// Removes databases named `t_<16 characters>` by older test code, which holds no lock: only when they have
    /// tables, none of them is newer than `min_age` and nobody is connected to them.
    pub async fn sweep_unnamed(conn: &mut MySqlConnection, like: &str, min_age: Duration) {
        for name in databases(conn, like).await {
            if !name.strip_prefix("t_").is_some_and(|n| is_random(n, 16)) {
                continue;
            }
            let unused: i64 = sqlx::query_scalar(
                "SELECT COALESCE(MAX(create_time) <= NOW() - INTERVAL ? SECOND, 0) \
                 AND NOT EXISTS (SELECT 1 FROM information_schema.processlist WHERE db = ?) \
                 FROM information_schema.tables WHERE table_schema = ?",
            )
            .bind(min_age.as_secs())
            .bind(&name)
            .bind(&name)
            .fetch_one(&mut *conn)
            .await
            .unwrap_or(0);
            if unused == 1 {
                drop_database(conn, &name).await;
            }
        }
    }

    /// The folder is locked before it gets its name, so a sweeping run never sees it unlocked.
    fn create_folder(id: &str) -> (PathBuf, File) {
        let tmp = std::env::temp_dir();
        let new = tmp.join(format!(".new-{FOLDER_PREFIX}{id}"));
        std::fs::create_dir_all(&new).expect("temporary folder");
        let lock = File::create(new.join(".lock")).expect("lock file");
        lock.lock().expect("lock of the temporary folder");
        let folder = tmp.join(format!("{FOLDER_PREFIX}{id}"));
        std::fs::rename(&new, &folder).expect("temporary folder");
        (folder, lock)
    }

    fn sweep_folders(tmp: &Path) {
        for entry in std::fs::read_dir(tmp).into_iter().flatten().flatten() {
            if !entry
                .file_name()
                .to_string_lossy()
                .starts_with(FOLDER_PREFIX)
            {
                continue;
            }
            if let Ok(lock) = File::open(entry.path().join(".lock"))
                && lock.try_lock().is_ok()
            {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    /// sqlx reads the applied versions once before it runs: two files with one version break every start.
    #[test]
    fn migration_versions_are_unique() {
        let mut seen = std::collections::BTreeMap::new();
        for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations")).unwrap()
        {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let version = name.split('_').next().unwrap().to_string();
            if let Some(other) = seen.insert(version.clone(), name.clone()) {
                panic!("migration version {version} twice: {other} and {name}");
            }
        }
    }

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap()
    }

    fn ts(s: &str) -> Option<NaiveDateTime> {
        Some(NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap())
    }

    fn input(email: &str, now: DateTime<Utc>) -> SignupInput {
        SignupInput {
            email: email.into(),
            source: "website".into(),
            consent_version: "2026-12".into(),
            ip: "192.0.2.10".into(),
            now,
        }
    }

    async fn signup(s: &Store, email: &str, now: DateTime<Utc>) -> String {
        s.signup(&input(email, now))
            .await
            .unwrap()
            .expect("Token")
            .0
    }

    async fn count(s: &Store) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM contacts")
            .fetch_one(s.pool())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn migration_legt_tabelle_an_und_ist_wiederholbar() {
        let s = testdb::fresh().await;
        s.migrate().await.expect("zweite Migration");
        s.ping().await.unwrap();
        let q = "INSERT INTO contacts (email, status, source) VALUES (?, ?, 'test')";
        sqlx::query(q)
            .bind("b@example.test")
            .bind("pending")
            .execute(s.pool())
            .await
            .unwrap();
        assert!(
            sqlx::query(q)
                .bind("B@example.test")
                .bind("pending")
                .execute(s.pool())
                .await
                .is_err(),
            "doppelte E-Mail"
        );
        assert!(
            sqlx::query(q)
                .bind("c@example.test")
                .bind("kaputt")
                .execute(s.pool())
                .await
                .is_err(),
            "ungültiger Status"
        );
    }

    /// A database from before card 75584588 (up to 0046_media_fetches) takes 0048_draft_edited on the next start.
    #[tokio::test]
    async fn a_database_from_before_draft_edited_migrates_on() {
        let url = testdb::fresh_url().await;
        let s = Store::connect(&url).await.expect("fresh database");
        for sql in [
            "DELETE FROM _sqlx_migrations WHERE version = 48",
            "ALTER TABLE campaigns DROP COLUMN edited_at, DROP COLUMN edited_by",
        ] {
            sqlx::query(sql).execute(&s.pool).await.unwrap();
        }
        drop(s);
        let s = Store::connect(&url)
            .await
            .expect("start after the renumbering");
        let n: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM information_schema.columns WHERE table_schema = DATABASE() \
             AND table_name = 'campaigns' AND column_name IN ('edited_at', 'edited_by')",
        )
        .fetch_one(&s.pool)
        .await
        .unwrap();
        assert_eq!(n, 2);
    }

    #[tokio::test]
    async fn gleichzeitige_migration_scheitert_nicht() {
        for _ in 0..3 {
            let url = testdb::fresh_url().await;
            let starts: Vec<_> = (0..4)
                .map(|_| {
                    let url = url.clone();
                    tokio::spawn(async move { Store::connect(&url).await })
                })
                .collect();
            for s in starts {
                s.await.unwrap().expect("Start mit Migration");
            }
        }
    }

    #[tokio::test]
    async fn neue_anmeldung_ist_wartend() {
        let s = testdb::fresh().await;
        let tok = signup(&s, "neu@example.test", t0()).await;
        let c = s.contact_by_email("neu@example.test").await.unwrap();
        assert_eq!(c.status, STATUS_PENDING);
        assert_eq!(c.source, "website");
        assert_eq!(c.consent_text_version.as_deref(), Some("2026-12"));
        assert_eq!(c.signup_at, ts("2026-12-03 10:00:00"));
        assert_eq!(c.confirm_expires_at, ts("2026-12-10 10:00:00"));
        let unsub = c.unsubscribe_token.clone().unwrap();
        assert_eq!(unsub.len(), 43);
        assert_ne!(unsub, tok);
        assert_eq!(c.confirmed_at, None);
        assert_eq!(c.unsubscribed_at, None);
        assert_eq!(c.signup_ip.as_deref(), Some("192.0.2.10"));
        assert_eq!(c.confirm_ip, None);
    }

    #[tokio::test]
    async fn erneute_anmeldung_wartend_erneuert_token() {
        let s = testdb::fresh().await;
        let t1 = signup(&s, "warte@example.test", t0()).await;
        let unsub = s
            .contact_by_email("warte@example.test")
            .await
            .unwrap()
            .unsubscribe_token;
        let t2 = signup(&s, "WARTE@example.test", t0() + Duration::hours(1)).await;
        assert_ne!(t1, t2);
        assert!(matches!(
            s.confirm(&t1, t0() + Duration::hours(2), "192.0.2.20")
                .await,
            Err(StoreError::NotFound)
        ));
        let c = s.contact_by_email("warte@example.test").await.unwrap();
        assert_eq!(
            c.unsubscribe_token, unsub,
            "Abmelde-Token darf sich nicht ändern"
        );
        assert_eq!(c.confirm_expires_at, ts("2026-12-10 11:00:00"));
        assert_eq!(count(&s).await, 1);
    }

    #[tokio::test]
    async fn bestaetigen() {
        let s = testdb::fresh().await;
        let tok = signup(&s, "ok@example.test", t0()).await;
        s.bestaetigung(&tok, t0() + Duration::hours(1))
            .await
            .unwrap();
        assert_eq!(
            s.contact_by_email("ok@example.test").await.unwrap().status,
            STATUS_PENDING,
            "Prüfen ändert nichts"
        );
        let c = s
            .confirm(&tok, t0() + Duration::hours(1), "2001:db8::1")
            .await
            .unwrap();
        assert_eq!(c.status, STATUS_SUBSCRIBED);
        assert_eq!(c.signup_ip.as_deref(), Some("192.0.2.10"));
        assert_eq!(c.confirm_ip.as_deref(), Some("2001:db8::1"));
        assert_eq!(c.confirmed_at, ts("2026-12-03 11:00:00"));
        assert_eq!(c.email, "ok@example.test");
        assert!(c.unsubscribe_token.is_some());
        let left: Option<String> = sqlx::query_scalar(
            "SELECT confirm_token FROM contacts WHERE email = 'ok@example.test'",
        )
        .fetch_one(s.pool())
        .await
        .unwrap();
        assert_eq!(left, None, "confirm_token nicht gelöscht");
        assert!(matches!(
            s.confirm(&tok, t0() + Duration::hours(2), "192.0.2.20")
                .await,
            Err(StoreError::NotFound)
        ));
    }

    #[tokio::test]
    async fn bestaetigen_abgelaufen() {
        let s = testdb::fresh().await;
        let tok = signup(&s, "spaet@example.test", t0()).await;
        let late = t0() + confirm_ttl() + Duration::seconds(1);
        assert!(matches!(
            s.bestaetigung(&tok, late).await,
            Err(StoreError::Expired)
        ));
        assert!(matches!(
            s.confirm(&tok, late, "192.0.2.20").await,
            Err(StoreError::Expired)
        ));
        assert_eq!(
            s.contact_by_email("spaet@example.test")
                .await
                .unwrap()
                .status,
            STATUS_PENDING
        );
        assert!(matches!(
            s.bestaetigung("unbekannt", t0()).await,
            Err(StoreError::NotFound)
        ));
        assert!(matches!(
            s.bestaetigung("", t0()).await,
            Err(StoreError::NotFound)
        ));
    }

    #[tokio::test]
    async fn angemeldet_erneut_anmelden_aendert_nichts() {
        let s = testdb::fresh().await;
        let tok = signup(&s, "dabei@example.test", t0()).await;
        s.confirm(&tok, t0(), "192.0.2.20").await.unwrap();
        let before = s.contact_by_email("dabei@example.test").await.unwrap();
        let r = s
            .signup(&input("dabei@example.test", t0() + Duration::days(1)))
            .await
            .unwrap();
        assert_eq!(r, None);
        assert_eq!(
            s.contact_by_email("dabei@example.test").await.unwrap(),
            before
        );
    }

    #[tokio::test]
    async fn abmelden_ist_idempotent() {
        let s = testdb::fresh().await;
        let tok = signup(&s, "weg@example.test", t0()).await;
        let c0 = s.confirm(&tok, t0(), "192.0.2.20").await.unwrap();
        let ut = c0.unsubscribe_token.unwrap();
        s.abmeldung(&ut).await.unwrap();
        let c = s.unsubscribe(&ut, t0() + Duration::hours(1)).await.unwrap();
        assert_eq!(c.status, STATUS_UNSUBSCRIBED);
        assert_eq!(c.unsubscribed_at, ts("2026-12-03 11:00:00"));
        let c2 = s.unsubscribe(&ut, t0() + Duration::hours(2)).await.unwrap();
        assert_eq!(
            c2.unsubscribed_at, c.unsubscribed_at,
            "Zeitpunkt darf sich nicht ändern"
        );
        assert!(matches!(
            s.unsubscribe("unbekannt", t0()).await,
            Err(StoreError::NotFound)
        ));
        assert!(matches!(s.abmeldung("").await, Err(StoreError::NotFound)));
    }

    #[tokio::test]
    async fn abmelden_vor_bestaetigung_macht_link_ungueltig() {
        let s = testdb::fresh().await;
        let tok = signup(&s, "doch-nicht@example.test", t0()).await;
        let ut = s
            .contact_by_email("doch-nicht@example.test")
            .await
            .unwrap()
            .unsubscribe_token
            .unwrap();
        s.unsubscribe(&ut, t0()).await.unwrap();
        assert!(matches!(
            s.confirm(&tok, t0(), "192.0.2.20").await,
            Err(StoreError::NotFound)
        ));
    }

    #[tokio::test]
    async fn nach_abmeldung_wieder_anmelden() {
        let s = testdb::fresh().await;
        let tok = signup(&s, "zurueck@example.test", t0()).await;
        let c0 = s.confirm(&tok, t0(), "192.0.2.20").await.unwrap();
        s.unsubscribe(
            c0.unsubscribe_token.as_deref().unwrap(),
            t0() + Duration::hours(1),
        )
        .await
        .unwrap();
        let r2 = s
            .signup(&SignupInput {
                email: "zurueck@example.test".into(),
                source: "flyer".into(),
                consent_version: "2027-01".into(),
                ip: "198.51.100.7".into(),
                now: t0() + Duration::hours(48),
            })
            .await
            .unwrap()
            .expect("Token")
            .0;
        // Bis zur Bestätigung bleibt die Abmeldung samt Nachweis stehen (Audit F2).
        let c = s.contact_by_email("zurueck@example.test").await.unwrap();
        assert_eq!(c.status, STATUS_UNSUBSCRIBED);
        assert_eq!(c.source, "website");
        assert_eq!(c.unsubscribed_at, ts("2026-12-03 11:00:00"));
        assert_eq!(c.confirm_ip.as_deref(), Some("192.0.2.20"));
        let c = s
            .confirm(&r2, t0() + Duration::hours(49), "192.0.2.21")
            .await
            .unwrap();
        assert_eq!(c.status, STATUS_SUBSCRIBED);
        assert_eq!(c.source, "flyer");
        assert_eq!(c.consent_text_version.as_deref(), Some("2027-01"));
        assert_eq!(c.signup_at, ts("2026-12-05 10:00:00"));
        assert_eq!(c.unsubscribed_at, None);
        assert_eq!(c.confirmed_at, ts("2026-12-05 11:00:00"));
        assert_eq!(c.unsubscribe_token, c0.unsubscribe_token);
        assert_eq!(
            c.signup_ip.as_deref(),
            Some("198.51.100.7"),
            "bestätigte neue Anmeldung ist der Nachweis"
        );
        assert_eq!(c.confirm_ip.as_deref(), Some("192.0.2.21"));
    }

    #[tokio::test]
    async fn bereinigt_ist_gueltig_und_neuanmeldung_ist_wartend() {
        let s = testdb::fresh().await;
        sqlx::query(
            "INSERT INTO contacts (email, status, source, unsubscribe_token) VALUES (?, ?, 'test', ?)",
        )
        .bind("bereinigt@example.test")
        .bind(STATUS_CLEANED)
        .bind(crate::links::new_token())
        .execute(s.pool())
        .await
        .expect("Status cleaned erlaubt");
        let tok = signup(&s, "bereinigt@example.test", t0()).await;
        let c = s.contact_by_email("bereinigt@example.test").await.unwrap();
        assert_eq!(
            c.status, STATUS_CLEANED,
            "bleibt bis zur Bestätigung (Double-Opt-in)"
        );
        let c = s.confirm(&tok, t0(), "192.0.2.20").await.unwrap();
        assert_eq!(c.status, STATUS_SUBSCRIBED);
    }

    /// Status und Einwilligungsnachweis eines Kontakts.
    fn nachweis(c: &Contact) -> impl PartialEq + std::fmt::Debug + use<> {
        (
            c.status.clone(),
            c.source.clone(),
            c.consent_text_version.clone(),
            c.signup_at,
            c.signup_ip.clone(),
            c.confirmed_at,
            c.confirm_ip.clone(),
            c.unsubscribed_at,
        )
    }

    /// F2 (Audit 03.12.): Eine Neuanmeldung ohne Bestätigung ändert weder Status noch Nachweis eines
    /// abgemeldeten, bereinigten oder wartenden Kontakts. Erst die Bestätigung übernimmt die neue Anmeldung.
    #[tokio::test]
    async fn fremde_neuanmeldung_aendert_abmeldung_und_nachweis_nicht() {
        let s = testdb::fresh().await;
        let tok = signup(&s, "opfer@example.test", t0()).await;
        let c0 = s.confirm(&tok, t0(), "192.0.2.20").await.unwrap();
        s.unsubscribe(
            c0.unsubscribe_token.as_deref().unwrap(),
            t0() + Duration::hours(1),
        )
        .await
        .unwrap();
        let vorher = s.contact_by_email("opfer@example.test").await.unwrap();
        let fremd = SignupInput {
            email: "opfer@example.test".into(),
            source: "fremd".into(),
            consent_version: "2027-01".into(),
            ip: "198.51.100.66".into(),
            now: t0() + Duration::hours(2),
        };
        let t2 = s.signup(&fremd).await.unwrap().expect("Token").0;
        let nachher = s.contact_by_email("opfer@example.test").await.unwrap();
        assert_eq!(
            nachweis(&nachher),
            nachweis(&vorher),
            "Abmeldung und Nachweis bleiben bis zur Bestätigung"
        );
        assert_eq!(nachher.status, STATUS_UNSUBSCRIBED);
        assert_eq!(nachher.unsubscribed_at, ts("2026-12-03 11:00:00"));
        assert_eq!(nachher.confirm_ip.as_deref(), Some("192.0.2.20"));
        // Erst die Bestätigung (Nachweis des Postfachs) übernimmt die neue Anmeldung.
        let c = s
            .confirm(&t2, t0() + Duration::hours(3), "198.51.100.67")
            .await
            .unwrap();
        assert_eq!(c.status, STATUS_SUBSCRIBED);
        assert_eq!(c.source, "fremd");
        assert_eq!(c.consent_text_version.as_deref(), Some("2027-01"));
        assert_eq!(c.signup_at, ts("2026-12-03 12:00:00"));
        assert_eq!(c.signup_ip.as_deref(), Some("198.51.100.66"));
        assert_eq!(c.confirm_ip.as_deref(), Some("198.51.100.67"));
        assert_eq!(c.confirmed_at, ts("2026-12-03 13:00:00"));
        assert_eq!(c.unsubscribed_at, None);
        assert_eq!(c.unsubscribe_token, c0.unsubscribe_token);

        // Bereinigt: ebenso.
        sqlx::query(
            "INSERT INTO contacts (email, status, source, unsubscribe_token, unsubscribed_at) VALUES (?, ?, 'import', ?, ?)",
        )
        .bind("weg@example.test")
        .bind(STATUS_CLEANED)
        .bind(crate::links::new_token())
        .bind(ts("2026-01-01 00:00:00"))
        .execute(s.pool())
        .await
        .unwrap();
        let vorher = s.contact_by_email("weg@example.test").await.unwrap();
        let t3 = signup(&s, "weg@example.test", t0()).await;
        assert_eq!(
            nachweis(&s.contact_by_email("weg@example.test").await.unwrap()),
            nachweis(&vorher)
        );
        assert_eq!(
            s.confirm(&t3, t0(), "192.0.2.20").await.unwrap().status,
            STATUS_SUBSCRIBED
        );

        // Wartend: die erste Anmeldung bleibt Nachweis, bis eine bestätigt wird.
        signup(&s, "warte@example.test", t0()).await;
        let vorher = s.contact_by_email("warte@example.test").await.unwrap();
        let t4 = s
            .signup(&SignupInput {
                email: "warte@example.test".into(),
                ..fremd.clone()
            })
            .await
            .unwrap()
            .unwrap()
            .0;
        let nachher = s.contact_by_email("warte@example.test").await.unwrap();
        assert_eq!(
            (&nachher.signup_ip, &nachher.signup_at, &nachher.source),
            (&vorher.signup_ip, &vorher.signup_at, &vorher.source)
        );
        let c = s
            .confirm(&t4, t0() + Duration::hours(3), "192.0.2.21")
            .await
            .unwrap();
        assert_eq!(c.signup_ip.as_deref(), Some("198.51.100.66"));
    }

    #[tokio::test]
    async fn unbekannte_adresse() {
        let s = testdb::fresh().await;
        assert!(matches!(
            s.contact_by_email("nie@example.test").await,
            Err(StoreError::NotFound)
        ));
    }
}
