//! "Assign to another customer" (card 8466046A, docs/konzept/assign.md), for the administration and the assistant.
//!
//! Preview and execution are the same run inside one transaction: the preview rolls it back. So the preview can never
//! promise something else than what then happens, and the confirmation code (a hash of what the run touched) changes
//! as soon as anything relevant changed in between.
//!
//! Only who manages all customers may call this; every entry point checks that before (`superadmin_gate`).

use crate::benutzer::{self, protokollieren};
use crate::mailserver::MANDANT as FIRST_CUSTOMER;
use crate::store::{Store, StoreError, millis, norm_key};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, MySqlConnection};
use std::collections::BTreeSet;

mod contacts;
mod objects;
mod person;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectType {
    Person,
    Group,
    Recipient,
    Newsletter,
    Tag,
    Form,
    Campaign,
    MailServer,
    Domain,
    WebsiteConnection,
}

impl ObjectType {
    /// Name in the audit log and for the assistant.
    pub fn key(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Group => "group",
            Self::Recipient => "recipient",
            Self::Newsletter => "newsletter",
            Self::Tag => "tag",
            Self::Form => "form",
            Self::Campaign => "campaign",
            Self::MailServer => "mail_server",
            Self::Domain => "domain",
            Self::WebsiteConnection => "website_connection",
        }
    }

    /// Singular and plural for people.
    fn labels(self) -> (&'static str, &'static str) {
        match self {
            Self::Person => ("Person", "Personen"),
            Self::Group => ("Gruppe", "Gruppen"),
            Self::Recipient => ("Empfänger", "Empfänger"),
            Self::Newsletter => ("Newsletter", "Newsletter"),
            Self::Tag => ("Tag", "Tags"),
            Self::Form => ("Formular", "Formulare"),
            Self::Campaign => ("Versand", "Versände"),
            Self::MailServer => ("Mailserver", "Mailserver"),
            Self::Domain => ("Adresse in E-Mails", "Adressen in E-Mails"),
            Self::WebsiteConnection => ("Website-Anbindung", "Website-Anbindungen"),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Request {
    pub object_type: ObjectType,
    /// Ids of the objects; for `domain` and `website_connection` the id of the customer that has it now.
    pub ids: Vec<u64>,
    pub target_customer: u64,
    /// Persons only: from which customer the person leaves.
    #[serde(default)]
    pub source_customer: Option<u64>,
    #[serde(default)]
    pub group_ids: Vec<u64>,
    /// Groups only: the members then belong to the target customer too.
    #[serde(default)]
    pub include_members: bool,
    /// Recipients and newsletter: into which newsletter of the target; default is its first one.
    #[serde(default)]
    pub target_newsletter: Option<u64>,
    #[serde(default)]
    pub consent_confirmed: bool,
    /// Newsletter only: the name of the old customer, typed by the person.
    #[serde(default)]
    pub confirm_name: String,
}

/// What the dialog and the assistant show before anything happens. All texts are for people (German).
#[derive(Debug, Clone, Default, Serialize)]
pub struct Preview {
    pub source: String,
    pub target: String,
    pub moves: Vec<String>,
    pub changes: Vec<String>,
    pub existing: Vec<String>,
    pub blocked: Vec<String>,
    /// What assigning back would not restore.
    pub warnings: Vec<String>,
    pub needs_consent: bool,
    /// The name to type before a whole newsletter moves.
    pub confirm_name: Option<String>,
    pub code: String,
}

#[derive(Debug)]
pub enum Outcome {
    Done(Preview),
    /// Something changed since the preview: nothing happened.
    Changed(Preview),
    /// Blocked, or consent or name missing: nothing happened.
    Refused(String, Preview),
}

/// Who assigns: the person (`None` = local test without a person) and the way (`web`, `mcp`).
#[derive(Debug, Clone, Copy)]
pub struct Actor {
    pub user: Option<u64>,
    pub way: &'static str,
}

/// State of one run.
struct Run {
    source: u64,
    target: u64,
    now: DateTime<Utc>,
    preview: Preview,
    /// Everything the run touched; part of the confirmation code.
    touched: BTreeSet<String>,
    /// Object names for the audit log (recipients only by id).
    names: Vec<String>,
    /// Further audit details (merged ids, dropped groups and settings).
    notes: Vec<String>,
}

impl Run {
    fn blocked(&self) -> bool {
        !self.preview.blocked.is_empty()
    }

    fn touch(&mut self, what: &str, id: impl std::fmt::Display) {
        self.touched.insert(format!("{what}:{id}"));
    }
}

fn state(text: &str) -> StoreError {
    StoreError::State(text.into())
}

/// `?, ?, ?` for a list of ids.
fn marks(ids: &[u64]) -> String {
    vec!["?"; ids.len().max(1)].join(", ")
}

async fn customer_name(c: &mut MySqlConnection, id: u64) -> Result<String, StoreError> {
    sqlx::query_scalar("SELECT name FROM mandanten WHERE id = ?")
        .bind(id)
        .fetch_optional(c)
        .await?
        .ok_or_else(|| state("Diesen Newsletter gibt es nicht."))
}

/// The customer that owns row `id` of `table`.
async fn owner(c: &mut MySqlConnection, table: &str, id: u64) -> Result<u64, StoreError> {
    // nl-frei: `superadmin_gate`
    let q = format!("SELECT mandant_id FROM {table} WHERE id = ? FOR UPDATE");
    sqlx::query_scalar(AssertSqlSafe(q))
        .bind(id)
        .fetch_optional(c)
        .await?
        .ok_or(StoreError::NotFound)
}

/// All ids must belong to one customer.
async fn one_owner(c: &mut MySqlConnection, table: &str, ids: &[u64]) -> Result<u64, StoreError> {
    let mut owners = BTreeSet::new();
    for id in ids {
        owners.insert(owner(c, table, *id).await?);
    }
    match owners.len() {
        1 => Ok(owners.into_iter().next().unwrap_or_default()),
        _ => Err(state("Bitte nur Einträge eines Newsletters wählen.")),
    }
}

/// `name`, or `name (2)` … if the target already has that one.
async fn free_name(
    c: &mut MySqlConnection,
    table: &str,
    column: &str,
    customer: u64,
    name: &str,
    max: usize,
) -> Result<String, StoreError> {
    for n in 1..100 {
        let candidate = if n == 1 {
            name.to_string()
        } else {
            let suffix = format!(" ({n})");
            let base: String = name.chars().take(max - suffix.len()).collect();
            format!("{base}{suffix}")
        };
        let q = format!("SELECT COUNT(*) FROM {table} WHERE mandant_id = ? AND {column} = ?");
        let taken: i64 = sqlx::query_scalar(AssertSqlSafe(q))
            .bind(customer)
            .bind(&candidate)
            .fetch_one(&mut *c)
            .await?;
        if taken == 0 {
            return Ok(candidate);
        }
    }
    Err(state(
        "Beim Ziel gibt es schon zu viele Einträge dieses Namens.",
    ))
}

/// A tag slug that is free at the customer: `kurs`, `kurs-2` …
async fn free_slug(
    c: &mut MySqlConnection,
    customer: u64,
    slug: &str,
) -> Result<String, StoreError> {
    for n in 1..100 {
        let candidate = if n == 1 {
            slug.to_string()
        } else {
            let base: String = slug.chars().take(36).collect();
            format!("{base}-{n}")
        };
        let taken: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM tags WHERE mandant_id = ? AND kennung = ?")
                .bind(customer)
                .bind(&candidate)
                .fetch_one(&mut *c)
                .await?;
        if taken == 0 {
            return Ok(candidate);
        }
    }
    Err(state(
        "Beim Ziel gibt es schon zu viele Tags mit dieser Kennung.",
    ))
}

/// The newsletter of `customer`: the requested one, otherwise its first.
async fn newsletter_of(
    c: &mut MySqlConnection,
    customer: u64,
    wanted: Option<u64>,
) -> Result<(u64, String), StoreError> {
    sqlx::query_as(
        "SELECT id, name FROM newsletters WHERE mandant_id = ? AND (? IS NULL OR id = ?) \
         ORDER BY standard IS NULL, id LIMIT 1",
    )
    .bind(customer)
    .bind(wanted)
    .bind(wanted)
    .fetch_optional(c)
    .await?
    .ok_or_else(|| state("Diesen Newsletter gibt es beim Zielkunden nicht."))
}

/// From now on reader links of both customers are valid on each other's addresses.
async fn join_link_groups(c: &mut MySqlConnection, a: u64, b: u64) -> Result<(), StoreError> {
    let groups: Vec<u64> =
        sqlx::query_scalar("SELECT COALESCE(link_group, id) FROM mandanten WHERE id IN (?, ?)")
            .bind(a)
            .bind(b)
            .fetch_all(&mut *c)
            .await?;
    let Some(group) = groups.iter().min().copied() else {
        return Ok(());
    };
    let other = groups.iter().max().copied().unwrap_or(group);
    sqlx::query("UPDATE mandanten SET link_group = ? WHERE id IN (?, ?) OR link_group IN (?, ?)")
        .bind(group)
        .bind(a)
        .bind(b)
        .bind(group)
        .bind(other)
        .execute(c)
        .await?;
    Ok(())
}

async fn dispatch(c: &mut MySqlConnection, r: &mut Run, q: &Request) -> Result<(), StoreError> {
    match q.object_type {
        ObjectType::Person => person::person(c, r, q).await,
        ObjectType::Group => person::group(c, r, q).await,
        ObjectType::Recipient => contacts::recipients(c, r, q).await,
        ObjectType::Newsletter => objects::newsletter(c, r, q).await,
        ObjectType::Tag => objects::tags(c, r, &q.ids).await,
        ObjectType::Form => objects::forms(c, r, &q.ids).await,
        ObjectType::Campaign => objects::campaigns(c, r, &q.ids).await,
        ObjectType::MailServer => objects::mail_servers(c, r, &q.ids).await,
        ObjectType::Domain => objects::domain(c, r).await,
        ObjectType::WebsiteConnection => objects::website_connection(c, r).await,
    }
}

/// The customer the objects belong to now.
async fn source_of(c: &mut MySqlConnection, q: &Request) -> Result<u64, StoreError> {
    let table = match q.object_type {
        ObjectType::Person => return person::source(c, q).await,
        ObjectType::Group => "user_groups",
        ObjectType::Recipient => "contacts",
        ObjectType::Newsletter => "newsletters",
        ObjectType::Tag => "tags",
        ObjectType::Form => "optin_ways",
        ObjectType::Campaign => "campaigns",
        ObjectType::MailServer => "mailserver",
        ObjectType::Domain | ObjectType::WebsiteConnection => return Ok(q.ids[0]),
    };
    one_owner(c, table, &q.ids).await
}

/// One run inside `tx`; the caller decides whether it is kept.
async fn run(c: &mut MySqlConnection, q: &Request, now: DateTime<Utc>) -> Result<Run, StoreError> {
    if q.ids.is_empty() {
        return Err(state("Bitte mindestens einen Eintrag wählen."));
    }
    if q.ids.len() > 1000 {
        return Err(state("Bitte höchstens 1000 Einträge auf einmal wählen."));
    }
    // One change of memberships, groups or ownership at a time (same lock as the user administration).
    sqlx::query("SELECT id FROM user_groups ORDER BY id LIMIT 1 FOR UPDATE")
        .execute(&mut *c)
        .await?;
    let target_name = customer_name(c, q.target_customer).await?;
    let source = source_of(c, q).await?;
    let source_name = customer_name(c, source).await?;
    if source == q.target_customer {
        return Err(state("Das gehört schon zu diesem Newsletter."));
    }
    // No send of either customer may be released while this runs.
    // nl-frei: `superadmin_gate`
    sqlx::query("SELECT id FROM campaigns WHERE mandant_id IN (?, ?) FOR UPDATE")
        .bind(source)
        .bind(q.target_customer)
        .fetch_all(&mut *c)
        .await?;
    let mut r = Run {
        source,
        target: q.target_customer,
        now,
        preview: Preview {
            source: source_name,
            target: target_name,
            ..Default::default()
        },
        touched: BTreeSet::new(),
        names: Vec::new(),
        notes: Vec::new(),
    };
    dispatch(c, &mut r, q).await?;
    let mut ids = q.ids.clone();
    ids.sort_unstable();
    let mut group_ids = q.group_ids.clone();
    group_ids.sort_unstable();
    let p = &r.preview;
    let fingerprint = format!(
        "{}|{ids:?}|{}|{source}|{group_ids:?}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
        q.object_type.key(),
        q.target_customer,
        q.include_members,
        q.target_newsletter,
        p.moves,
        p.changes,
        p.existing,
        p.blocked,
        p.warnings,
        r.touched,
    );
    r.preview.code = crate::versand::code(&crate::hilfe::sha256_hex(fingerprint.as_bytes()));
    Ok(r)
}

/// Only who manages all customers may look at or change assignments. `None` = local test without a person.
pub async fn superadmin_gate(st: &Store, user: Option<u64>) -> Result<(), StoreError> {
    match user {
        Some(user) if !benutzer::ist_superadmin(st, user).await? => {
            Err(state(benutzer::NUR_SUPERADMIN))
        }
        _ => Ok(()),
    }
}

/// What would happen; changes nothing.
pub async fn preview(
    st: &Store,
    q: &Request,
    by: Actor,
    now: DateTime<Utc>,
) -> Result<Preview, StoreError> {
    superadmin_gate(st, by.user).await?;
    let mut tx = st.pool().begin().await?;
    let r = run(&mut tx, q, now).await?;
    tx.rollback().await?;
    Ok(r.preview)
}

/// Assigns, all or nothing, if the preview behind `code` is still true.
pub async fn assign(
    st: &Store,
    q: &Request,
    code: &str,
    by: Actor,
    now: DateTime<Utc>,
) -> Result<Outcome, StoreError> {
    superadmin_gate(st, by.user).await?;
    let mut tx = st.pool().begin().await?;
    let r = run(&mut tx, q, now).await?;
    let p = r.preview.clone();
    let refusal = if r.blocked() {
        Some(p.blocked.join(" "))
    } else if code.trim() != p.code {
        tx.rollback().await?;
        return Ok(Outcome::Changed(p));
    } else if p.needs_consent && !q.consent_confirmed {
        Some("Bitte bestätigen Sie, dass die Einwilligung beim neuen Newsletter gilt.".into())
    } else if let Some(name) = &p.confirm_name
        && norm_key(name) != norm_key(q.confirm_name.trim())
    {
        Some(format!("Bitte den Namen „{name}“ genau so eintippen."))
    } else {
        None
    };
    if let Some(text) = refusal {
        tx.rollback().await?;
        return Ok(Outcome::Refused(text, p));
    }
    audit(&mut tx, &r, q, by).await?;
    tx.commit().await?;
    Ok(Outcome::Done(p))
}

/// What was assigned, in words for the audit log: „Tag „Kurs““, „2 Empfänger“.
fn audit_subject(q: &Request, r: &Run) -> String {
    // Recipients appear by number only, never by address.
    if q.object_type == ObjectType::Recipient {
        return format!("{} Empfänger", q.ids.len());
    }
    let (one, many) = q.object_type.labels();
    let label = if r.names.len() > 1 { many } else { one };
    let names: Vec<String> = r.names.iter().map(|n| format!("„{n}“")).collect();
    format!("{label} {}", names.join(", "))
        .trim_end()
        .to_string()
}

/// One entry at the old and one at the new customer.
async fn audit(c: &mut MySqlConnection, r: &Run, q: &Request, by: Actor) -> Result<(), StoreError> {
    let what = audit_subject(q, r);
    let ids: Vec<String> = q.ids.iter().map(u64::to_string).collect();
    for (customer, action, label, other) in [
        (
            r.source,
            "assigned_out",
            "neuer Newsletter",
            &r.preview.target,
        ),
        (
            r.target,
            "assigned_in",
            "bisheriger Newsletter",
            &r.preview.source,
        ),
    ] {
        let mut details = format!("{what}; {label}: {other}");
        // For these two the id is the customer itself.
        if !matches!(
            q.object_type,
            ObjectType::Domain | ObjectType::WebsiteConnection
        ) {
            details.push_str(&format!("; Nr. {}", ids.join(", ")));
        }
        for note in &r.notes {
            details.push_str("; ");
            details.push_str(note);
        }
        let details: String = details.chars().take(1000).collect();
        protokollieren(
            &mut *c,
            customer,
            by.user,
            by.way,
            action,
            (q.object_type.key(), q.ids.first().copied()),
            &details,
            r.now,
        )
        .await?;
    }
    Ok(())
}

/// A customer and what one can choose there, for the dialog.
#[derive(Debug, Serialize)]
pub struct Target {
    pub id: u64,
    pub name: String,
    pub groups: Vec<Choice>,
    pub newsletters: Vec<Choice>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Choice {
    pub id: u64,
    pub name: String,
}

pub async fn targets(st: &Store) -> Result<Vec<Target>, StoreError> {
    let mut out = Vec::new();
    for m in crate::mandanten::active(st).await? {
        let groups =
            sqlx::query_as("SELECT id, name FROM user_groups WHERE mandant_id = ? ORDER BY name")
                .bind(m.id)
                .fetch_all(st.pool())
                .await?;
        let newsletters = sqlx::query_as(
            "SELECT id, name FROM newsletters WHERE mandant_id = ? ORDER BY standard IS NULL, name",
        )
        .bind(m.id)
        .fetch_all(st.pool())
        .await?;
        out.push(Target {
            id: m.id,
            name: m.name,
            groups,
            newsletters,
        });
    }
    Ok(out)
}
