//! The one permission check (concept `docs/konzept/mehrfach-newsletter.md`, section 5): “May person P use right R
//! for newsletter N?” Administration and assistant (MCP) only ask here; every query of recipients and campaigns
//! takes its filter from the [`Scope`] this check returns. `tests/rights.rs` fails as soon as a query on contacts,
//! subscriptions, campaigns or deliveries is added in any file under `src/` without this filter (or without the
//! marker `// nl-frei:` naming the check).
//!
//! A person holds roles for a newsletter or a newsletter group (card D3818C8E); the rights of all of them add up,
//! superadmins may do everything everywhere. Each right then covers the newsletter's one list.

use crate::store::{Store, StoreError};
use std::collections::{BTreeMap, BTreeSet};

/// Rights that apply per newsletter. All other rights of the list in `crate::benutzer::RECHTE` apply to the whole customer.
pub const NEWSLETTER_RIGHTS: &[&str] = &[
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

pub fn is_newsletter_right(right: &str) -> bool {
    NEWSLETTER_RIGHTS.contains(&right)
}

/// For which newsletters of a customer a right applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// All, including ones created later (group “all newsletters”, superadmin, customer right).
    All,
    /// Only these newsletters.
    Only(BTreeSet<u64>),
}

impl Scope {
    pub fn includes(&self, newsletter: u64) -> bool {
        match self {
            Scope::All => true,
            Scope::Only(s) => s.contains(&newsletter),
        }
    }

    fn id_list(s: &BTreeSet<u64>) -> String {
        s.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")
    }

    /// SQL condition for people (`contacts`): with “all” every person of the customer is visible, otherwise only
    /// people with a subscription to an allowed newsletter.
    pub fn contacts_sql(&self, alias: &str) -> String {
        match self {
            Scope::All => "TRUE".into(),
            Scope::Only(s) if s.is_empty() => "FALSE".into(),
            // nl-frei: this is the filter itself (`Scope::contacts_sql`)
            Scope::Only(s) => format!(
                "EXISTS (SELECT 1 FROM abos nl_a WHERE nl_a.contact_id = {alias}.id AND nl_a.newsletter_id IN ({}))",
                Self::id_list(s)
            ),
        }
    }

    /// SQL condition for campaigns (`campaigns`).
    pub fn campaigns_sql(&self, alias: &str) -> String {
        match self {
            Scope::All => "TRUE".into(),
            Scope::Only(s) if s.is_empty() => "FALSE".into(),
            Scope::Only(s) => format!("{alias}.newsletter_id IN ({})", Self::id_list(s)),
        }
    }

    /// Newsletters for which both scopes apply.
    pub fn intersect(&self, other: &Scope) -> Scope {
        match (self, other) {
            (Scope::All, u) | (u, Scope::All) => u.clone(),
            (Scope::Only(a), Scope::Only(b)) => Scope::Only(a.intersection(b).copied().collect()),
        }
    }
}

/// What a person may do at a customer: the scope per right. A right that applies nowhere is missing.
#[derive(Debug, Clone, Default)]
pub struct Access {
    rights: BTreeMap<String, Scope>,
}

impl Access {
    /// Does the person hold the right for at least one newsletter (or as a customer right)?
    pub fn has(&self, right: &str) -> bool {
        self.rights.contains_key(right)
    }

    /// For which newsletters the right applies; empty if the person does not hold it.
    pub fn scope(&self, right: &str) -> Scope {
        self.rights
            .get(right)
            .cloned()
            .unwrap_or_else(|| Scope::Only(BTreeSet::new()))
    }

    /// May the person use the right for this newsletter?
    pub fn allows(&self, right: &str, newsletter: u64) -> bool {
        self.rights
            .get(right)
            .is_some_and(|u| u.includes(newsletter))
    }

    /// The rights of the person (for at least one newsletter), sorted.
    pub fn rights(&self) -> Vec<String> {
        self.rights.keys().cloned().collect()
    }

    /// All rights for all newsletters (superadmin).
    pub fn all() -> Access {
        Access {
            rights: crate::benutzer::RECHTE
                .iter()
                .map(|(r, _)| ((*r).to_string(), Scope::All))
                .collect(),
        }
    }

    /// For tests only: one right with a fixed scope.
    pub fn with(right: &str, scope: Scope) -> Access {
        Access {
            rights: BTreeMap::from([(right.to_string(), scope)]),
        }
    }
}

/// Rights of a person at the customer of the `Store` (locked or without a role: nothing; superadmin: everything).
pub async fn access(st: &Store, user_id: u64) -> Result<Access, StoreError> {
    let mut conn = st.pool().acquire().await?;
    load_access(&mut conn, st.mandant(), user_id, false).await
}

/// The rights of a person at a newsletter: the union of their roles there, held directly or through the newsletter's
/// group (view `newsletter_access`). Read on `conn`, so that a check can run inside the transaction of the change.
/// `include_disabled`: what a locked person would get back when unlocked.
pub(crate) async fn load_access(
    conn: &mut sqlx::MySqlConnection,
    customer: u64,
    user_id: u64,
    include_disabled: bool,
) -> Result<Access, StoreError> {
    if is_superadmin(conn, user_id, include_disabled).await? {
        return Ok(Access::all());
    }
    let rights: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT r.`right` FROM users u \
         JOIN newsletter_access a ON a.user_id = u.id AND a.newsletter_id = ? \
         JOIN role_rights r ON r.role_id = a.role_id \
         WHERE u.id = ? AND (? OR u.disabled_at IS NULL)",
    )
    .bind(customer)
    .bind(user_id)
    .bind(include_disabled)
    .fetch_all(conn)
    .await?;
    Ok(Access::from_rights(rights))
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

/// What a role hands out to the people who hold it.
pub(crate) async fn role_access(
    conn: &mut sqlx::MySqlConnection,
    role_id: u64,
) -> Result<Access, StoreError> {
    let rights: Vec<String> =
        sqlx::query_scalar("SELECT `right` FROM role_rights WHERE role_id = ?")
            .bind(role_id)
            .fetch_all(conn)
            .await?;
    Ok(Access::from_rights(rights))
}

impl Access {
    /// These rights, each for the whole newsletter.
    pub(crate) fn from_rights(rights: impl IntoIterator<Item = String>) -> Access {
        Access {
            rights: rights.into_iter().map(|r| (r, Scope::All)).collect(),
        }
    }

    /// The one limit for granting, changing and removing: everything in `other` is also in `self`, each right
    /// for at least the same newsletters ("all" includes later ones and is only covered by "all").
    pub fn covers(&self, other: &Access) -> bool {
        self.beyond(other).is_empty()
    }

    /// The rights of `other` that go beyond `self` (not held, or for fewer newsletters).
    pub fn beyond<'a>(&self, other: &'a Access) -> Vec<&'a str> {
        other
            .rights
            .iter()
            .filter(|(right, theirs)| {
                !self
                    .rights
                    .get(*right)
                    .is_some_and(|mine| match (mine, theirs) {
                        (Scope::All, _) => true,
                        (Scope::Only(_), Scope::All) => false,
                        (Scope::Only(a), Scope::Only(b)) => b.is_subset(a),
                    })
            })
            .map(|(right, _)| right.as_str())
            .collect()
    }

    /// Each right with its newsletters, for the administration to show what can be handed out.
    pub fn entries(&self) -> impl Iterator<Item = (&String, &Scope)> {
        self.rights.iter()
    }
}

/// Is the person (`contacts.id`) of this customer within the scope?
pub async fn contact_in_scope(st: &Store, id: u64, scope: &Scope) -> Result<bool, StoreError> {
    let q = format!(
        "SELECT COUNT(*) FROM contacts c WHERE c.id = ? AND c.mandant_id = ? AND {}",
        scope.contacts_sql("c")
    );
    let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(q))
        .bind(id)
        .bind(st.mandant())
        .fetch_one(st.pool())
        .await?;
    Ok(n > 0)
}

/// The recipients with a failed delivery in this campaign whose page lies within the scope (same condition as
/// [`contact_in_scope`], in one query for the whole report).
pub async fn failed_recipients_in_scope(
    st: &Store,
    campaign: u64,
    scope: &Scope,
) -> Result<std::collections::HashSet<u64>, StoreError> {
    let q = format!(
        "SELECT c.id FROM deliveries d JOIN contacts c ON c.id = d.contact_id \
         WHERE d.campaign_id = ? AND (d.status = 'failed' OR d.bounced_at IS NOT NULL) AND c.mandant_id = ? AND {}",
        scope.contacts_sql("c")
    );
    let ids: Vec<u64> = sqlx::query_scalar(sqlx::AssertSqlSafe(q))
        .bind(campaign)
        .bind(st.mandant())
        .fetch_all(st.pool())
        .await?;
    Ok(ids.into_iter().collect())
}

/// Is the campaign of this customer within the scope?
pub async fn campaign_in_scope(st: &Store, id: u64, scope: &Scope) -> Result<bool, StoreError> {
    let q = format!(
        "SELECT COUNT(*) FROM campaigns k WHERE k.id = ? AND k.mandant_id = ? AND {}",
        scope.campaigns_sql("k")
    );
    let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(q))
        .bind(id)
        .bind(st.mandant())
        .fetch_one(st.pool())
        .await?;
    Ok(n > 0)
}

/// The newsletter a new campaign, an import or a new signup falls to without a choice: the customer's default,
/// otherwise (the default is not allowed) the only allowed one; with several `None` (the person has to choose).
pub async fn target_newsletter(
    st: &Store,
    scope: &Scope,
    wanted: Option<u64>,
) -> Result<Option<u64>, StoreError> {
    let all: Vec<(u64, Option<u8>)> = sqlx::query_as(
        "SELECT id, standard FROM newsletters WHERE mandant_id = ? AND archiviert_am IS NULL ORDER BY id",
    )
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?;
    if let Some(w) = wanted {
        return Ok(all
            .iter()
            .find(|(id, _)| *id == w && scope.includes(*id))
            .map(|(id, _)| *id));
    }
    let allowed: Vec<&(u64, Option<u8>)> =
        all.iter().filter(|(id, _)| scope.includes(*id)).collect();
    if let Some((id, _)) = allowed.iter().find(|(_, s)| s.is_some()) {
        return Ok(Some(*id));
    }
    Ok(match allowed.as_slice() {
        [(id, _)] => Some(*id),
        _ => None,
    })
}

/// The newsletters of a customer within the scope: (id, key, name).
pub async fn newsletters_in_scope(
    st: &Store,
    scope: &Scope,
) -> Result<Vec<(u64, String, String)>, StoreError> {
    let all: Vec<(u64, String, String)> = sqlx::query_as(
        "SELECT id, kennung, name FROM newsletters WHERE mandant_id = ? AND archiviert_am IS NULL ORDER BY id",
    )
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?;
    Ok(all
        .into_iter()
        .filter(|(id, _, _)| scope.includes(*id))
        .collect())
}
