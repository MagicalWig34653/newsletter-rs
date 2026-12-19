//! Import des CSV-Exports aus Mailchimp (Audience → Export): angemeldete, abgemeldete und bereinigte
//! Kontakte samt Einwilligungsnachweis. Der Import verschickt nie Mails.

use crate::store::{STATUS_CLEANED, STATUS_SUBSCRIBED, STATUS_UNSUBSCRIBED, Store, StoreError};
use chrono::{DateTime, NaiveDateTime, Utc};
use chrono_tz::Tz;

/// Time zone of the export's timestamps when the caller names none (command line, assistant, admin UI).
pub const DEFAULT_TIMEZONE: Tz = chrono_tz::Europe::Berlin;
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::Read;

/// Herkunft importierter Kontakte.
pub const SOURCE: &str = "mailchimp-import";

/// Welche der drei Export-Dateien.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Art {
    Angemeldet,
    Abgemeldet,
    Bereinigt,
}

impl Art {
    /// Zielstatus der Kontakte dieser Datei.
    pub fn status(self) -> &'static str {
        match self {
            Art::Angemeldet => STATUS_SUBSCRIBED,
            Art::Abgemeldet => STATUS_UNSUBSCRIBED,
            Art::Bereinigt => STATUS_CLEANED,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Art::Angemeldet => "angemeldet",
            Art::Abgemeldet => "abgemeldet",
            Art::Bereinigt => "bereinigt",
        }
    }
}

/// Eine gültige Zeile des Exports; Zeitpunkte in UTC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zeile {
    pub art: Art,
    pub datei: String,
    /// Zeilennummer in der Datei (Kopfzeile = 1).
    pub zeile: u64,
    /// Adresse ohne Leerzeichen am Rand.
    pub email: String,
    pub optin_at: Option<NaiveDateTime>,
    pub optin_ip: Option<String>,
    pub confirm_at: Option<NaiveDateTime>,
    pub confirm_ip: Option<String>,
    /// UNSUB_TIME bzw. CLEAN_TIME.
    pub inaktiv_at: Option<NaiveDateTime>,
}

/// Eine Zeile, die übersprungen wurde oder bei der eine Angabe leer bleibt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hinweis {
    pub datei: String,
    pub zeile: u64,
    /// Gekürzte Adresse, z. B. `a…@example.test`.
    pub adresse: String,
    pub grund: String,
}

/// Ergebnis des Lesens einer Datei.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gelesen {
    pub art: Art,
    pub datei: String,
    /// Gelesene Datenzeilen (ohne Kopfzeile).
    pub gelesen: u64,
    pub zeilen: Vec<Zeile>,
    pub uebersprungen: Vec<Hinweis>,
    pub leer_gelassen: Vec<Hinweis>,
}

/// Der Inhalt eines Export-ZIPs.
#[derive(Debug)]
pub struct Export {
    pub dateien: Vec<Gelesen>,
    /// Dateien im ZIP, die nicht übernommen werden, mit Grund.
    pub ausgelassen: Vec<String>,
}

/// Höchstgröße einer Datei im ZIP nach dem Entpacken.
const MAX_ENTPACKT: u64 = 50 * 1024 * 1024;

/// Liest das ZIP aus Mailchimp („Export audience“) ohne Entpacken. Der Dateiname sagt, welche
/// Kontakte darin stehen (`subscribed_email_audience_export_….csv` usw.); ein CSV mit anderem
/// Namen bricht ab, damit nichts unbemerkt fehlt.
pub fn zip_lesen(name: &str, daten: &[u8], tz: Tz) -> Result<Export, String> {
    let mut e = Export {
        dateien: vec![],
        ausgelassen: vec![],
    };
    for eintrag in zip_eintraege(daten).map_err(|f| format!("{name}: {f}"))? {
        let pfad = eintrag.pfad.to_lowercase();
        let datei = pfad.rsplit('/').next().unwrap_or("");
        // Ordner, macOS-Beiwerk und alles, was kein CSV ist.
        if !datei.ends_with(".csv") || datei.starts_with("._") || pfad.starts_with("__macosx/") {
            continue;
        }
        let anzeige: String = eintrag.pfad.chars().filter(|c| !c.is_control()).collect();
        let art = if pfad.starts_with("sms") {
            e.ausgelassen.push(format!("{anzeige}: SMS-Daten"));
            continue;
        } else if datei.starts_with("subscribed") {
            Art::Angemeldet
        } else if datei.starts_with("unsubscribed") {
            Art::Abgemeldet
        } else if datei.starts_with("cleaned") {
            Art::Bereinigt
        } else if datei.starts_with("non") {
            e.ausgelassen.push(format!(
                "{anzeige}: nie für den Newsletter angemeldet (non-subscribed)"
            ));
            continue;
        } else {
            return Err(format!(
                "{name}: {anzeige} ist keiner Art zuzuordnen (erwartet subscribed…, unsubscribed… \
                 oder cleaned….csv). ZIP entpacken und die Dateien einzeln angeben."
            ));
        };
        let inhalt = eintrag
            .entpacken()
            .map_err(|f| format!("{name}: {anzeige}: {f}"))?;
        e.dateien.push(lesen(art, &anzeige, &inhalt, tz)?);
    }
    if e.dateien.is_empty() {
        return Err(format!(
            "{name}: keine Datei mit angemeldeten, abgemeldeten oder bereinigten Kontakten"
        ));
    }
    Ok(e)
}

struct ZipEintrag<'a> {
    pfad: String,
    methode: u16,
    crc: u32,
    gepackt: &'a [u8],
}

impl ZipEintrag<'_> {
    fn entpacken(&self) -> Result<Vec<u8>, String> {
        let mut raus = vec![];
        let gelesen = match self.methode {
            0 => self.gepackt.take(MAX_ENTPACKT + 1).read_to_end(&mut raus),
            8 => flate2::read::DeflateDecoder::new(self.gepackt)
                .take(MAX_ENTPACKT + 1)
                .read_to_end(&mut raus),
            m => return Err(format!("Packverfahren {m} nicht unterstützt")),
        };
        gelesen.map_err(|e| format!("beschädigt ({e})"))?;
        if raus.len() as u64 > MAX_ENTPACKT {
            return Err("größer als 50 MB".into());
        }
        let mut crc = flate2::Crc::new();
        crc.update(&raus);
        if crc.sum() != self.crc {
            return Err("beschädigt (Prüfsumme falsch)".into());
        }
        Ok(raus)
    }
}

/// Liest das Inhaltsverzeichnis eines ZIPs (ohne ZIP64 und ohne Kennwort).
// shortcut: Archive unter 4 GB mit höchstens 65534 Dateien, für Kontaktexporte weit genug.
fn zip_eintraege(d: &[u8]) -> Result<Vec<ZipEintrag<'_>>, String> {
    const KEIN_ZIP: &str =
        "kein ZIP oder unvollständig (notfalls entpacken und die CSV-Dateien einzeln angeben)";
    let stueck = |ab: usize, n: usize| d.get(ab..ab.checked_add(n)?);
    let u16_bei = |ab| stueck(ab, 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_bei = |ab| stueck(ab, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    // Das Schlussverzeichnis steht am Ende, dahinter höchstens ein Kommentar.
    let ende = (0..d.len().saturating_sub(21))
        .rev()
        .take(1 << 16)
        .find(|&i| {
            stueck(i, 4) == Some(b"PK\x05\x06")
                && u16_bei(i + 20).is_some_and(|k| i + 22 + usize::from(k) == d.len())
        })
        .ok_or(KEIN_ZIP)?;
    let lies = || -> Option<Result<Vec<ZipEintrag<'_>>, String>> {
        let anzahl = u16_bei(ende + 10)?;
        let mut p = u32_bei(ende + 16)? as usize;
        let mut v = vec![];
        for _ in 0..anzahl {
            if stueck(p, 4)? != b"PK\x01\x02" {
                return None;
            }
            let flags = u16_bei(p + 8)?;
            let (methode, crc) = (u16_bei(p + 10)?, u32_bei(p + 16)?);
            let gross = u32_bei(p + 20)? as usize;
            let n = usize::from(u16_bei(p + 28)?);
            let rest = usize::from(u16_bei(p + 30)?) + usize::from(u16_bei(p + 32)?);
            let lokal = u32_bei(p + 42)? as usize;
            let pfad = String::from_utf8_lossy(stueck(p + 46, n)?).into_owned();
            if flags & 1 != 0 {
                return Some(Err("mit Kennwort geschützt".into()));
            }
            if stueck(lokal, 4)? != b"PK\x03\x04" {
                return None;
            }
            let ab =
                lokal + 30 + usize::from(u16_bei(lokal + 26)?) + usize::from(u16_bei(lokal + 28)?);
            v.push(ZipEintrag {
                pfad,
                methode,
                crc,
                gepackt: stueck(ab, gross)?,
            });
            p += 46 + n + rest;
        }
        Some(Ok(v))
    };
    lies().unwrap_or_else(|| Err(KEIN_ZIP.into()))
}

/// Liest eine Export-Datei. Spalten werden über ihren Namen gefunden (Groß-/Kleinschreibung egal);
/// nur „Email Address“ ist Pflicht. Ein Fehler im CSV-Aufbau bricht ab.
pub fn lesen(art: Art, datei: &str, daten: &[u8], tz: Tz) -> Result<Gelesen, String> {
    let mut r = csv::ReaderBuilder::new().from_reader(daten);
    let kopf = r
        .headers()
        .map_err(|e| format!("{datei}: Kopfzeile nicht lesbar: {e}"))?
        .clone();
    let spalte = |name: &str| {
        kopf.iter().position(|h| {
            h.trim_start_matches('\u{feff}')
                .trim()
                .eq_ignore_ascii_case(name)
        })
    };
    let Some(email_i) = ["Email Address", "E-Mail-Adresse", "E-Mail Address"]
        .into_iter()
        .find_map(spalte)
    else {
        // Gefundene Namen zeigen; ohne Kopfzeile stünde hier eine Adresse, die wird nicht gezeigt.
        let gefunden: Vec<String> = kopf
            .iter()
            .take(8)
            .map(|h| match h.trim_start_matches('\u{feff}').trim() {
                h if h.contains('@') => maskieren(h).chars().take(1).chain(['…']).collect(),
                h => h.chars().take(40).collect(),
            })
            .collect();
        return Err(format!(
            "{datei}: Spalte „Email Address“ fehlt. Erste Zeile enthält: {}. Erwartet wird die \
             unveränderte CSV-Datei aus dem Mailchimp-Export (Trennzeichen Komma).",
            gefunden.join(", ")
        ));
    };
    // Abgemeldete im Feld der Angemeldeten würden wieder angeschrieben.
    if art == Art::Angemeldet
        && let Some(s) = ["UNSUB_TIME", "CLEAN_TIME"]
            .into_iter()
            .find(|s| spalte(s).is_some())
    {
        return Err(format!(
            "{datei}: hat die Spalte {s}, enthält also keine angemeldeten Kontakte"
        ));
    }
    let inaktiv_name = match art {
        Art::Angemeldet => None,
        Art::Abgemeldet => Some("UNSUB_TIME"),
        Art::Bereinigt => Some("CLEAN_TIME"),
    };
    let zeiten = [
        ("OPTIN_TIME", spalte("OPTIN_TIME")),
        ("CONFIRM_TIME", spalte("CONFIRM_TIME")),
        (inaktiv_name.unwrap_or(""), inaktiv_name.and_then(spalte)),
    ];
    let ips = [
        ("OPTIN_IP", spalte("OPTIN_IP")),
        ("CONFIRM_IP", spalte("CONFIRM_IP")),
    ];
    let mut g = Gelesen {
        art,
        datei: datei.to_string(),
        gelesen: 0,
        zeilen: vec![],
        uebersprungen: vec![],
        leer_gelassen: vec![],
    };
    // Zeilennummer aus dem Byte-Versatz (dessen Zeilenzählung stimmt bei CRLF nicht).
    let zeile_bei = |p: Option<&csv::Position>| {
        let mut b = p.map_or(0, |p| p.byte() as usize).min(daten.len());
        // Bei CRLF zeigt der Versatz noch auf den Zeilenumbruch davor.
        while b < daten.len() && matches!(daten[b], b'\r' | b'\n') {
            b += 1;
        }
        daten[..b].iter().filter(|&&c| c == b'\n').count() as u64 + 1
    };
    for rec in r.records() {
        let rec = rec.map_err(|e| {
            let zeile = zeile_bei(e.position());
            format!("{datei}: Zeile {zeile}: Datei nicht lesbar ({e})")
        })?;
        let zeile = zeile_bei(rec.position());
        g.gelesen += 1;
        let feld = |i: Option<usize>| i.and_then(|i| rec.get(i)).map(str::trim).unwrap_or("");
        let email = feld(Some(email_i));
        let hinweis = |grund: String| Hinweis {
            datei: datei.to_string(),
            zeile,
            adresse: maskieren(email),
            grund,
        };
        // Gespeichert wird die Normalform (Domain nach IDNA), wie bei der Anmeldung über die Seite.
        let Some(email_n) = crate::web::normalize_email(email) else {
            let grund = if email.is_empty() {
                "leere Adresse"
            } else {
                "ungültige Adresse"
            };
            g.uebersprungen.push(hinweis(grund.into()));
            continue;
        };
        let mut t = [None; 3];
        for (k, (name, i)) in zeiten.iter().enumerate() {
            let v = feld(*i);
            if v.is_empty() {
                continue;
            }
            t[k] = zeit(v, tz);
            if t[k].is_none() {
                g.leer_gelassen
                    .push(hinweis(format!("{name} nicht lesbar")));
            }
        }
        let mut ip = [None, None];
        for (k, (name, i)) in ips.iter().enumerate() {
            let v = feld(*i);
            if v.is_empty() {
                continue;
            }
            match v.parse::<std::net::IpAddr>() {
                Ok(a) => ip[k] = Some(a.to_string()),
                Err(_) => g
                    .leer_gelassen
                    .push(hinweis(format!("{name} nicht lesbar"))),
            }
        }
        let [optin_ip, confirm_ip] = ip;
        g.zeilen.push(Zeile {
            art,
            datei: datei.to_string(),
            zeile,
            email: email_n,
            optin_at: t[0],
            optin_ip,
            confirm_at: t[1],
            confirm_ip,
            inaktiv_at: t[2],
        });
    }
    Ok(g)
}

/// Liest „YYYY-MM-DD HH:MM:SS“ in der Zeitzone `tz` und liefert UTC.
fn zeit(v: &str, tz: Tz) -> Option<NaiveDateTime> {
    let lokal = NaiveDateTime::parse_from_str(v, "%Y-%m-%d %H:%M:%S").ok()?;
    let t = lokal.and_local_timezone(tz).earliest()?;
    Some(t.naive_utc())
}

/// Kürzt eine Adresse für den Bericht: erstes Zeichen, „…“, Domain.
pub fn maskieren(email: &str) -> String {
    let Some(erstes) = email.chars().next() else {
        return "(leer)".into();
    };
    match email.rfind('@') {
        Some(at) => format!("{erstes}…{}", &email[at..]),
        None => format!("{erstes}…"),
    }
}

/// Führt doppelte Adressen zusammen (ohne Groß-/Kleinschreibung): inaktiv gewinnt (bereinigt vor
/// abgemeldet vor angemeldet), bei gleichem Status der früheste Anmeldezeitpunkt. Liefert die
/// eindeutigen Zeilen in Reihenfolge ihres ersten Auftretens und die Zahl der zusammengeführten.
pub fn zusammenfuehren(zeilen: Vec<Zeile>) -> (Vec<Zeile>, u64) {
    let n = zeilen.len() as u64;
    let mut reihe: Vec<Zeile> = vec![];
    let mut index: std::collections::HashMap<String, usize> = Default::default();
    for z in zeilen {
        let key = crate::store::norm_key(&z.email);
        match index.get(&key) {
            None => {
                index.insert(key, reihe.len());
                reihe.push(z);
            }
            Some(&i) => {
                if vorrang(&z) > vorrang(&reihe[i]) {
                    reihe[i] = z;
                }
            }
        }
    }
    let d = n - reihe.len() as u64;
    (reihe, d)
}

/// Rangfolge beim Zusammenführen: inaktiver Status zuerst, dann frühere Anmeldung (ohne Zeit zuletzt).
fn vorrang(z: &Zeile) -> (Art, std::cmp::Reverse<NaiveDateTime>) {
    (
        z.art,
        std::cmp::Reverse(z.optin_at.unwrap_or(NaiveDateTime::MAX)),
    )
}

/// Einstellungen eines Imports.
#[derive(Debug, Clone)]
pub struct Optionen {
    /// Wird als Version des Einwilligungstexts gespeichert.
    pub einwilligung_version: String,
    /// Angemeldete ohne Bestätigungszeit nicht übernehmen.
    pub ohne_bestaetigung_ueberspringen: bool,
    /// Ohne: Trockenlauf, nichts wird gespeichert.
    pub ausfuehren: bool,
    /// Für welche Newsletter die Person importieren darf: Personen außerhalb bleiben unberührt.
    pub umfang: crate::rechte::Umfang,
    /// Der gewählte Newsletter: nur Personen mit Abo darin werden angefasst, neue Adressen bekommen ihr Abo dort.
    /// `None` (Kommandozeile): der ganze Kunde.
    pub ziel: Option<u64>,
}

/// Gelesene Zeilen einer Datei.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DateiZahl {
    pub art: &'static str,
    pub datei: String,
    pub zeilen: u64,
}

/// Bericht eines Imports; Trockenlauf und echter Lauf liefern dieselben Zahlen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct Bericht {
    pub gespeichert: bool,
    pub dateien: Vec<DateiZahl>,
    /// Neu angelegt je Status (subscribed, unsubscribed, cleaned).
    pub neu: BTreeMap<String, u64>,
    /// Geändert je Art der Änderung, z. B. `pending -> subscribed`.
    pub geaendert: BTreeMap<String, u64>,
    pub unveraendert: u64,
    pub doppelte: u64,
    pub ohne_bestaetigungszeit: u64,
    /// In Mailchimp abgemeldet/bereinigt, danach hier neu bestätigt: bleibt aktiv (zählt auch als unverändert).
    pub aktiv_geblieben: u64,
    pub uebersprungen: Vec<Hinweis>,
    pub leer_gelassen: Vec<Hinweis>,
    /// Dateien aus dem ZIP, die nicht übernommen wurden, mit Grund.
    pub ausgelassen: Vec<String>,
    /// Adressen, die schon zu einem Newsletter außerhalb der Rechte der Person gehören: nicht angefasst.
    pub fremd: u64,
}

impl Bericht {
    /// Bericht als deutscher Text.
    pub fn text(&self) -> String {
        use std::fmt::Write;
        let status = |s: &str| {
            match s {
                "pending" => "wartend",
                "subscribed" => "angemeldet",
                "unsubscribed" => "abgemeldet",
                "cleaned" => "bereinigt",
                "ohne" => "kein newsletter",
                x => x,
            }
            .to_string()
        };
        let mut t = String::new();
        let lauf = if self.gespeichert {
            "gespeichert"
        } else {
            "Trockenlauf – nichts gespeichert"
        };
        let _ = writeln!(t, "Import aus Mailchimp ({lauf})\n");
        let _ = writeln!(t, "Gelesene Zeilen:");
        for d in &self.dateien {
            let _ = writeln!(t, "  {} ({}): {}", d.art, d.datei, d.zeilen);
        }
        let neu: u64 = self.neu.values().sum();
        let _ = writeln!(t, "Neu angelegt: {neu}");
        for k in [STATUS_SUBSCRIBED, STATUS_UNSUBSCRIBED, STATUS_CLEANED] {
            let v = self.neu.get(k).copied().unwrap_or(0);
            let _ = writeln!(t, "  {}: {v}", status(k));
        }
        let geaendert: u64 = self.geaendert.values().sum();
        let _ = writeln!(t, "Geändert: {geaendert}");
        for (k, v) in &self.geaendert {
            let (von, nach) = k.split_once(" -> ").unwrap_or((k, ""));
            let _ = writeln!(t, "  {} → {}: {v}", status(von), status(nach));
        }
        let _ = writeln!(t, "Unverändert: {}", self.unveraendert);
        if self.fremd > 0 {
            let _ = writeln!(
                t,
                "Nicht angefasst (gehören zu einem Newsletter, für den dir das Recht fehlt): {}",
                self.fremd
            );
        }
        let _ = writeln!(t, "Zusammengeführte Doppelte: {}", self.doppelte);
        let _ = writeln!(
            t,
            "Angemeldet ohne Bestätigungszeit: {}",
            self.ohne_bestaetigungszeit
        );
        let _ = writeln!(
            t,
            "Nach Abmeldung hier neu angemeldet, deshalb aktiv geblieben: {}",
            self.aktiv_geblieben
        );
        let liste = |t: &mut String, titel: &str, l: &[Hinweis]| {
            let _ = writeln!(t, "{titel}: {}", l.len());
            for h in l {
                let _ = writeln!(
                    t,
                    "  {} Zeile {}: {} – {}",
                    h.datei, h.zeile, h.adresse, h.grund
                );
            }
        };
        if !self.ausgelassen.is_empty() {
            let _ = writeln!(
                t,
                "Nicht übernommen (Dateien im ZIP): {}",
                self.ausgelassen.len()
            );
            for d in &self.ausgelassen {
                let _ = writeln!(t, "  {d}");
            }
        }
        liste(&mut t, "Übersprungene Zeilen", &self.uebersprungen);
        liste(&mut t, "Angaben leer gelassen", &self.leer_gelassen);
        if self.gespeichert {
            let _ = writeln!(t, "\nGespeichert.");
        } else {
            let _ = writeln!(t, "\nTrockenlauf – nichts gespeichert.");
        }
        t
    }
}

/// Stand eines Kontakts in der Datenbank, soweit für den Abgleich nötig.
#[derive(sqlx::FromRow)]
struct Bestand {
    id: u64,
    status: String,
    confirmed_at: Option<NaiveDateTime>,
}

/// Gleicht die gelesenen Dateien in EINER Transaktion mit der Datenbank ab. Ohne
/// `ausfuehren` wird nichts geschrieben. Verschickt keine Mails.
pub async fn importieren(
    store: &Store,
    dateien: Vec<Gelesen>,
    opt: &Optionen,
    now: DateTime<Utc>,
) -> Result<Bericht, StoreError> {
    let mut b = Bericht {
        gespeichert: opt.ausfuehren,
        ..Default::default()
    };
    for s in [STATUS_SUBSCRIBED, STATUS_UNSUBSCRIBED, STATUS_CLEANED] {
        b.neu.insert(s.into(), 0);
    }
    let mut alle = vec![];
    for d in dateien {
        b.dateien.push(DateiZahl {
            art: d.art.name(),
            datei: d.datei,
            zeilen: d.gelesen,
        });
        b.uebersprungen.extend(d.uebersprungen);
        b.leer_gelassen.extend(d.leer_gelassen);
        alle.extend(d.zeilen);
    }
    let (zeilen, doppelte) = zusammenfuehren(alle);
    b.doppelte = doppelte;
    let now = crate::store::millis(now);
    let mut tx = store.pool().begin().await?;
    let umfang = match opt.ziel {
        Some(n) if crate::newsletter::hat_mehrere(&mut tx, store.mandant()).await? => opt
            .umfang
            .schnitt(&crate::rechte::Umfang::Auswahl([n].into())),
        _ => opt.umfang.clone(),
    };
    for z in zeilen {
        if z.art == Art::Angemeldet && z.confirm_at.is_none() {
            b.ohne_bestaetigungszeit += 1;
            if opt.ohne_bestaetigung_ueberspringen {
                b.uebersprungen.push(Hinweis {
                    datei: z.datei.clone(),
                    zeile: z.zeile,
                    adresse: maskieren(&z.email),
                    grund: "ohne Bestätigungszeit".into(),
                });
                continue;
            }
        }
        // nl-frei: Aufrufer hat den Ziel-Newsletter geprüft (`ziel_pruefen`, `newsletter_waehlen`), Fremde zählen als „fremd“
        let bestand: Option<Bestand> = sqlx::query_as(
            "SELECT id, status, confirmed_at FROM contacts WHERE mandant_id = ? AND email_norm = ? FOR UPDATE",
        )
        .bind(store.mandant())
        .bind(crate::store::norm_key(&z.email))
        .fetch_optional(&mut *tx)
        .await?;
        let ziel = z.art.status();
        if let Some(c) = &bestand
            && umfang != crate::rechte::Umfang::Alle
        {
            let q = format!(
                "SELECT COUNT(*) FROM contacts c WHERE c.id = ? AND {}",
                umfang.kontakte("c")
            );
            let da: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(q))
                .bind(c.id)
                .fetch_one(&mut *tx)
                .await?;
            if da == 0 {
                b.fremd += 1;
                continue;
            }
        }
        let Some(c) = bestand else {
            *b.neu.entry(ziel.into()).or_default() += 1;
            if opt.ausfuehren {
                // nl-frei: Aufrufer hat den Ziel-Newsletter geprüft (`ziel_pruefen`, `newsletter_waehlen`), Fremde zählen als „fremd“
                sqlx::query(
                    "INSERT INTO contacts (mandant_id, email, status, source, consent_text_version, signup_at, signup_ip, \
                     confirmed_at, confirm_ip, unsubscribed_at, unsubscribe_token, created_at) \
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(store.mandant())
                .bind(&z.email)
                .bind(ziel)
                .bind(SOURCE)
                .bind(&opt.einwilligung_version)
                .bind(z.optin_at)
                .bind(&z.optin_ip)
                .bind(z.confirm_at)
                .bind(&z.confirm_ip)
                .bind(z.inaktiv_at)
                .bind(crate::links::new_token())
                .bind(now)
                .execute(&mut *tx)
                .await?;
                if let Some(n) = opt.ziel {
                    let id: u64 = sqlx::query_scalar("SELECT LAST_INSERT_ID()")
                        .fetch_one(&mut *tx)
                        .await?;
                    crate::newsletter::abo_anlegen(&mut tx, id, n).await?;
                }
            }
            continue;
        };
        let inaktiv = |s: &str| s == STATUS_UNSUBSCRIBED || s == STATUS_CLEANED;
        let aenderung = if inaktiv(&c.status) {
            // Ein inaktiver Kontakt wird nie aktiv; abgemeldet kann noch bereinigt werden.
            (c.status == STATUS_UNSUBSCRIBED && ziel == STATUS_CLEANED).then_some(ziel)
        } else if inaktiv(ziel) {
            match (c.confirmed_at, z.inaktiv_at) {
                (Some(best), Some(weg)) if best > weg => {
                    b.aktiv_geblieben += 1;
                    None
                }
                _ => Some(ziel),
            }
        } else if c.status == crate::store::STATUS_PENDING || c.status == crate::store::STATUS_OHNE
        {
            Some(ziel)
        } else {
            None
        };
        let Some(nach) = aenderung else {
            b.unveraendert += 1;
            continue;
        };
        *b.geaendert
            .entry(format!("{} -> {nach}", c.status))
            .or_default() += 1;
        if !opt.ausfuehren {
            continue;
        }
        if nach == STATUS_SUBSCRIBED {
            // Wartend → angemeldet: die Einwilligung stammt aus Mailchimp, also auch der Nachweis.
            // nl-frei: Aufrufer hat den Ziel-Newsletter geprüft (`ziel_pruefen`, `newsletter_waehlen`), Fremde zählen als „fremd“
            sqlx::query(
                "UPDATE contacts SET status = 'subscribed', ohne_bestaetigung = 0, source = ?, consent_text_version = ?, signup_at = ?, \
                 signup_ip = ?, confirmed_at = ?, confirm_ip = ?, unsubscribed_at = NULL, confirm_token = NULL, \
                 confirm_expires_at = NULL, request_source = NULL, request_consent_version = NULL, \
                 request_at = NULL, request_ip = NULL, request_email = NULL, unsubscribe_token = COALESCE(unsubscribe_token, ?) \
                 WHERE id = ?",
            )
            .bind(SOURCE)
            .bind(&opt.einwilligung_version)
            .bind(z.optin_at)
            .bind(&z.optin_ip)
            .bind(z.confirm_at)
            .bind(&z.confirm_ip)
            .bind(crate::links::new_token())
            .bind(c.id)
            .execute(&mut *tx)
            .await?;
        } else {
            // nl-frei: Aufrufer hat den Ziel-Newsletter geprüft (`ziel_pruefen`, `newsletter_waehlen`), Fremde zählen als „fremd“
            sqlx::query(
                "UPDATE contacts SET status = ?, unsubscribed_at = COALESCE(unsubscribed_at, ?), \
                 confirm_token = NULL, confirm_expires_at = NULL, request_email = NULL, \
                 unsubscribe_token = COALESCE(unsubscribe_token, ?) WHERE id = ?",
            )
            .bind(nach)
            .bind(z.inaktiv_at.unwrap_or(now))
            .bind(crate::links::new_token())
            .bind(c.id)
            .execute(&mut *tx)
            .await?;
        }
    }
    if opt.ausfuehren {
        crate::newsletter::kunde_abgleichen(&mut tx, store.mandant()).await?;
        tx.commit().await?;
    } else {
        tx.rollback().await?;
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(s: &str) -> Option<NaiveDateTime> {
        Some(NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap())
    }

    const KOPF: &str = "Email Address,First Name,MEMBER_RATING,OPTIN_TIME,OPTIN_IP,CONFIRM_TIME,CONFIRM_IP,\
LATITUDE,LONGITUDE,GMTOFF,DSTOFF,TIMEZONE,CC,REGION,LAST_CHANGED,LEID,EUID,NOTES,TAGS";

    #[test]
    fn bom_crlf_und_anfuehrungszeichen() {
        let csv = format!(
            "\u{feff}{KOPF}\r\n\
             \" Anna@Example.test \",\"Müller, Anna\",2,2024-01-02 03:04:05,192.0.2.1,2024-01-02 03:10:00,192.0.2.2,,,,,,,,,1,a,\"Zeile 1\r\nZeile 2, mit Komma\",\r\n\
             bert@example.test,Bert,1,,,,,,,,,,,,,2,b,,\"tag1,tag2\"\r\n"
        );
        let g = lesen(Art::Angemeldet, "a.csv", csv.as_bytes(), Tz::UTC).unwrap();
        assert_eq!(g.gelesen, 2);
        assert!(
            g.uebersprungen.is_empty() && g.leer_gelassen.is_empty(),
            "{g:?}"
        );
        let a = &g.zeilen[0];
        assert_eq!(a.email, "Anna@example.test", "Domain in Normalform");
        assert_eq!(a.zeile, 2);
        assert_eq!(a.optin_at, ts("2024-01-02 03:04:05"));
        assert_eq!(a.optin_ip.as_deref(), Some("192.0.2.1"));
        assert_eq!(a.confirm_at, ts("2024-01-02 03:10:00"));
        assert_eq!(a.confirm_ip.as_deref(), Some("192.0.2.2"));
        assert_eq!(a.inaktiv_at, None);
        let b = &g.zeilen[1];
        assert_eq!(b.email, "bert@example.test");
        assert_eq!(b.zeile, 4, "Zeilenumbruch im Feld zählt mit");
        assert_eq!(
            (b.optin_at, b.confirm_at, b.optin_ip.clone()),
            (None, None, None)
        );
    }

    #[test]
    fn spalten_ohne_gross_klein_fehlende_und_unbekannte() {
        let csv =
            "lieblingsfarbe,EMAIL ADDRESS,unsub_time\nblau,c@example.test,2024-05-06 07:08:09\n";
        let g = lesen(Art::Abgemeldet, "u.csv", csv.as_bytes(), Tz::UTC).unwrap();
        assert_eq!(g.zeilen.len(), 1);
        assert_eq!(g.zeilen[0].email, "c@example.test");
        assert_eq!(g.zeilen[0].inaktiv_at, ts("2024-05-06 07:08:09"));
        assert_eq!(g.zeilen[0].optin_at, None);
        let csv = "Email Address,CLEAN_TIME\nd@example.test,2024-05-06 07:08:09\n";
        let g = lesen(Art::Bereinigt, "c.csv", csv.as_bytes(), Tz::UTC).unwrap();
        assert_eq!(g.zeilen[0].inaktiv_at, ts("2024-05-06 07:08:09"));
        // CLEAN_TIME gilt nicht für die Abgemeldeten-Datei
        let g = lesen(Art::Abgemeldet, "u.csv", csv.as_bytes(), Tz::UTC).unwrap();
        assert_eq!(g.zeilen[0].inaktiv_at, None);
    }

    #[test]
    fn pflichtspalte_fehlt() {
        let e = lesen(Art::Angemeldet, "x.csv", b"First Name\nAnna\n", Tz::UTC).unwrap_err();
        assert!(e.contains("x.csv") && e.contains("Email Address"), "{e}");
    }

    #[test]
    fn kaputte_datei_bricht_mit_zeilennummer_ab() {
        let csv = "Email Address,First Name\na@example.test,A\nb@example.test,B,zuviel\n";
        let e = lesen(Art::Angemeldet, "k.csv", csv.as_bytes(), Tz::UTC).unwrap_err();
        assert!(e.contains("k.csv") && e.contains("Zeile 3"), "{e}");
    }

    #[test]
    fn zeitzone() {
        let csv = "Email Address,OPTIN_TIME,CONFIRM_TIME\n\
                   a@example.test,2024-07-01 12:00:00,2024-01-15 12:00:00\n";
        let tz: Tz = "Europe/Berlin".parse().unwrap();
        let g = lesen(Art::Angemeldet, "a.csv", csv.as_bytes(), tz).unwrap();
        assert_eq!(
            g.zeilen[0].optin_at,
            ts("2024-07-01 10:00:00"),
            "Sommerzeit"
        );
        assert_eq!(
            g.zeilen[0].confirm_at,
            ts("2024-01-15 11:00:00"),
            "Winterzeit"
        );
        let g = lesen(Art::Angemeldet, "a.csv", csv.as_bytes(), Tz::UTC).unwrap();
        assert_eq!(g.zeilen[0].optin_at, ts("2024-07-01 12:00:00"));
    }

    #[test]
    fn ungueltige_adressen_und_unlesbare_angaben() {
        let csv = "Email Address,OPTIN_TIME,OPTIN_IP\n\
                   kaputt-ohne-at,,\n\
                   ,,\n\
                   gut@example.test,gestern,keine-ip\n";
        let g = lesen(Art::Angemeldet, "a.csv", csv.as_bytes(), Tz::UTC).unwrap();
        assert_eq!(g.gelesen, 3);
        assert_eq!(g.zeilen.len(), 1);
        assert_eq!(g.zeilen[0].optin_at, None);
        assert_eq!(g.zeilen[0].optin_ip, None);
        let u: Vec<_> = g
            .uebersprungen
            .iter()
            .map(|h| (h.zeile, h.adresse.as_str()))
            .collect();
        assert_eq!(u, vec![(2, "k…"), (3, "(leer)")]);
        assert!(
            g.uebersprungen
                .iter()
                .all(|h| h.datei == "a.csv" && !h.grund.is_empty())
        );
        let l: Vec<_> = g
            .leer_gelassen
            .iter()
            .map(|h| (h.zeile, h.adresse.as_str()))
            .collect();
        assert_eq!(l, vec![(4, "g…@example.test"), (4, "g…@example.test")]);
        assert!(
            g.leer_gelassen[0].grund.contains("OPTIN_TIME"),
            "{:?}",
            g.leer_gelassen
        );
        assert!(
            g.leer_gelassen[1].grund.contains("OPTIN_IP"),
            "{:?}",
            g.leer_gelassen
        );
    }

    #[test]
    fn adresse_maskieren() {
        assert_eq!(maskieren("anna@example.test"), "a…@example.test");
        assert_eq!(maskieren("ohne-at"), "o…");
        assert_eq!(maskieren(""), "(leer)");
        assert_eq!(maskieren("ü@example.test"), "ü…@example.test");
    }

    fn z(art: Art, email: &str, optin: Option<&str>) -> Zeile {
        Zeile {
            art,
            datei: art.name().into(),
            zeile: 2,
            email: email.into(),
            optin_at: optin.and_then(ts),
            optin_ip: None,
            confirm_at: None,
            confirm_ip: None,
            inaktiv_at: None,
        }
    }

    #[test]
    fn zusammenfuehren_inaktiv_gewinnt() {
        let (u, d) = zusammenfuehren(vec![
            z(
                Art::Angemeldet,
                "a@example.test",
                Some("2020-01-01 00:00:00"),
            ),
            z(Art::Bereinigt, "A@Example.test", None),
            z(Art::Abgemeldet, "a@example.TEST", None),
            z(Art::Angemeldet, "b@example.test", None),
            z(Art::Abgemeldet, "c@example.test", None),
            z(Art::Angemeldet, "C@example.test", None),
        ]);
        assert_eq!(d, 3);
        let r: Vec<_> = u.iter().map(|z| (z.email.as_str(), z.art)).collect();
        assert_eq!(
            r,
            vec![
                ("A@Example.test", Art::Bereinigt),
                ("b@example.test", Art::Angemeldet),
                ("c@example.test", Art::Abgemeldet),
            ]
        );
    }

    #[test]
    fn zusammenfuehren_gleicher_status_frueheste_anmeldung() {
        let (u, d) = zusammenfuehren(vec![
            z(
                Art::Angemeldet,
                "a@example.test",
                Some("2022-01-01 00:00:00"),
            ),
            z(Art::Angemeldet, "A@example.test", None),
            z(
                Art::Angemeldet,
                "a@EXAMPLE.test",
                Some("2021-01-01 00:00:00"),
            ),
            z(
                Art::Angemeldet,
                "a@example.test",
                Some("2023-01-01 00:00:00"),
            ),
        ]);
        assert_eq!(d, 3);
        assert_eq!(u.len(), 1);
        assert_eq!(u[0].email, "a@EXAMPLE.test");
        assert_eq!(u[0].optin_at, ts("2021-01-01 00:00:00"));
    }
}
