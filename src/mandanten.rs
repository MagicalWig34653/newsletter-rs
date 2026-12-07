//! Kunden (Mandanten, Konzept Mandanten Stufe 2): anlegen, umbenennen, eigene Angaben (Farbe, Texte,
//! Rückmeldung, Website-Anbindung) und der Wechsel des Schlüssels, mit dem Geheimnisse in der Datenbank liegen.
//!
//! Alles hier steht in der Datenbank; leer heißt Vorgabe des Programms. Werte der Umgebung übernimmt
//! [`startwerte_uebernehmen`] einmal zum ersten Kunden (`MANDANT`), danach zählt nur die Verwaltung.

use crate::benutzer::protokollieren;
use crate::config::{MAX_BUTTON, MAX_TEXT, Texts};
use crate::mailserver::MANDANT;
use crate::schluessel::Schluessel;
use crate::store::{Store, StoreError, millis};
use chrono::{DateTime, Utc};

/// Gruppen, mit denen ein neuer Kunde beginnt (wie beim ersten, Migration 0010): Name, Beschreibung, Rechte.
/// Leere Rechteliste: alle.
const GRUPPEN: &[(&str, &str, &[&str])] = &[
    ("Verwaltung", "Darf alles", &[]),
    (
        "Adresspflege",
        "Empfänger ansehen, hinzufügen, ändern und abmelden",
        &[
            "kontakte.lesen",
            "kontakte.anlegen",
            "kontakte.aendern",
            "kontakte.abmelden",
        ],
    ),
];

#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct Mandant {
    pub id: u64,
    pub name: String,
    /// Teil der Adressen (`/k/<kennung>/…`); beim ersten Kunden leer. Bleibt beim Umbenennen gleich, damit
    /// Links in verschickten Mails weiter gelten.
    pub kennung: Option<String>,
    pub akzentfarbe: Option<String>,
    pub ueberschrift: Option<String>,
    pub einleitung: Option<String>,
    pub knopf: Option<String>,
    pub thema: Option<String>,
    /// Adressen für die Rückmeldung nach einem Versand, durch Komma getrennt.
    pub rueckmeldung_an: Option<String>,
    /// Adressen, an die der Assistent Test-Mails schickt, durch Komma getrennt.
    pub pruefadressen: Option<String>,
    /// Verschlüsselt (`v1:…`).
    pub website_schluessel: Option<String>,
    /// Verschlüsselt (`v1:…`).
    pub turnstile_secret: Option<String>,
    /// Stand des Einwilligungstextes; wird mit jeder Anmeldung gespeichert.
    pub einwilligung_version: Option<String>,
    /// Zustellversuche je Mail bei vorübergehenden Fehlern.
    pub versuche: Option<u32>,
    /// Ursprünge, von denen der Assistent Fotos laden darf, durch Komma getrennt.
    pub foto_quellen: Option<String>,
    /// Darf der Assistent für diesen Kunden arbeiten?
    pub assistent: Option<bool>,
}

/// Vorgaben, wenn in der Verwaltung nichts eingetragen ist.
pub const FARBE: &str = "#0054a3";
pub const EINWILLIGUNG: &str = "2026-12";
pub const VERSUCHE: u32 = 4;
pub const TAKT_MS: u32 = 5000;

macro_rules! select_mandant {
    ($rest:literal) => {
        concat!(
            "SELECT id, name, kennung, akzentfarbe, ueberschrift, einleitung, knopf, thema, rueckmeldung_an, ",
            "pruefadressen, website_schluessel, turnstile_secret, einwilligung_version, versuche, foto_quellen, ",
            "assistent FROM mandanten ",
            $rest
        )
    };
}

/// Kommagetrennte Adressen als Liste.
pub fn adressen(s: &str) -> Vec<String> {
    s.split(',')
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(String::from)
        .collect()
}

impl Mandant {
    /// Wo die öffentlichen Seiten dieses Kunden liegen.
    pub fn basis(&self, public_url: &str) -> String {
        match &self.kennung {
            Some(k) => format!("{public_url}/k/{k}"),
            None => public_url.to_string(),
        }
    }

    /// Texte der Anmeldeseite: eigene Angaben, sonst die Vorgaben.
    pub fn texte(&self) -> Texts {
        let mut t = Texts::default();
        for (feld, eigen) in [
            (&mut t.heading, &self.ueberschrift),
            (&mut t.intro, &self.einleitung),
            (&mut t.button, &self.knopf),
            (&mut t.topic, &self.thema),
        ] {
            if let Some(e) = eigen {
                feld.clone_from(e);
            }
        }
        t
    }

    pub fn farbe(&self) -> &str {
        self.akzentfarbe.as_deref().unwrap_or(FARBE)
    }

    pub fn einwilligung(&self) -> &str {
        self.einwilligung_version.as_deref().unwrap_or(EINWILLIGUNG)
    }

    pub fn versuche(&self) -> u32 {
        self.versuche.unwrap_or(VERSUCHE)
    }

    pub fn rueckmeldung(&self) -> Vec<String> {
        adressen(self.rueckmeldung_an.as_deref().unwrap_or_default())
    }

    /// Erlaubte Empfänger von Test-Mails (klein geschrieben).
    pub fn pruefadressen(&self) -> Vec<String> {
        crate::mcp::adressliste(self.pruefadressen.as_deref().unwrap_or_default())
    }

    /// Leer: Fotos aus dem Chat sind aus.
    pub fn foto_quellen(&self) -> Vec<String> {
        adressen(self.foto_quellen.as_deref().unwrap_or_default())
    }

    pub fn assistent(&self) -> bool {
        self.assistent == Some(true)
    }
}

/// Ist der Assistent bei irgendeinem Kunden an? Sonst gibt es `/mcp` nicht.
pub async fn assistent_irgendwo(st: &Store) -> Result<bool, StoreError> {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mandanten WHERE assistent = 1")
        .fetch_one(st.pool())
        .await?;
    Ok(n > 0)
}

/// Abstand der Versanddurchläufe in Millisekunden (für den ganzen Server).
pub async fn takt_ms(st: &Store) -> Result<u32, StoreError> {
    let v: Option<u32> = sqlx::query_scalar("SELECT takt_ms FROM mandanten WHERE id = ?")
        .bind(MANDANT)
        .fetch_one(st.pool())
        .await?;
    Ok(v.unwrap_or(TAKT_MS))
}

/// Merkt sich, dass für diese Spalte die Umgebung nicht mehr gilt.
async fn als_erledigt(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    mandant: u64,
    spalte: &str,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE mandanten SET uebernommen = CONCAT(uebernommen, ',', ?) \
         WHERE id = ? AND FIND_IN_SET(?, uebernommen) = 0",
    )
    .bind(spalte)
    .bind(mandant)
    .bind(spalte)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Übernimmt geprüfte Werte der Umgebung (`Config::startwerte`) je Spalte genau einmal zum ersten Kunden und
/// überschreibt nie, was schon in der Verwaltung steht. Liefert die übernommenen Spalten.
pub async fn startwerte_uebernehmen(
    st: &Store,
    werte: &[(&'static str, String)],
) -> Result<Vec<&'static str>, StoreError> {
    let mut tx = st.pool().begin().await?;
    let erledigt: String =
        sqlx::query_scalar("SELECT uebernommen FROM mandanten WHERE id = ? FOR UPDATE")
            .bind(MANDANT)
            .fetch_one(&mut *tx)
            .await?;
    let mut neu = Vec::new();
    for (spalte, wert) in werte {
        if erledigt.split(',').any(|e| e == *spalte) {
            continue;
        }
        // Die Spaltennamen sind Konstanten aus `config.rs`.
        let q = format!("UPDATE mandanten SET {spalte} = COALESCE({spalte}, ?) WHERE id = ?");
        sqlx::query(sqlx::AssertSqlSafe(q))
            .bind(wert)
            .bind(MANDANT)
            .execute(&mut *tx)
            .await?;
        als_erledigt(&mut tx, MANDANT, spalte).await?;
        neu.push(*spalte);
    }
    tx.commit().await?;
    Ok(neu)
}

/// Änderung der Angaben eines Kunden. `None`: bleibt; leer: zurück zur Vorgabe bzw. entfernen.
#[derive(Debug, Default, Clone, serde::Deserialize)]
pub struct Angaben {
    pub akzentfarbe: Option<String>,
    pub ueberschrift: Option<String>,
    pub einleitung: Option<String>,
    pub knopf: Option<String>,
    pub thema: Option<String>,
    pub rueckmeldung_an: Option<String>,
    pub pruefadressen: Option<String>,
    pub website_schluessel: Option<String>,
    pub turnstile_secret: Option<String>,
    pub einwilligung_version: Option<String>,
    pub versuche: Option<String>,
    /// Nur Superadmins (das Programm ruft diese Adressen ab).
    pub foto_quellen: Option<String>,
    /// `an` oder `aus`.
    pub assistent: Option<String>,
    /// Nur Superadmins; gilt für den ganzen Server.
    pub takt_sekunden: Option<String>,
}

impl Angaben {
    /// Prüft und glättet die Eingaben; Fehlertext in Alltagssprache.
    pub fn pruefen(mut self) -> Result<Angaben, String> {
        for (feld, name, max) in [
            (&mut self.ueberschrift, "Überschrift", MAX_TEXT),
            (&mut self.einleitung, "Einleitung", MAX_TEXT),
            (&mut self.knopf, "Beschriftung des Knopfs", MAX_BUTTON),
            (&mut self.thema, "Thema", MAX_TEXT),
            (&mut self.turnstile_secret, "Turnstile-Geheimnis", 200),
            (&mut self.website_schluessel, "Website-Schlüssel", 200),
        ] {
            let Some(v) = feld else { continue };
            *v = v.trim().to_string();
            if v.chars().count() > max || v.chars().any(char::is_control) {
                return Err(format!(
                    "{name}: bitte eine Zeile mit höchstens {max} Zeichen."
                ));
            }
        }
        if let Some(f) = &mut self.akzentfarbe {
            *f = f.trim().to_ascii_lowercase();
            let gut = f.is_empty()
                || (f.len() == 7
                    && f.starts_with('#')
                    && f[1..].chars().all(|c| c.is_ascii_hexdigit()));
            if !gut {
                return Err("Akzentfarbe: bitte in der Form #0054a3.".into());
            }
        }
        for feld in [&mut self.rueckmeldung_an, &mut self.pruefadressen] {
            let Some(v) = feld else { continue };
            let mut gut = Vec::new();
            for a in adressen(v) {
                gut.push(
                    crate::web::normalize_email(&a)
                        .ok_or_else(|| format!("Keine gültige E-Mail-Adresse: {a}"))?,
                );
            }
            if gut.len() > 10 {
                return Err("Höchstens zehn Adressen.".into());
            }
            *v = gut.join(", ");
        }
        if let Some(v) = &mut self.einwilligung_version {
            *v = v.trim().to_string();
            if v.chars().count() > 64 || v.chars().any(char::is_control) {
                return Err("Stand der Einwilligung: höchstens 64 Zeichen, z. B. 2026-12.".into());
            }
        }
        if let Some(v) = &mut self.versuche {
            *v = v.trim().to_string();
            if !v.is_empty() && !matches!(v.parse::<u32>(), Ok(1..=20)) {
                return Err("Zustellversuche: eine ganze Zahl von 1 bis 20.".into());
            }
        }
        if let Some(v) = &mut self.takt_sekunden {
            *v = v.trim().replace(',', ".");
            if !v.is_empty() && !v.parse::<f64>().is_ok_and(|n| (0.05..=3600.0).contains(&n)) {
                return Err("Versandtakt: Sekunden von 1 bis 3600.".into());
            }
        }
        if let Some(v) = &mut self.assistent {
            *v = v.trim().to_string();
            if !matches!(v.as_str(), "" | "an" | "aus") {
                return Err("Assistent: an oder aus.".into());
            }
        }
        if let Some(v) = &mut self.foto_quellen {
            *v = crate::fotos::quellen(v)?.join(", ");
            if v.len() > 1000 {
                return Err("Foto-Quellen: höchstens 1000 Zeichen.".into());
            }
        }
        match &self.website_schluessel {
            Some(k) if !k.is_empty() && k.len() < crate::website::MIN_SCHLUESSEL => {
                return Err(format!(
                    "Website-Schlüssel: mindestens {} Zeichen.",
                    crate::website::MIN_SCHLUESSEL
                ));
            }
            _ => {}
        }
        Ok(self)
    }
}

impl Store {
    /// Der Kunde dieses Zugriffs.
    pub async fn kunde(&self) -> Result<Mandant, StoreError> {
        sqlx::query_as(select_mandant!("WHERE id = ?"))
            .bind(self.mandant())
            .fetch_optional(self.pool())
            .await?
            .ok_or(StoreError::NotFound)
    }
}

/// Alle Kunden, der erste zuerst.
pub async fn liste(st: &Store) -> Result<Vec<Mandant>, StoreError> {
    Ok(sqlx::query_as(select_mandant!("ORDER BY id"))
        .fetch_all(st.pool())
        .await?)
}

pub async fn je_kennung(st: &Store, kennung: &str) -> Result<Mandant, StoreError> {
    sqlx::query_as(select_mandant!("WHERE kennung = ?"))
        .bind(kennung)
        .fetch_optional(st.pool())
        .await?
        .ok_or(StoreError::NotFound)
}

/// Kennung aus dem Namen: Kleinbuchstaben, Ziffern und Bindestriche.
fn kennung_aus(name: &str) -> String {
    let mut k = String::new();
    for c in name.to_lowercase().chars() {
        match c {
            'ä' => k.push_str("ae"),
            'ö' => k.push_str("oe"),
            'ü' => k.push_str("ue"),
            'ß' => k.push_str("ss"),
            c if c.is_ascii_alphanumeric() => k.push(c),
            _ if !k.is_empty() && !k.ends_with('-') => k.push('-'),
            _ => {}
        }
    }
    k.truncate(36);
    let k = k.trim_end_matches('-');
    if k.is_empty() {
        "kunde".into()
    } else {
        k.into()
    }
}

async fn name_pruefen(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    name: &str,
    ausser: u64,
) -> Result<String, StoreError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err(StoreError::State(
            "Bitte einen Namen (bis 100 Zeichen) eingeben.".into(),
        ));
    }
    let namen: Vec<(u64, String)> = sqlx::query_as("SELECT id, name FROM mandanten FOR UPDATE")
        .fetch_all(&mut **tx)
        .await?;
    if namen
        .iter()
        .any(|(id, n)| *id != ausser && n.to_lowercase() == name.to_lowercase())
    {
        return Err(StoreError::State(
            "Einen Kunden mit diesem Namen gibt es schon.".into(),
        ));
    }
    Ok(name.to_string())
}

/// Legt einen Kunden samt Gruppen an.
pub async fn anlegen(
    st: &Store,
    name: &str,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<u64, StoreError> {
    let mut tx = st.pool().begin().await?;
    let name = name_pruefen(&mut tx, name, 0).await?;
    let basis = kennung_aus(&name);
    let mut kennung = basis.clone();
    let mut n = 1;
    loop {
        let da: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mandanten WHERE kennung = ?")
            .bind(&kennung)
            .fetch_one(&mut *tx)
            .await?;
        if da == 0 {
            break;
        }
        n += 1;
        kennung = format!("{basis}-{n}");
    }
    let id = sqlx::query(
        "INSERT INTO mandanten (name, kennung, created_at, env_uebernommen, website_uebernommen) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&name)
    .bind(&kennung)
    .bind(millis(now))
    .bind(millis(now))
    .bind(millis(now))
    .execute(&mut *tx)
    .await?
    .last_insert_id();
    for (gruppe, beschreibung, rechte) in GRUPPEN {
        let gid =
            sqlx::query("INSERT INTO user_groups (mandant_id, name, description) VALUES (?, ?, ?)")
                .bind(id)
                .bind(gruppe)
                .bind(beschreibung)
                .execute(&mut *tx)
                .await?
                .last_insert_id();
        let rechte: Vec<&str> = if rechte.is_empty() {
            crate::benutzer::RECHTE.iter().map(|(r, _)| *r).collect()
        } else {
            rechte.to_vec()
        };
        for r in rechte {
            sqlx::query("INSERT INTO user_group_rights (group_id, `right`) VALUES (?, ?)")
                .bind(gid)
                .bind(r)
                .execute(&mut *tx)
                .await?;
        }
    }
    protokollieren(
        &mut *tx,
        id,
        von,
        "web",
        "kunde.anlegen",
        ("mandant", Some(id)),
        &name,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn umbenennen(
    st: &Store,
    id: u64,
    name: &str,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let mut tx = st.pool().begin().await?;
    let name = name_pruefen(&mut tx, name, id).await?;
    let da: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mandanten WHERE id = ?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if da == 0 {
        return Err(StoreError::NotFound);
    }
    sqlx::query("UPDATE mandanten SET name = ? WHERE id = ?")
        .bind(&name)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    protokollieren(
        &mut *tx,
        id,
        von,
        "web",
        "kunde.umbenennen",
        ("mandant", Some(id)),
        &name,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Speichert geprüfte Angaben ([`Angaben::pruefen`]) beim Kunden des Zugriffs; Geheimnisse verschlüsselt.
pub async fn angaben_setzen(
    st: &Store,
    a: &Angaben,
    s: &Schluessel,
    von: Option<u64>,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let geheim = |v: &Option<String>| {
        v.as_ref().map(|x| {
            if x.is_empty() {
                String::new()
            } else {
                s.verschluesseln(x)
            }
        })
    };
    let spalten: [(&str, &str, Option<String>); 14] = [
        ("akzentfarbe", "Farbe", a.akzentfarbe.clone()),
        ("ueberschrift", "Überschrift", a.ueberschrift.clone()),
        ("einleitung", "Einleitung", a.einleitung.clone()),
        ("knopf", "Knopf", a.knopf.clone()),
        ("thema", "Thema", a.thema.clone()),
        ("rueckmeldung_an", "Rückmeldung", a.rueckmeldung_an.clone()),
        ("pruefadressen", "Prüfadressen", a.pruefadressen.clone()),
        (
            "website_schluessel",
            "Website-Schlüssel",
            geheim(&a.website_schluessel),
        ),
        (
            "turnstile_secret",
            "Turnstile-Geheimnis",
            geheim(&a.turnstile_secret),
        ),
        (
            "einwilligung_version",
            "Stand der Einwilligung",
            a.einwilligung_version.clone(),
        ),
        ("versuche", "Zustellversuche", a.versuche.clone()),
        ("foto_quellen", "Foto-Quellen", a.foto_quellen.clone()),
        (
            "assistent",
            "Assistent",
            a.assistent.as_deref().map(|v| match v {
                "an" => "1".into(),
                "aus" => "0".into(),
                _ => String::new(),
            }),
        ),
        (
            "takt_ms",
            "Versandtakt",
            a.takt_sekunden.as_deref().map(|v| {
                v.parse::<f64>().map_or_else(
                    |_| String::new(),
                    |s| ((s * 1000.0).round() as u32).to_string(),
                )
            }),
        ),
    ];
    website_pruefen(st, a, s).await?;
    let mut tx = st.pool().begin().await?;
    let mut geaendert = Vec::new();
    for (spalte, name, wert) in spalten {
        let Some(wert) = wert else { continue };
        // Wer die Website-Anbindung hier pflegt, den überschreibt die Umgebung nie mehr.
        if matches!(spalte, "website_schluessel" | "turnstile_secret") {
            sqlx::query(
                "UPDATE mandanten SET website_uebernommen = COALESCE(website_uebernommen, ?) WHERE id = ?",
            )
            .bind(millis(now))
            .bind(st.mandant())
            .execute(&mut *tx)
            .await?;
        }
        // Der Takt gilt für den ganzen Server und steht beim ersten Kunden.
        let ziel = if spalte == "takt_ms" {
            MANDANT
        } else {
            st.mandant()
        };
        let q = format!("UPDATE mandanten SET {spalte} = NULLIF(?, '') WHERE id = ?");
        sqlx::query(sqlx::AssertSqlSafe(q))
            .bind(wert)
            .bind(ziel)
            .execute(&mut *tx)
            .await?;
        als_erledigt(&mut tx, ziel, spalte).await?;
        geaendert.push(name);
    }
    protokollieren(
        &mut *tx,
        st.mandant(),
        von,
        "web",
        "kunde.angaben",
        ("mandant", Some(st.mandant())),
        &format!("Geändert: {}", geaendert.join(", ")),
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Schlüssel und Turnstile-Geheimnis gehören zusammen, und jeder Kunde braucht einen eigenen Schlüssel: an
/// ihm erkennt der Server, wessen Website anmeldet.
async fn website_pruefen(st: &Store, a: &Angaben, s: &Schluessel) -> Result<(), StoreError> {
    let k = st.kunde().await?;
    let wird = |neu: &Option<String>, alt: &Option<String>| {
        neu.as_ref().map_or(alt.is_some(), |n| !n.is_empty())
    };
    if wird(&a.website_schluessel, &k.website_schluessel)
        && !wird(&a.turnstile_secret, &k.turnstile_secret)
    {
        return Err(StoreError::State(
            "Zum Website-Schlüssel gehört das Turnstile-Geheimnis. Bitte beide eintragen.".into(),
        ));
    }
    let Some(neu) = a.website_schluessel.as_ref().filter(|n| !n.is_empty()) else {
        return Ok(());
    };
    let doppelt = liste(st).await?.into_iter().any(|m| {
        m.id != st.mandant()
            && m.website_schluessel
                .is_some_and(|v| s.entschluesseln(&v).is_ok_and(|v| v == *neu))
    });
    if doppelt {
        return Err(StoreError::State(
            "Diesen Website-Schlüssel nutzt schon ein anderer Kunde. Bitte einen neuen erzeugen."
                .into(),
        ));
    }
    Ok(())
}

/// Übernimmt Website-Schlüssel und Turnstile-Geheimnis der Server-Konfiguration einmal zum ersten Kunden
/// (wie die Mailserver-Übernahme). Danach gilt nur noch, was in der Verwaltung steht. `true`: übernommen.
pub async fn website_uebernehmen(
    st: &Store,
    zugang: Option<(&str, &str)>,
    s: &Schluessel,
    now: DateTime<Utc>,
) -> Result<bool, StoreError> {
    let mut tx = st.pool().begin().await?;
    let schon: Option<chrono::NaiveDateTime> =
        sqlx::query_scalar("SELECT website_uebernommen FROM mandanten WHERE id = ? FOR UPDATE")
            .bind(MANDANT)
            .fetch_one(&mut *tx)
            .await?;
    let Some((schluessel, turnstile)) = zugang else {
        return Ok(false);
    };
    if schon.is_some() {
        return Ok(false);
    }
    sqlx::query(
        "UPDATE mandanten SET website_schluessel = ?, turnstile_secret = ?, website_uebernommen = ? WHERE id = ?",
    )
    .bind(s.verschluesseln(schluessel))
    .bind(s.verschluesseln(turnstile))
    .bind(millis(now))
    .bind(MANDANT)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

/// Verschlüsselt alle Geheimnisse der Datenbank vom alten auf den neuen Schlüssel um, in einer Transaktion.
/// Was schon mit dem neuen Schlüssel lesbar ist, bleibt; liefert die Zahl der neu verschlüsselten Werte.
/// Passt ein Wert zu keinem der beiden, bricht der Wechsel ab und nichts ändert sich.
pub async fn schluessel_wechseln(
    st: &Store,
    alt: &Schluessel,
    neu: &Schluessel,
) -> Result<u64, StoreError> {
    let mut tx = st.pool().begin().await?;
    let mut n = 0;
    for (tabelle, spalte) in [
        ("mailserver", "passwort"),
        ("mandanten", "website_schluessel"),
        ("mandanten", "turnstile_secret"),
    ] {
        let q = format!(
            "SELECT id, {spalte} FROM {tabelle} WHERE {spalte} IS NOT NULL AND {spalte} <> '' FOR UPDATE"
        );
        let zeilen: Vec<(u64, String)> = sqlx::query_as(sqlx::AssertSqlSafe(q))
            .fetch_all(&mut *tx)
            .await?;
        for (id, wert) in zeilen {
            if neu.entschluesseln(&wert).is_ok() {
                continue;
            }
            let klar = alt.entschluesseln(&wert).map_err(|_| {
                StoreError::State(format!(
                    "{tabelle}.{spalte} (ID {id}) ist weder mit dem alten noch mit dem neuen Schlüssel lesbar"
                ))
            })?;
            let q = format!("UPDATE {tabelle} SET {spalte} = ? WHERE id = ?");
            sqlx::query(sqlx::AssertSqlSafe(q))
                .bind(neu.verschluesseln(&klar))
                .bind(id)
                .execute(&mut *tx)
                .await?;
            n += 1;
        }
    }
    tx.commit().await?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kennung_ist_adresstauglich() {
        assert_eq!(kennung_aus("Beispielverein Süd"), "beispielverein-sued");
        assert_eq!(kennung_aus("  A & B GmbH!  "), "a-b-gmbh");
        assert_eq!(kennung_aus("…"), "kunde");
    }

    #[test]
    fn leer_heisst_vorgabe_bei_jedem_kunden() {
        let m = Mandant::default();
        assert_eq!(
            (m.farbe(), m.einwilligung(), m.versuche(), m.assistent()),
            (FARBE, EINWILLIGUNG, VERSUCHE, false)
        );
        assert!(m.rueckmeldung().is_empty() && m.pruefadressen().is_empty());
        assert!(m.foto_quellen().is_empty());
    }
}
