//! Import of the CSV export from Mailchimp (Audience → Export): subscribed, unsubscribed and cleaned contacts with
//! proof of consent. The import never sends mails.

use crate::domain_check::{DomainCheck, Verdict};
use crate::store::{STATUS_CLEANED, STATUS_SUBSCRIBED, STATUS_UNSUBSCRIBED, Store, StoreError};
use chrono::{DateTime, NaiveDateTime, Utc};
use chrono_tz::Tz;
use futures_util::StreamExt;

/// Time zone of the export's timestamps when the caller names none (command line, assistant, admin UI).
pub const DEFAULT_TIMEZONE: Tz = crate::german_time::ZONE;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Cursor, Read};
use zip::{CompressionMethod, ZipArchive};

/// Origin of imported contacts.
pub const SOURCE: &str = "mailchimp-import";
/// Origin of a tag assignment made by the import.
pub const ORIGIN: &str = "import";
/// Shown with every report (CLI and assistant) and, with the same words, in the import page.
const NO_MAIL_NOTICE: &str = "Beim Import werden keine Mails verschickt. Schon freigegebene Newsletter gehen \
                              nicht an die neuen Kontakte.";

/// Which of the three export files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Art {
    Angemeldet,
    Abgemeldet,
    Bereinigt,
}

impl Art {
    /// Target status of the contacts in this file.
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

/// A valid line of the export; times in UTC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zeile {
    pub art: Art,
    pub datei: String,
    /// Line number in the file (header = 1).
    pub zeile: u64,
    /// Address without surrounding spaces.
    pub email: String,
    pub optin_at: Option<NaiveDateTime>,
    pub optin_ip: Option<String>,
    pub confirm_at: Option<NaiveDateTime>,
    pub confirm_ip: Option<String>,
    /// UNSUB_TIME or CLEAN_TIME.
    pub inaktiv_at: Option<NaiveDateTime>,
    /// Names from the TAGS cell.
    pub tags: Vec<String>,
}

/// A line that was skipped or where a detail stays empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hinweis {
    pub datei: String,
    pub zeile: u64,
    /// Shortened address, e.g. `a…@example.test`.
    pub adresse: String,
    pub grund: String,
}

/// Result of reading a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gelesen {
    pub art: Art,
    pub datei: String,
    /// Data lines read (without header).
    pub gelesen: u64,
    pub zeilen: Vec<Zeile>,
    pub uebersprungen: Vec<Hinweis>,
    pub leer_gelassen: Vec<Hinweis>,
    /// Header names of the columns that are not taken over.
    pub ignored_columns: Vec<String>,
}

/// The content of an export ZIP.
#[derive(Debug)]
pub struct Export {
    pub dateien: Vec<Gelesen>,
    /// Files in the ZIP that are not taken over, with the reason.
    pub ausgelassen: Vec<String>,
}

/// Maximum total size of the CSV entries read from one ZIP.
const MAX_UNPACKED_BYTES: u64 = 50 * 1024 * 1024;

/// Most rows one import takes, over all its files.
const MAX_ROWS: u64 = 400_000;

fn too_many_rows(file: &str) -> String {
    format!(
        "{file}: die Datei hat zu viele Zeilen. Ein Import nimmt höchstens 400.000 Zeilen; bitte in kleinere \
         Dateien aufteilen"
    )
}

/// The row limit for several files together; `name` is what the person picked last.
pub fn check_row_total(name: &str, files: &[Gelesen]) -> Result<(), String> {
    if files.iter().map(|f| f.gelesen).sum::<u64>() > MAX_ROWS {
        return Err(too_many_rows(name));
    }
    Ok(())
}

/// Reads the ZIP from Mailchimp („Export audience“) without unpacking. The file name says which contacts it holds
/// (`subscribed_email_audience_export_….csv` etc.); a CSV with another name aborts, so that nothing goes missing
/// unnoticed.
pub fn zip_lesen(name: &str, daten: &[u8], tz: Tz) -> Result<Export, String> {
    let mut e = Export {
        dateien: vec![],
        ausgelassen: vec![],
    };
    const NO_ZIP: &str =
        "kein ZIP oder unvollständig (notfalls entpacken und die CSV-Dateien einzeln angeben)";
    let broken = |_| format!("{name}: {NO_ZIP}");
    let mut archive = ZipArchive::new(Cursor::new(daten)).map_err(broken)?;
    // A password anywhere rejects the whole archive before anything is read.
    let mut paths = vec![];
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).map_err(broken)?;
        if entry.encrypted() {
            return Err(format!("{name}: mit Kennwort geschützt"));
        }
        // Not `name()`: it reads names without the UTF-8 flag (macOS) as CP437.
        paths.push(String::from_utf8_lossy(entry.name_raw()).into_owned());
    }
    // The size limit applies to the whole archive, not to each entry alone.
    let mut budget = MAX_UNPACKED_BYTES;
    for (i, path) in paths.iter().enumerate() {
        let pfad = path.to_lowercase();
        let datei = pfad.rsplit('/').next().unwrap_or("");
        // Folders, macOS clutter and everything that is not a CSV.
        if !datei.ends_with(".csv") || datei.starts_with("._") || pfad.starts_with("__macosx/") {
            continue;
        }
        let anzeige: String = path.chars().filter(|c| !c.is_control()).collect();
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
        let content =
            unpack(&mut archive, i, budget).map_err(|f| format!("{name}: {anzeige}: {f}"))?;
        budget = budget.checked_sub(content.len() as u64).ok_or_else(|| {
            if budget == MAX_UNPACKED_BYTES {
                return format!("{name}: {anzeige}: größer als 50 MB");
            }
            format!(
                "{name}: die Dateien im ZIP sind entpackt zusammen größer als 50 MB; bitte einzeln und in \
                 kleineren Teilen importieren"
            )
        })?;
        e.dateien.push(lesen(art, &anzeige, &content, tz)?);
        check_row_total(name, &e.dateien)?;
    }
    if e.dateien.is_empty() {
        return Err(format!(
            "{name}: keine Datei mit angemeldeten, abgemeldeten oder bereinigten Kontakten"
        ));
    }
    Ok(e)
}

fn unpack(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    index: usize,
    budget: u64,
) -> Result<Vec<u8>, String> {
    let damaged = |e: &dyn std::fmt::Display| format!("beschädigt ({e})");
    let method = archive
        .by_index_raw(index)
        .map_err(|e| damaged(&e))?
        .compression();
    if !matches!(
        method,
        CompressionMethod::Stored | CompressionMethod::Deflated
    ) {
        #[allow(deprecated)] // the only way to the number the message has always named
        let number = method.to_u16();
        return Err(format!("Packverfahren {number} nicht unterstützt"));
    }
    let mut content = vec![];
    archive
        .by_index(index)
        .map_err(|e| damaged(&e))?
        .take(budget + 1)
        .read_to_end(&mut content)
        .map_err(|e| match e.to_string().as_str() {
            // The `zip` crate checks the CRC at the end of the entry; pinned by a test.
            "Invalid checksum" => "beschädigt (Prüfsumme falsch)".to_string(),
            _ => damaged(&e),
        })?;
    Ok(content)
}

/// Reads an export file. Columns are found by their name (case-insensitive); only „Email Address“ is required. An error
/// in the CSV structure aborts.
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
        // Show the names found; without a header line this would be an address, which is not shown.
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
    // Unsubscribed ones in the field of the subscribed would be mailed again.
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
    let tags_i = spalte("TAGS");
    let used: Vec<usize> = [Some(email_i), tags_i]
        .into_iter()
        .chain(zeiten.iter().map(|(_, i)| *i))
        .chain(ips.iter().map(|(_, i)| *i))
        .flatten()
        .collect();
    let mut g = Gelesen {
        ignored_columns: kopf
            .iter()
            .enumerate()
            .filter(|(i, _)| !used.contains(i))
            .map(|(_, h)| h.trim_start_matches('\u{feff}').trim())
            .filter(|h| !h.is_empty())
            .map(|h| h.chars().filter(|c| !c.is_control()).take(40).collect())
            .collect(),
        art,
        datei: datei.to_string(),
        gelesen: 0,
        zeilen: vec![],
        uebersprungen: vec![],
        leer_gelassen: vec![],
    };
    // Line number from the byte offset (its line count is wrong with CRLF).
    // Positions only move forward, so line breaks are counted once, not from the start for every record.
    let (mut counted, mut line_breaks) = (0, 0u64);
    let mut zeile_bei = |p: Option<&csv::Position>| {
        let mut b = p.map_or(0, |p| p.byte() as usize).min(daten.len());
        // With CRLF the offset still points at the line break before.
        while b < daten.len() && matches!(daten[b], b'\r' | b'\n') {
            b += 1;
        }
        let b = b.max(counted);
        line_breaks += daten[counted..b].iter().filter(|&&c| c == b'\n').count() as u64;
        counted = b;
        line_breaks + 1
    };
    for rec in r.records() {
        let rec = rec.map_err(|e| {
            let zeile = zeile_bei(e.position());
            format!("{datei}: Zeile {zeile}: Datei nicht lesbar ({e})")
        })?;
        let zeile = zeile_bei(rec.position());
        g.gelesen += 1;
        if g.gelesen > MAX_ROWS {
            return Err(too_many_rows(datei));
        }
        let feld = |i: Option<usize>| i.and_then(|i| rec.get(i)).map(str::trim).unwrap_or("");
        let email = feld(Some(email_i));
        let hinweis = |grund: String| Hinweis {
            datei: datei.to_string(),
            zeile,
            adresse: maskieren(email),
            grund,
        };
        // The normal form is stored (domain per IDNA), as with signup via the page.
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
        let (tags, bad): (Vec<String>, Vec<String>) = split_tags(feld(tags_i))
            .into_iter()
            .partition(|t| crate::tags::eingabe(t).is_ok());
        if !bad.is_empty() {
            g.leer_gelassen.push(hinweis(
                "Tag nicht übernommen (über 100 Zeichen oder mit Steuerzeichen)".into(),
            ));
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
            tags,
        });
    }
    Ok(g)
}

/// The TAGS cell is itself a CSV line: `"A","B, with comma"`; plain `A,B` works too.
fn split_tags(cell: &str) -> Vec<String> {
    let mut r = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(cell.as_bytes());
    r.records()
        .filter_map(Result::ok)
        .flat_map(|rec| rec.iter().map(str::to_string).collect::<Vec<_>>())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Reads „YYYY-MM-DD HH:MM:SS“ in the time zone `tz` and returns UTC.
fn zeit(v: &str, tz: Tz) -> Option<NaiveDateTime> {
    let lokal = NaiveDateTime::parse_from_str(v, "%Y-%m-%d %H:%M:%S").ok()?;
    let t = lokal.and_local_timezone(tz).earliest()?;
    Some(t.naive_utc())
}

/// Shortens an address for the report: first character, „…“, domain.
pub fn maskieren(email: &str) -> String {
    let Some(erstes) = email.chars().next() else {
        return "(leer)".into();
    };
    match email.rfind('@') {
        Some(at) => format!("{erstes}…{}", &email[at..]),
        None => format!("{erstes}…"),
    }
}

/// Merges duplicate addresses (case-insensitive): inactive wins (cleaned before unsubscribed before subscribed), with
/// equal status the earliest signup time. Returns the unique lines in order of their first appearance and the number of
/// merged ones.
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
                // The winning row's proof, the tags of all rows.
                let mut z = z;
                if vorrang(&z) > vorrang(&reihe[i]) {
                    std::mem::swap(&mut z, &mut reihe[i]);
                }
                reihe[i].tags.append(&mut z.tags);
            }
        }
    }
    let d = n - reihe.len() as u64;
    (reihe, d)
}

/// Ranking when merging: inactive status first, then the earlier signup (without a time last).
fn vorrang(z: &Zeile) -> (Art, std::cmp::Reverse<NaiveDateTime>) {
    (
        z.art,
        std::cmp::Reverse(z.optin_at.unwrap_or(NaiveDateTime::MAX)),
    )
}

/// Settings of an import.
#[derive(Debug, Clone)]
pub struct Optionen {
    /// Stored as the version of the consent text.
    pub einwilligung_version: String,
    /// Do not take over subscribed ones without a confirmation time.
    pub ohne_bestaetigung_ueberspringen: bool,
    /// Without: dry run, nothing is stored.
    pub ausfuehren: bool,
    /// For which newsletters the person may import: people outside stay untouched.
    pub umfang: crate::permissions::Scope,
    /// The chosen newsletter: only people with a subscription in it are touched, new addresses get their subscription
    /// there. `None` (command line): the whole customer.
    pub ziel: Option<u64>,
    /// What the person may do with tags (they belong to the whole customer).
    pub tags: TagRights,
}

/// Setting a tag and creating one, each for all newsletters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagRights {
    pub set: bool,
    pub create: bool,
}

impl TagRights {
    /// Command line: whoever runs it on the server may do everything.
    pub const ALL: TagRights = TagRights {
        set: true,
        create: true,
    };

    /// As for tags set by hand: `kontakte.aendern` to set, `newsletter.verwalten` on top to create.
    pub fn of(z: &crate::permissions::Access) -> TagRights {
        let all = |r: &str| z.has(r) && z.scope(r) == crate::permissions::Scope::All;
        let set = all("kontakte.aendern");
        TagRights {
            set,
            create: set && all("newsletter.verwalten"),
        }
    }
}

/// One tag of the export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TagCount {
    pub name: String,
    /// People in the export carrying it.
    pub people: u64,
    /// Of those, newly set by this run.
    pub added: u64,
    /// The tag does not exist yet.
    pub created: bool,
    /// Why nobody gets it (missing rights), in German for the person.
    pub blocked: Option<String>,
}

/// One column that is taken over, with the number of people who have a value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldCount {
    pub column: String,
    pub people: u64,
}

/// Lines of a file that were read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DateiZahl {
    pub art: &'static str,
    pub datei: String,
    pub zeilen: u64,
}

/// Report of an import; dry run and real run give the same numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct Bericht {
    pub gespeichert: bool,
    pub dateien: Vec<DateiZahl>,
    /// Newly created per status (subscribed, unsubscribed, cleaned).
    pub neu: BTreeMap<String, u64>,
    /// Changed per kind of change, e.g. `pending -> subscribed`.
    pub geaendert: BTreeMap<String, u64>,
    pub unveraendert: u64,
    pub doppelte: u64,
    pub ohne_bestaetigungszeit: u64,
    /// Unsubscribed/cleaned in Mailchimp, then confirmed here again: stays active (also counts as unchanged).
    pub aktiv_geblieben: u64,
    pub uebersprungen: Vec<Hinweis>,
    pub leer_gelassen: Vec<Hinweis>,
    /// Files from the ZIP that were not taken over, with the reason.
    pub ausgelassen: Vec<String>,
    /// Addresses that already belong to a newsletter outside the person's rights: not touched.
    pub fremd: u64,
    pub tags: Vec<TagCount>,
    pub fields: Vec<FieldCount>,
    pub ignored_columns: Vec<String>,
    /// Known people whose status stays but who get tags or missing proof.
    pub supplemented: u64,
    /// Subscribed rows whose domain cannot take mail (card 103686A2). They are imported all the same.
    pub domain_doubts: Vec<Hinweis>,
    /// Domains there was no time left to ask about.
    pub domains_unchecked: u64,
}

/// Longest the check of the domains may hold up one import; what is left is counted as not checked.
const DOMAIN_CHECK_TIME: std::time::Duration = std::time::Duration::from_secs(20);
/// Half of what the check allows at once, so that signups are not kept waiting.
const DOMAINS_AT_ONCE: usize = 8;

/// The rows that would be subscribed although their domain cannot take mail, and how many domains were not asked about
/// in time. The preview shows them; nothing is left out of the import.
pub async fn domain_doubts(check: &DomainCheck, files: &[Gelesen]) -> (Vec<Hinweis>, u64) {
    if !check.is_on() {
        return (vec![], 0);
    }
    let all = files
        .iter()
        .flat_map(|f| f.zeilen.iter().cloned())
        .collect();
    let mut rows = zusammenfuehren(all).0;
    rows.retain(|z| z.art == Art::Angemeldet);
    let domain = |z: &Zeile| {
        z.email
            .rsplit_once('@')
            .map(|(_, domain)| domain.to_ascii_lowercase())
    };
    let domains: BTreeSet<String> = rows.iter().filter_map(domain).collect();
    let deadline = tokio::time::Instant::now() + DOMAIN_CHECK_TIME;
    let answers: Vec<(String, Option<Verdict>)> = futures_util::stream::iter(domains)
        .map(|domain| async move {
            let verdict = tokio::time::timeout_at(deadline, check.verdict(&domain)).await;
            (domain, verdict.ok())
        })
        .buffer_unordered(DOMAINS_AT_ONCE)
        .collect()
        .await;
    let unchecked = answers.iter().filter(|(_, v)| v.is_none()).count() as u64;
    let answers: HashMap<String, Verdict> = answers
        .into_iter()
        .filter_map(|(domain, v)| Some((domain, v?)))
        .collect();
    let doubts = rows
        .iter()
        .filter_map(|z| {
            let domain = domain(z)?;
            let shown = idna::domain_to_unicode(&domain).0;
            Some(Hinweis {
                datei: z.datei.clone(),
                zeile: z.zeile,
                adresse: format!("{}@{shown}", maskieren(&z.email).split('@').next()?),
                grund: answers.get(&domain)?.sentence(&shown)?,
            })
        })
        .collect();
    (doubts, unchecked)
}

impl Bericht {
    /// Report as German text.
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
        let _ = writeln!(t, "Import aus Mailchimp ({lauf})\n\n{NO_MAIL_NOTICE}\n");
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
        let _ = writeln!(
            t,
            "  davon ergänzt (Tags oder Nachweis): {}",
            self.supplemented
        );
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
        if !self.tags.is_empty() {
            let _ = writeln!(t, "Tags (Personen im Export, davon neu gesetzt):");
            for c in &self.tags {
                let new = if c.created { " (neu)" } else { "" };
                let blocked = c
                    .blocked
                    .as_ref()
                    .map(|b| format!(" – {b}"))
                    .unwrap_or_default();
                let _ = writeln!(t, "  {}{new}: {}, {}{blocked}", c.name, c.people, c.added);
            }
            let _ = writeln!(t, "  {TAG_NOTE}");
        }
        if !self.fields.is_empty() {
            let _ = writeln!(t, "Übernommene Angaben (Personen):");
            for f in &self.fields {
                let _ = writeln!(t, "  {}: {}", f.column, f.people);
            }
        }
        if !self.ignored_columns.is_empty() {
            let _ = writeln!(
                t,
                "Nicht übernommene Spalten: {}",
                self.ignored_columns.join(", ")
            );
        }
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
        if !self.domain_doubts.is_empty() {
            liste(
                &mut t,
                "Adresse vermutlich nicht erreichbar, trotzdem übernommen (Schreibweise prüfen)",
                &self.domain_doubts,
            );
        }
        if self.domains_unchecked > 0 {
            let _ = writeln!(
                t,
                "Domains, für deren Prüfung die Zeit nicht reichte: {}",
                self.domains_unchecked
            );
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

const TAG_NOTE: &str = "Importierte Tags zählen beim Versand: Ein Versand an einen Tag erreicht alle angemeldeten \
                        Personen mit diesem Tag.";
const NO_SET: &str = "nicht übernommen: Dafür fehlt das Recht, Adressen aller Newsletter zu ändern";
const NO_CREATE: &str = "nicht übernommen: Neue Tags anlegen darf nur, wer Newsletter verwaltet";

/// State of a contact in the database, as far as needed for the comparison.
#[derive(sqlx::FromRow)]
struct Bestand {
    id: u64,
    status: String,
    source: String,
    signup_at: Option<NaiveDateTime>,
    signup_ip: Option<String>,
    confirmed_at: Option<NaiveDateTime>,
    confirm_ip: Option<String>,
    unsubscribed_at: Option<NaiveDateTime>,
}

/// Reconciles the read files with the database in ONE transaction. Without `ausfuehren` nothing is written. Sends no
/// mails.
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
        for c in d.ignored_columns {
            if !b.ignored_columns.contains(&c) {
                b.ignored_columns.push(c);
            }
        }
        alle.extend(d.zeilen);
    }
    let (zeilen, doppelte) = zusammenfuehren(alle);
    b.doppelte = doppelte;
    let now = crate::store::millis(now);
    let mut tx = store.pool().begin().await?;
    let umfang = match opt.ziel {
        Some(n) if crate::newsletter::hat_mehrere(&mut tx, store.mandant()).await? => opt
            .umfang
            .intersect(&crate::permissions::Scope::Only([n].into())),
        _ => opt.umfang.clone(),
    };
    let mut tags = Tags::default();
    let mut fields = [0u64; 6];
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
        // nl-frei: the caller has checked the target newsletter (`ziel_pruefen`, `newsletter_waehlen`),
        // others count as „fremd“
        let bestand: Option<Bestand> = sqlx::query_as(
            "SELECT id, status, source, signup_at, signup_ip, confirmed_at, confirm_ip, unsubscribed_at \
             FROM contacts WHERE mandant_id = ? AND email_norm = ? FOR UPDATE",
        )
        .bind(store.mandant())
        .bind(crate::store::norm_key(&z.email))
        .fetch_optional(&mut *tx)
        .await?;
        if bestand.is_none()
            && crate::removal::is_blocked(&mut tx, store.mandant(), &z.email).await?
        {
            b.uebersprungen.push(Hinweis {
                datei: z.datei.clone(),
                zeile: z.zeile,
                adresse: maskieren(&z.email),
                grund: "gesperrt, weil die Adresse gelöscht wurde".into(),
            });
            continue;
        }
        let ziel = z.art.status();
        if let Some(c) = &bestand
            && umfang != crate::permissions::Scope::All
        {
            let q = format!(
                "SELECT COUNT(*) FROM contacts c WHERE c.id = ? AND {}",
                umfang.contacts_sql("c")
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
        let present = [
            z.optin_at.is_some(),
            z.optin_ip.is_some(),
            z.confirm_at.is_some(),
            z.confirm_ip.is_some(),
            z.art == Art::Abgemeldet && z.inaktiv_at.is_some(),
            z.art == Art::Bereinigt && z.inaktiv_at.is_some(),
        ];
        for (n, p) in fields.iter_mut().zip(present) {
            *n += u64::from(p);
        }
        let Some(c) = bestand else {
            *b.neu.entry(ziel.into()).or_default() += 1;
            let mut new_id = None;
            if opt.ausfuehren {
                // nl-frei: the caller has checked the target newsletter (`ziel_pruefen`, `newsletter_waehlen`),
                // others count as „fremd“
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
                let id: u64 = sqlx::query_scalar("SELECT LAST_INSERT_ID()")
                    .fetch_one(&mut *tx)
                    .await?;
                new_id = Some(id);
                // nl-frei: Systemlauf: entry of the person just created
                sqlx::query(
                    "INSERT INTO contact_entries (mandant_id, contact_id, email_norm, way, entered_at) \
                     VALUES (?, ?, LOWER(?), 'import', ?)",
                )
                .bind(store.mandant())
                .bind(id)
                .bind(&z.email)
                .bind(now)
                .execute(&mut *tx)
                .await?;
                if let Some(n) = opt.ziel {
                    crate::newsletter::abo_anlegen(&mut tx, id, n).await?;
                }
            }
            tags.apply(&mut tx, store.mandant(), opt, &z, new_id, ziel, now)
                .await?;
            continue;
        };
        let inaktiv = |s: &str| s == STATUS_UNSUBSCRIBED || s == STATUS_CLEANED;
        let aenderung = if inaktiv(&c.status) {
            // An inactive contact never becomes active; unsubscribed can still be cleaned.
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
        let after = aenderung.unwrap_or(&c.status).to_string();
        let added = tags
            .apply(&mut tx, store.mandant(), opt, &z, Some(c.id), &after, now)
            .await?;
        let Some(nach) = aenderung else {
            b.unveraendert += 1;
            // Only proof of the same origin is filled in, and only where it is empty.
            let left = z.inaktiv_at.filter(|_| inaktiv(&c.status));
            let fills = c.source == SOURCE
                && ((c.signup_at.is_none() && z.optin_at.is_some())
                    || (c.signup_ip.is_none() && z.optin_ip.is_some())
                    || (c.confirmed_at.is_none() && z.confirm_at.is_some())
                    || (c.confirm_ip.is_none() && z.confirm_ip.is_some())
                    || (c.unsubscribed_at.is_none() && left.is_some()));
            b.supplemented += u64::from(added || fills);
            if fills && opt.ausfuehren {
                // nl-frei: the caller has checked the target newsletter (`ziel_pruefen`, `newsletter_waehlen`),
                // others count as „fremd“
                sqlx::query(
                    "UPDATE contacts SET signup_at = COALESCE(signup_at, ?), signup_ip = COALESCE(signup_ip, ?), \
                     confirmed_at = COALESCE(confirmed_at, ?), confirm_ip = COALESCE(confirm_ip, ?), \
                     unsubscribed_at = COALESCE(unsubscribed_at, ?) WHERE id = ?",
                )
                .bind(z.optin_at)
                .bind(&z.optin_ip)
                .bind(z.confirm_at)
                .bind(&z.confirm_ip)
                .bind(left)
                .bind(c.id)
                .execute(&mut *tx)
                .await?;
            }
            continue;
        };
        *b.geaendert
            .entry(format!("{} -> {nach}", c.status))
            .or_default() += 1;
        if !opt.ausfuehren {
            continue;
        }
        if nach == STATUS_SUBSCRIBED {
            // Pending → subscribed: the consent comes from Mailchimp, so the proof does, too.
            // nl-frei: the caller has checked the target newsletter (`ziel_pruefen`, `newsletter_waehlen`), others
            // count as „fremd“
            sqlx::query(
                "UPDATE contacts SET status = 'subscribed', ohne_bestaetigung = 0, source = ?, consent_text_version = ?, signup_at = ?, \
                 signup_ip = ?, confirmed_at = ?, confirm_ip = ?, confirm_method = NULL, unsubscribed_at = NULL, confirm_token = NULL, \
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
            // nl-frei: the caller has checked the target newsletter (`ziel_pruefen`, `newsletter_waehlen`),
            // others count as „fremd“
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
    b.tags = tags.list.into_values().collect();
    b.fields = [
        "OPTIN_TIME",
        "OPTIN_IP",
        "CONFIRM_TIME",
        "CONFIRM_IP",
        "UNSUB_TIME",
        "CLEAN_TIME",
    ]
    .into_iter()
    .zip(fields)
    .filter(|(_, n)| *n > 0)
    .map(|(column, people)| FieldCount {
        column: column.into(),
        people,
    })
    .collect();
    if opt.ausfuehren {
        crate::newsletter::kunde_abgleichen(&mut tx, store.mandant()).await?;
        tx.commit().await?;
    } else {
        tx.rollback().await?;
    }
    Ok(b)
}

/// Tags seen in this run, keyed by the lower-cased name.
#[derive(Default)]
struct Tags {
    list: BTreeMap<String, TagCount>,
    ids: std::collections::HashMap<String, Option<u64>>,
}

impl Tags {
    /// Counts the tags of one row and sets those the person may get. Returns whether one was added. Never creates
    /// a `tag_anmeldungen` entry: the person did not enter the tag themselves. The dry run does the same inside
    /// the transaction that is rolled back.
    #[allow(clippy::too_many_arguments)]
    async fn apply(
        &mut self,
        tx: &mut sqlx::MySqlConnection,
        customer: u64,
        opt: &Optionen,
        z: &Zeile,
        contact: Option<u64>,
        status: &str,
        now: NaiveDateTime,
    ) -> Result<bool, StoreError> {
        let inactive = status == STATUS_UNSUBSCRIBED || status == STATUS_CLEANED;
        let mut seen = std::collections::HashSet::new();
        let mut any = false;
        for name in &z.tags {
            // The database decides which spellings are one tag (collation of `tags_name`).
            let found: Option<(u64, String)> =
                sqlx::query_as("SELECT id, name FROM tags WHERE mandant_id = ? AND name = ?")
                    .bind(customer)
                    .bind(name)
                    .fetch_optional(&mut *tx)
                    .await?;
            let stored = found.as_ref().map_or(name.as_str(), |f| f.1.as_str());
            let key = stored.to_lowercase();
            if !seen.insert(key.clone()) {
                continue;
            }
            if !self.list.contains_key(&key) {
                let blocked = if !opt.tags.set {
                    Some(NO_SET)
                } else if found.is_none() && !opt.tags.create {
                    Some(NO_CREATE)
                } else {
                    None
                };
                let id = match (&found, blocked) {
                    (Some((id, _)), _) => Some(*id),
                    (None, None) => Some(create_tag(tx, customer, name).await?),
                    (None, Some(_)) => None,
                };
                self.ids
                    .insert(key.clone(), id.filter(|_| blocked.is_none()));
                self.list.insert(
                    key.clone(),
                    TagCount {
                        name: stored.to_string(),
                        people: 0,
                        added: 0,
                        created: found.is_none(),
                        blocked: blocked.map(str::to_string),
                    },
                );
            }
            let id = self.ids[&key];
            let count = self.list.get_mut(&key).expect("inserted above");
            count.people += 1;
            let Some(tag) = id.filter(|_| !inactive) else {
                continue;
            };
            // Any entry of the person for this tag (valid, open or withdrawn) keeps the import away: setting the
            // tag again could switch mails back on or undo an unsubscribe.
            let known: i64 = sqlx::query_scalar(
                "SELECT (SELECT COUNT(*) FROM contact_tags WHERE contact_id = ? AND tag_id = ?) + \
                 (SELECT COUNT(*) FROM tag_anmeldungen WHERE tag_id = ? AND (contact_id = ? OR email_norm = ?))",
            )
            .bind(contact)
            .bind(tag)
            .bind(tag)
            .bind(contact)
            .bind(crate::store::norm_key(&z.email))
            .fetch_one(&mut *tx)
            .await?;
            if known > 0 {
                continue;
            }
            count.added += 1;
            any = true;
            if let Some(contact) = contact.filter(|_| opt.ausfuehren) {
                sqlx::query(
                    "INSERT INTO contact_tags (contact_id, tag_id, seit, herkunft) VALUES (?, ?, ?, ?)",
                )
                .bind(contact)
                .bind(tag)
                .bind(now)
                .bind(ORIGIN)
                .execute(&mut *tx)
                .await?;
            }
        }
        Ok(any)
    }
}

/// A new tag as `tag_anlegen` makes it (identifier from the name, confirmation mail on), inside the import.
async fn create_tag(
    tx: &mut sqlx::MySqlConnection,
    customer: u64,
    name: &str,
) -> Result<u64, StoreError> {
    let base = crate::customer::key_from(name, "tag");
    let mut slug = base.clone();
    let mut n = 1;
    while sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM tags WHERE mandant_id = ? AND kennung = ?",
    )
    .bind(customer)
    .bind(&slug)
    .fetch_one(&mut *tx)
    .await?
        > 0
    {
        n += 1;
        slug = format!("{base}-{n}");
    }
    let r = sqlx::query("INSERT INTO tags (mandant_id, kennung, name) VALUES (?, ?, ?)")
        .bind(customer)
        .bind(slug)
        .bind(name)
        .execute(tx)
        .await?;
    Ok(r.last_insert_id())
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
        // CLEAN_TIME does not apply to the unsubscribed file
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
            tags: vec![],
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
