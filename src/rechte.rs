//! Die eine Rechteprüfung (Konzept `docs/konzept/mehrfach-newsletter.md`, Abschnitt 5): „Darf Person P das Recht R
//! für Newsletter N?“ Verwaltung und Assistent (MCP) fragen nur hier; jede Abfrage von Empfängern und Versänden
//! nimmt ihren Filter aus dem [`Umfang`], den diese Prüfung liefert. `tests/rechte.rs` fällt durch, sobald eine
//! Abfrage auf Kontakte, Abos, Versände oder Sendungen in irgendeiner Datei unter `src/` ohne diesen Filter (oder
//! ohne die Markierung `// nl-frei:` mit benannter Prüfung) hinzukommt.
//!
//! Zwei Arten von Rechten: *Newsletter-Rechte* ([`NEWSLETTER_RECHTE`]) gelten nur für die Newsletter der Gruppe
//! (`user_groups.alle_newsletter` oder Zeilen in `gruppe_newsletter`); *Kundenrechte* gelten für den ganzen Kunden.
//! Wer in mehreren Gruppen ist, bekommt die Vereinigung; Superadmins haben überall alles.

use crate::store::{Store, StoreError};
use std::collections::{BTreeMap, BTreeSet};

/// Rechte, die je Newsletter gelten. Alle anderen Rechte der Liste in `crate::benutzer::RECHTE` gelten für den ganzen Kunden.
pub const NEWSLETTER_RECHTE: &[&str] = &[
    "kontakte.lesen",
    "kontakte.anlegen",
    "kontakte.aendern",
    "kontakte.abmelden",
    "kontakte.loeschen",
    "kontakte.export",
    "import.ausfuehren",
    "newsletter.bearbeiten",
    "versand.lesen",
    "versand.bearbeiten",
    "versand.freigeben",
    "assistent.lesen",
    "assistent.versenden",
];

pub fn ist_newsletter_recht(recht: &str) -> bool {
    NEWSLETTER_RECHTE.contains(&recht)
}

/// Für welche Newsletter eines Kunden ein Recht gilt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Umfang {
    /// Alle, auch später angelegte (Gruppe „alle Newsletter“, Superadmin, Kundenrecht).
    Alle,
    /// Nur diese Newsletter.
    Auswahl(BTreeSet<u64>),
}

impl Umfang {
    pub fn enthaelt(&self, newsletter: u64) -> bool {
        match self {
            Umfang::Alle => true,
            Umfang::Auswahl(s) => s.contains(&newsletter),
        }
    }

    fn liste(s: &BTreeSet<u64>) -> String {
        s.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")
    }

    /// SQL-Bedingung für Personen (`contacts`): Wer „alle“ darf, sieht jede Person des Kunden, sonst nur
    /// Personen mit einem Abo in einem erlaubten Newsletter.
    pub fn kontakte(&self, alias: &str) -> String {
        match self {
            Umfang::Alle => "TRUE".into(),
            Umfang::Auswahl(s) if s.is_empty() => "FALSE".into(),
            // nl-frei: das ist der Filter selbst (`Umfang::kontakte`)
            Umfang::Auswahl(s) => format!(
                "EXISTS (SELECT 1 FROM abos nl_a WHERE nl_a.contact_id = {alias}.id AND nl_a.newsletter_id IN ({}))",
                Self::liste(s)
            ),
        }
    }

    /// SQL-Bedingung für Versände (`campaigns`).
    pub fn versaende(&self, alias: &str) -> String {
        match self {
            Umfang::Alle => "TRUE".into(),
            Umfang::Auswahl(s) if s.is_empty() => "FALSE".into(),
            Umfang::Auswahl(s) => format!("{alias}.newsletter_id IN ({})", Self::liste(s)),
        }
    }

    /// Newsletter, für die beide Umfänge gelten.
    pub fn schnitt(&self, andere: &Umfang) -> Umfang {
        match (self, andere) {
            (Umfang::Alle, u) | (u, Umfang::Alle) => u.clone(),
            (Umfang::Auswahl(a), Umfang::Auswahl(b)) => {
                Umfang::Auswahl(a.intersection(b).copied().collect())
            }
        }
    }

    fn vereinen(&mut self, andere: Umfang) {
        match (&mut *self, andere) {
            (Umfang::Alle, _) => {}
            (me, Umfang::Alle) => *me = Umfang::Alle,
            (Umfang::Auswahl(a), Umfang::Auswahl(b)) => a.extend(b),
        }
    }
}

/// Was eine Person bei einem Kunden darf: je Recht der Umfang. Ein Recht, das nirgends gilt, fehlt.
#[derive(Debug, Clone, Default)]
pub struct Zugriff {
    rechte: BTreeMap<String, Umfang>,
}

impl Zugriff {
    /// Hat die Person das Recht bei mindestens einem Newsletter (oder als Kundenrecht)?
    pub fn hat(&self, recht: &str) -> bool {
        self.rechte.contains_key(recht)
    }

    /// Für welche Newsletter das Recht gilt; leer, wenn die Person es nicht hat.
    pub fn umfang(&self, recht: &str) -> Umfang {
        self.rechte
            .get(recht)
            .cloned()
            .unwrap_or_else(|| Umfang::Auswahl(BTreeSet::new()))
    }

    /// Darf die Person das Recht für diesen Newsletter?
    pub fn darf(&self, recht: &str, newsletter: u64) -> bool {
        self.rechte
            .get(recht)
            .is_some_and(|u| u.enthaelt(newsletter))
    }

    /// Die Rechte der Person (bei mindestens einem Newsletter), sortiert.
    pub fn rechte(&self) -> Vec<String> {
        self.rechte.keys().cloned().collect()
    }

    /// Alle Rechte für alle Newsletter (Superadmin).
    pub fn alles() -> Zugriff {
        Zugriff {
            rechte: crate::benutzer::RECHTE
                .iter()
                .map(|(r, _)| ((*r).to_string(), Umfang::Alle))
                .collect(),
        }
    }

    /// Nur für Tests: ein Recht mit festem Umfang.
    pub fn mit(recht: &str, umfang: Umfang) -> Zugriff {
        Zugriff {
            rechte: BTreeMap::from([(recht.to_string(), umfang)]),
        }
    }
}

/// Rechte einer Person bei dem Kunden des `Store` (gesperrt oder ohne Gruppe: nichts; Superadmin: alles).
pub async fn zugriff(st: &Store, user_id: u64) -> Result<Zugriff, StoreError> {
    let mut conn = st.pool().acquire().await?;
    load_access(&mut conn, st.mandant(), user_id, false).await
}

/// The rights of a person at a customer, read on `conn` (so that a check can run inside the transaction of the
/// change). `include_disabled`: what a locked person would get back when unlocked.
pub(crate) async fn load_access(
    conn: &mut sqlx::MySqlConnection,
    customer: u64,
    user_id: u64,
    include_disabled: bool,
) -> Result<Zugriff, StoreError> {
    if is_superadmin(conn, user_id, include_disabled).await? {
        return Ok(Zugriff::alles());
    }
    let rows: Vec<AccessRow> = sqlx::query_as(
        "SELECT r.`right`, g.alle_newsletter, gn.newsletter_id \
         FROM users u JOIN user_group_members m ON m.user_id = u.id \
         JOIN user_groups g ON g.id = m.group_id AND g.mandant_id = ? \
         JOIN user_group_rights r ON r.group_id = g.id \
         LEFT JOIN gruppe_newsletter gn ON gn.group_id = g.id \
           AND gn.newsletter_id IN (SELECT id FROM newsletters WHERE mandant_id = ?) \
         WHERE u.id = ? AND (? OR u.disabled_at IS NULL)",
    )
    .bind(customer)
    .bind(customer)
    .bind(user_id)
    .bind(include_disabled)
    .fetch_all(conn)
    .await?;
    Ok(Zugriff::from_rows(rows))
}

pub(crate) async fn is_superadmin(
    conn: &mut sqlx::MySqlConnection,
    user_id: u64,
    include_disabled: bool,
) -> Result<bool, StoreError> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM users WHERE id = ? AND superadmin <> 0 AND (? OR disabled_at IS NULL)",
    )
        .bind(user_id)
        .bind(include_disabled)
        .fetch_one(conn)
        .await?;
    Ok(n > 0)
}

/// What a group of the customer hands out to its members.
pub(crate) async fn group_access(
    conn: &mut sqlx::MySqlConnection,
    customer: u64,
    group_id: u64,
) -> Result<Zugriff, StoreError> {
    let rows: Vec<AccessRow> = sqlx::query_as(
        "SELECT r.`right`, g.alle_newsletter, gn.newsletter_id \
         FROM user_groups g JOIN user_group_rights r ON r.group_id = g.id \
         LEFT JOIN gruppe_newsletter gn ON gn.group_id = g.id \
           AND gn.newsletter_id IN (SELECT id FROM newsletters WHERE mandant_id = ?) \
         WHERE g.id = ? AND g.mandant_id = ?",
    )
    .bind(customer)
    .bind(group_id)
    .bind(customer)
    .fetch_all(conn)
    .await?;
    Ok(Zugriff::from_rows(rows))
}

/// (right, group applies to all newsletters, one selected newsletter)
type AccessRow = (String, i64, Option<u64>);

impl Zugriff {
    fn from_rows(rows: Vec<AccessRow>) -> Zugriff {
        let mut z = Zugriff::default();
        for (recht, alle, newsletter) in rows {
            let u = if !ist_newsletter_recht(&recht) || alle != 0 {
                Umfang::Alle
            } else {
                Umfang::Auswahl(newsletter.into_iter().collect())
            };
            match z.rechte.get_mut(&recht) {
                Some(bisher) => bisher.vereinen(u),
                None => {
                    z.rechte.insert(recht, u);
                }
            }
        }
        // Eine Gruppe mit „Auswahl“ ohne Newsletter gibt das Recht nirgends.
        z.rechte
            .retain(|_, u| !matches!(u, Umfang::Auswahl(s) if s.is_empty()));
        z
    }

    /// The one limit for granting, changing and removing: everything in `other` is also in `self`, each right
    /// for at least the same newsletters ("all" includes later ones and is only covered by "all").
    pub fn covers(&self, other: &Zugriff) -> bool {
        self.beyond(other).is_empty()
    }

    /// The rights of `other` that go beyond `self` (not held, or for fewer newsletters).
    pub fn beyond<'a>(&self, other: &'a Zugriff) -> Vec<&'a str> {
        other
            .rechte
            .iter()
            .filter(|(right, theirs)| {
                !self
                    .rechte
                    .get(*right)
                    .is_some_and(|mine| match (mine, theirs) {
                        (Umfang::Alle, _) => true,
                        (Umfang::Auswahl(_), Umfang::Alle) => false,
                        (Umfang::Auswahl(a), Umfang::Auswahl(b)) => b.is_subset(a),
                    })
            })
            .map(|(right, _)| right.as_str())
            .collect()
    }

    /// Each right with its newsletters, for the administration to show what can be handed out.
    pub fn entries(&self) -> impl Iterator<Item = (&String, &Umfang)> {
        self.rechte.iter()
    }
}

/// Gehört die Person (`contacts.id`) dieses Kunden in den Umfang?
pub async fn kontakt_im_umfang(st: &Store, id: u64, umfang: &Umfang) -> Result<bool, StoreError> {
    let q = format!(
        "SELECT COUNT(*) FROM contacts c WHERE c.id = ? AND c.mandant_id = ? AND {}",
        umfang.kontakte("c")
    );
    let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(q))
        .bind(id)
        .bind(st.mandant())
        .fetch_one(st.pool())
        .await?;
    Ok(n > 0)
}

/// Gehört der Versand dieses Kunden in den Umfang?
pub async fn versand_im_umfang(st: &Store, id: u64, umfang: &Umfang) -> Result<bool, StoreError> {
    let q = format!(
        "SELECT COUNT(*) FROM campaigns k WHERE k.id = ? AND k.mandant_id = ? AND {}",
        umfang.versaende("k")
    );
    let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(q))
        .bind(id)
        .bind(st.mandant())
        .fetch_one(st.pool())
        .await?;
    Ok(n > 0)
}

/// Der Newsletter, auf den ein neuer Versand, ein Import oder eine neue Anmeldung ohne Angabe fällt: der Standard
/// des Kunden, sonst (der Standard ist nicht erlaubt) der einzige erlaubte; bei mehreren `None` (die Person muss wählen).
pub async fn ziel_newsletter(
    st: &Store,
    umfang: &Umfang,
    wunsch: Option<u64>,
) -> Result<Option<u64>, StoreError> {
    let alle: Vec<(u64, Option<u8>)> = sqlx::query_as(
        "SELECT id, standard FROM newsletters WHERE mandant_id = ? AND archiviert_am IS NULL ORDER BY id",
    )
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?;
    if let Some(w) = wunsch {
        return Ok(alle
            .iter()
            .find(|(id, _)| *id == w && umfang.enthaelt(*id))
            .map(|(id, _)| *id));
    }
    let erlaubt: Vec<&(u64, Option<u8>)> =
        alle.iter().filter(|(id, _)| umfang.enthaelt(*id)).collect();
    if let Some((id, _)) = erlaubt.iter().find(|(_, s)| s.is_some()) {
        return Ok(Some(*id));
    }
    Ok(match erlaubt.as_slice() {
        [(id, _)] => Some(*id),
        _ => None,
    })
}

/// Die Newsletter eines Kunden, die der Umfang enthält: (ID, Kennung, Name).
pub async fn newsletter_im_umfang(
    st: &Store,
    umfang: &Umfang,
) -> Result<Vec<(u64, String, String)>, StoreError> {
    let alle: Vec<(u64, String, String)> = sqlx::query_as(
        "SELECT id, kennung, name FROM newsletters WHERE mandant_id = ? AND archiviert_am IS NULL ORDER BY id",
    )
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?;
    Ok(alle
        .into_iter()
        .filter(|(id, _, _)| umfang.enthaelt(*id))
        .collect())
}
