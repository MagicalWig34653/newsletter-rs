//! The page per person: what is known about them and every change to them, in every state (active, invited,
//! locked, removed). Who manages all customers sees all of them there and may add and remove customers; a
//! customer's administration sees its own. Moving a person to another customer is [`crate::assign`].

use crate::assign::superadmin_gate;
use crate::benutzer::StatisticsLevel;
use crate::benutzer::{
    self, Benutzer, LETZTER, SCHON_DA, SELBST, Sitzungen, entsperren_als, konto_pruefen,
    membership, mit_verwalter, name_ok, protokollieren, require_no_group_access, require_person,
    riegel, role_ids, set_person_roles_as, sitzungen_loeschen, sperren_als, verwalter_ids,
    verwalter_zahl,
};
use crate::store::{Store, StoreError};
use chrono::{DateTime, NaiveDateTime, Utc};
use serde::Serialize;
use std::collections::BTreeMap;

/// One customer as seen by a person.
#[derive(Debug, Clone, Serialize)]
pub struct CustomerAccess {
    pub id: u64,
    pub name: String,
    pub member: bool,
    /// All roles, by name.
    pub roles: Vec<String>,
    /// The person's roles for this newsletter itself.
    pub selected: Vec<String>,
    /// Roles the person has through the newsletter's group, as „Rolle (Gruppe Name)“.
    pub via_group: Vec<String>,
    /// Roles the acting person cannot give or take, each with the reason; only in [`page`].
    pub locked: BTreeMap<String, String>,
}

/// One newsletter group as seen by a person: a role there covers every newsletter in it, also later ones.
#[derive(Debug, Clone, Serialize)]
pub struct GroupAccess {
    pub id: u64,
    pub name: String,
    /// Names of the newsletters in the group today.
    pub newsletters: Vec<String>,
    /// All roles, by name.
    pub roles: Vec<String>,
    /// The person's roles for the group.
    pub selected: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Person {
    pub id: u64,
    pub email: String,
    pub name: String,
    pub blocked: bool,
    /// Locked because the person was removed from their only customer.
    pub removed: bool,
    /// Has set up a sign-in (otherwise the invitation is still open).
    pub set_up: bool,
    pub manages_all: bool,
    pub statistics_level: StatisticsLevel,
    pub created_at: NaiveDateTime,
    pub last_login_at: Option<NaiveDateTime>,
    /// Why the access is blocked; only in [`overview`] and [`page`].
    pub block: Option<Block>,
    pub customers: Vec<CustomerAccess>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Block {
    /// For people (German).
    pub reason: String,
    pub by: Option<String>,
    pub at: DateTime<Utc>,
}

fn person_of(p: Benutzer, customers: Vec<CustomerAccess>) -> Person {
    Person {
        id: p.id,
        email: p.email,
        name: p.name,
        blocked: p.gesperrt,
        removed: p.removed,
        created_at: p.angelegt,
        last_login_at: p.letzte_anmeldung,
        set_up: p.eingerichtet,
        manages_all: p.superadmin,
        statistics_level: p.statistics_level,
        block: None,
        customers,
    }
}

/// One customer as the person has it.
async fn customer_access(
    st: &Store,
    id: u64,
    customer: crate::customer::Customer,
    member: bool,
) -> Result<CustomerAccess, StoreError> {
    let s = st.fuer(customer.id);
    let person = benutzer::benutzer(&s, id).await?;
    Ok(CustomerAccess {
        id: customer.id,
        member,
        roles: benutzer::roles(&s)
            .await?
            .into_iter()
            .map(|r| r.name)
            .collect(),
        selected: person.roles,
        via_group: person.group_roles,
        name: customer.name,
        locked: BTreeMap::new(),
    })
}

async fn group_access(st: &Store, id: u64) -> Result<Vec<GroupAccess>, StoreError> {
    let groups = crate::newsletter_groups::list(st).await?;
    if groups.is_empty() {
        return Ok(Vec::new());
    }
    let roles: Vec<String> = benutzer::roles(st)
        .await?
        .into_iter()
        .map(|r| r.name)
        .collect();
    let mut out = Vec::new();
    for g in groups {
        out.push(GroupAccess {
            newsletters: crate::newsletter_groups::members(st, g.id).await?,
            selected: sqlx::query_scalar(
                "SELECT r.name FROM access_grants a JOIN roles r ON r.id = a.role_id \
                 WHERE a.user_id = ? AND a.newsletter_group_id = ? ORDER BY r.name",
            )
            .bind(id)
            .bind(g.id)
            .fetch_all(st.pool())
            .await?,
            id: g.id,
            name: g.name,
            roles: roles.clone(),
        });
    }
    Ok(out)
}

/// The roles a person has for a whole newsletter group; none takes the group away again.
async fn set_group_roles(
    st: &Store,
    id: u64,
    group: u64,
    roles: &[String],
    by: Option<u64>,
    way: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let name: String = sqlx::query_scalar("SELECT name FROM newsletter_groups WHERE id = ?")
        .bind(group)
        .fetch_optional(st.pool())
        .await?
        .ok_or(StoreError::NotFound)?;
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    let newsletters: Vec<u64> =
        sqlx::query_scalar("SELECT id FROM mandanten WHERE newsletter_group_id = ?")
            .bind(group)
            .fetch_all(&mut *tx)
            .await?;
    // The log is kept per newsletter: one of the group, not just any.
    let log = match newsletters.iter().min() {
        Some(n) => *n,
        None => crate::newsletter_groups::log_newsletter(st).await?,
    };
    let mut managers = Vec::new();
    for n in newsletters {
        managers.push((n, verwalter_zahl(&mut tx, n).await?));
    }
    let names: Vec<&str> = roles.iter().map(String::as_str).collect();
    let ids = role_ids(&mut tx, &names).await?;
    sqlx::query("DELETE FROM access_grants WHERE user_id = ? AND newsletter_group_id = ?")
        .bind(id)
        .bind(group)
        .execute(&mut *tx)
        .await?;
    for role in ids {
        sqlx::query(
            "INSERT IGNORE INTO access_grants (user_id, role_id, newsletter_group_id) VALUES (?, ?, ?)",
        )
        .bind(id)
        .bind(role)
        .bind(group)
        .execute(&mut *tx)
        .await?;
    }
    let roles = if names.is_empty() {
        "keine".to_string()
    } else {
        names.join(", ")
    };
    protokollieren(
        &mut *tx,
        log,
        by,
        way,
        "benutzer.gruppen",
        ("user", Some(id)),
        &format!("Newsletter-Gruppe: {name}; Rollen: {roles}"),
        now,
    )
    .await?;
    mit_verwalter(tx, &managers).await
}

/// The person with all customers (also those without access), the first customer first.
pub async fn overview(st: &Store, id: u64) -> Result<Person, StoreError> {
    let person = benutzer::benutzer(st, id).await?;
    let member_of = memberships(st, id).await?;
    let mut customers = Vec::new();
    for m in crate::customer::active(st).await? {
        let member = member_of.contains(&m.id);
        customers.push(customer_access(st, id, m, member).await?);
    }
    let mut person = person_of(person, customers);
    if person.blocked {
        person.block = block_of(st, id, None).await?;
    }
    Ok(person)
}

/// The latest block in the audit log, at one customer or at any.
async fn block_of(st: &Store, id: u64, only: Option<u64>) -> Result<Option<Block>, StoreError> {
    // nl-frei: the account is blocked as a whole; a customer's administration only gets its own entries
    let row: Option<(String, Option<String>, NaiveDateTime)> = sqlx::query_as(
        "SELECT a.details, u.name, a.at FROM audit_log a LEFT JOIN users u ON u.id = a.user_id \
         WHERE a.action = 'benutzer.sperren' AND a.object_type = 'user' AND a.object_id = ? \
         AND (? IS NULL OR a.mandant_id = ?) ORDER BY a.id DESC LIMIT 1",
    )
    .bind(id)
    .bind(only)
    .bind(only)
    .fetch_optional(st.pool())
    .await?;
    Ok(row.map(|(reason, by, at)| Block {
        reason: if reason.is_empty() {
            "In der Verwaltung gesperrt".into()
        } else {
            reason
        },
        by,
        at: at.and_utc(),
    }))
}

// ---------------------------------------------------------------- What the page shows

#[derive(Debug, Clone, Serialize)]
pub struct Passkey {
    pub name: String,
    pub created_at: NaiveDateTime,
    pub last_used_at: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SignIn {
    pub passkeys: Vec<Passkey>,
    pub password: bool,
    pub second_step: bool,
    /// An unused setup link and until when it works.
    pub invitation_until: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Session {
    pub device: String,
    pub last_seen: NaiveDateTime,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Devices {
    pub sessions: Vec<Session>,
    /// Devices that skip the sign-in steps for a while.
    pub remembered: i64,
    /// Names of connected assistants.
    pub assistants: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Activity {
    pub at: NaiveDateTime,
    /// Who did it, also without a signed-in person.
    pub who: String,
    pub action: String,
    /// The sentence for people.
    pub text: String,
    pub details: String,
    pub customer: Option<String>,
}

/// What the acting person may do; a reason says why not.
#[derive(Debug, Clone, Default, Serialize)]
pub struct May {
    /// Change name and address, send a setup link, sign out everywhere.
    pub account: Option<String>,
    /// Lock and unlock.
    pub lock: Option<String>,
    /// Take the access to the chosen customer away (only for a customer's administration).
    pub remove: bool,
    pub manages_all: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub person: Person,
    pub customers: Vec<CustomerAccess>,
    /// Only for who manages all newsletters.
    pub groups: Vec<GroupAccess>,
    pub own: bool,
    /// The customer to send lock, unlock and setup link for (`X-Mandant`).
    pub account_customer: u64,
    pub created_by: Option<String>,
    pub sign_in: SignIn,
    pub devices: Devices,
    /// Entries of the audit log about this person, newest first.
    pub activity: Vec<Activity>,
    pub may: May,
}

const OWN: &str =
    "Das ist Ihr eigener Zugang. Name, Adresse und Geräte ändern Sie unter „Mein Konto“.";
const ONLY_MANAGER: &str = "Einzige Person, die Personen verwalten darf.";

/// The page as `actor` may see it; `None`: a local test or the operator, who sees everything. Without the
/// right to manage all customers only members of the chosen customer exist, with that customer alone.
pub async fn page(
    st: &Store,
    id: u64,
    actor: Option<u64>,
    now: DateTime<Utc>,
) -> Result<Page, StoreError> {
    let everything = match actor {
        Some(a) => benutzer::ist_superadmin(st, a).await?,
        None => true,
    };
    let member_of = memberships(st, id).await?;
    if !everything && !member_of.contains(&st.mandant()) {
        return Err(StoreError::NotFound);
    }
    let only = (!everything).then(|| st.mandant());
    let mut person = person_of(benutzer::benutzer(st, id).await?, Vec::new());
    let own = actor == Some(id);
    let account_store = account_store(st, actor, id).await?;

    let mut customers = Vec::new();
    for m in crate::customer::active(st).await? {
        if only.is_some_and(|c| c != m.id) {
            continue;
        }
        let s = st.fuer(m.id);
        let member = member_of.contains(&m.id);
        let mut access = customer_access(st, id, m, member).await?;
        if let Some(a) = actor {
            let roles = benutzer::roles(&s).await?;
            let ids: Vec<u64> = roles.iter().map(|r| r.id).collect();
            let reach = benutzer::reach(&s, a, &[], &ids).await?;
            access.locked = roles
                .into_iter()
                .filter_map(|r| Some((r.name, reach.locked.get(&r.id)?.clone())))
                .collect();
        }
        customers.push(access);
    }
    person.customers = customers.clone();
    if person.blocked {
        person.block = block_of(st, id, only).await?;
    }

    let account = if own {
        Some(OWN.to_string())
    } else {
        match may_edit_account(&account_store, id, actor).await {
            Ok(()) => None,
            Err(StoreError::State(t) | StoreError::Forbidden(t)) => Some(t),
            Err(e) => return Err(e),
        }
    };
    let mut may = May {
        lock: if own {
            Some("Sich selbst kann man nicht sperren.".into())
        } else {
            account.clone()
        },
        manages_all: everything && !own,
        ..May::default()
    };
    if may.lock.is_none() && !person.blocked {
        for m in &member_of {
            if verwalter_ids(&st.fuer(*m)).await? == [id] {
                may.lock = Some(ONLY_MANAGER.into());
            }
        }
    }
    if !everything
        && !own
        && !person.removed
        && let Some(a) = actor
    {
        may.remove =
            benutzer::check_person(st, a, id).await.is_ok() && verwalter_ids(st).await? != [id];
    }
    may.account = account;

    // Who must not change the account does not get to look into it either.
    let open = own || may.account.is_none();
    let created_by = if open {
        sqlx::query_scalar(
            "SELECT c.name FROM users u JOIN users c ON c.id = u.created_by WHERE u.id = ?",
        )
        .bind(id)
        .fetch_optional(st.pool())
        .await?
    } else {
        None
    };
    Ok(Page {
        customers,
        groups: if everything {
            group_access(st, id).await?
        } else {
            Vec::new()
        },
        own,
        account_customer: account_store.mandant(),
        created_by,
        sign_in: if open {
            sign_in(st, id, now).await?
        } else {
            SignIn::default()
        },
        devices: if open {
            devices(st, id, now).await?
        } else {
            Devices::default()
        },
        activity: activity(st, id, only).await?,
        may,
        person,
    })
}

async fn sign_in(st: &Store, id: u64, now: DateTime<Utc>) -> Result<SignIn, StoreError> {
    let (password, second_step): (bool, bool) = sqlx::query_as(
        "SELECT passwort_hash IS NOT NULL, totp_seit IS NOT NULL FROM users WHERE id = ?",
    )
    .bind(id)
    .fetch_one(st.pool())
    .await?;
    let invitation_until = sqlx::query_scalar(
        "SELECT MAX(expires_at) FROM setup_links WHERE user_id = ? AND used_at IS NULL AND expires_at >= ?",
    )
    .bind(id)
    .bind(crate::store::millis(now))
    .fetch_one(st.pool())
    .await?;
    Ok(SignIn {
        passkeys: crate::passkey::liste(st, id)
            .await?
            .into_iter()
            .map(|p| Passkey {
                name: p.name,
                created_at: p.angelegt,
                last_used_at: p.zuletzt,
            })
            .collect(),
        password,
        second_step,
        invitation_until,
    })
}

async fn devices(st: &Store, id: u64, now: DateTime<Utc>) -> Result<Devices, StoreError> {
    let sessions = benutzer::angemeldete_geraete(st, id, 0, now)
        .await?
        .into_iter()
        .map(|s| Session {
            device: s.geraet,
            last_seen: s.zuletzt,
        })
        .collect();
    let remembered =
        sqlx::query_scalar("SELECT COUNT(*) FROM geraete WHERE user_id = ? AND expires_at >= ?")
            .bind(id)
            .bind(crate::store::millis(now))
            .fetch_one(st.pool())
            .await?;
    let assistants = sqlx::query_scalar(
        "SELECT DISTINCT c.name FROM oauth_tokens t JOIN oauth_clients c ON c.id = t.client_id \
         WHERE t.user_id = ? AND t.revoked_at IS NULL AND t.expires_at >= ? ORDER BY c.name",
    )
    .bind(id)
    .bind(crate::store::millis(now))
    .fetch_all(st.pool())
    .await?;
    Ok(Devices {
        sessions,
        remembered,
        assistants,
    })
}

async fn activity(st: &Store, id: u64, only: Option<u64>) -> Result<Vec<Activity>, StoreError> {
    // nl-frei: history of one account; a customer's administration only gets its own entries
    type Row = (
        NaiveDateTime,
        Option<String>,
        String,
        String,
        String,
        Option<String>,
    );
    // ponytail: the newest 200 entries of one person, paging once someone has more
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT a.at, u.name, a.actor, a.action, a.details, m.name FROM audit_log a \
         LEFT JOIN users u ON u.id = a.user_id LEFT JOIN mandanten m ON m.id = a.mandant_id \
         WHERE a.object_type = 'user' AND a.object_id = ? \
         AND (? IS NULL OR a.mandant_id = ?) ORDER BY a.id DESC LIMIT 200",
    )
    .bind(id)
    .bind(only)
    .bind(only)
    .fetch_all(st.pool())
    .await?;
    Ok(rows
        .into_iter()
        .map(|(at, by, way, action, details, customer)| {
            // Roles for a whole group concern no single newsletter, although the log files them under one.
            let customer = customer.filter(|_| !details.starts_with("Newsletter-Gruppe: "));
            let (text, details) = crate::audit::words(&action, "user", &details);
            Activity {
                at,
                who: crate::audit::who(by, &way).0,
                action,
                text,
                details,
                customer,
            }
        })
        .collect())
}

// ---------------------------------------------------------------- Changes to the account

/// The customer whose rules and audit log apply to the account: the chosen one, or for who manages all
/// customers the person's first one if they are not with the chosen one.
pub async fn account_store(st: &Store, actor: Option<u64>, id: u64) -> Result<Store, StoreError> {
    let member_of = memberships(st, id).await?;
    let everything = match actor {
        Some(a) => benutzer::ist_superadmin(st, a).await?,
        None => true,
    };
    Ok(match member_of.first() {
        Some(first) if everything && !member_of.contains(&st.mandant()) => st.fuer(*first),
        _ => st.clone(),
    })
}

/// The same limits as for locking: members of the customer, nobody who may do more than the actor, and
/// people of several customers only for who manages all of them.
async fn may_edit_account(st: &Store, id: u64, actor: Option<u64>) -> Result<(), StoreError> {
    konto_pruefen(st, id, actor).await?;
    let mut conn = st.pool().acquire().await?;
    require_person(&mut conn, st.mandant(), actor, id).await
}

/// Opens a change to someone else's account; the own one is changed under "Mein Konto".
async fn account_change<'a>(
    st: &'a Store,
    id: u64,
    actor: Option<u64>,
) -> Result<(Store, Benutzer, sqlx::Transaction<'a, sqlx::MySql>), StoreError> {
    if actor == Some(id) {
        return Err(StoreError::State(OWN.into()));
    }
    let st_account = account_store(st, actor, id).await?;
    konto_pruefen(&st_account, id, actor).await?;
    let person = benutzer::benutzer(&st_account, id).await?;
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    require_person(&mut tx, st_account.mandant(), actor, id).await?;
    Ok((st_account, person, tx))
}

/// The audit entry of an account change and the commit.
async fn finish(
    mut tx: sqlx::Transaction<'_, sqlx::MySql>,
    st: &Store,
    id: u64,
    (by, way): (Option<u64>, &str),
    (action, details): (&str, &str),
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    protokollieren(
        &mut *tx,
        st.mandant(),
        by,
        way,
        action,
        ("user", Some(id)),
        details,
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn rename(
    st: &Store,
    id: u64,
    name: &str,
    by: Option<u64>,
    way: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let name = name_ok(name)?;
    let (account, _, mut tx) = account_change(st, id, by).await?;
    sqlx::query("UPDATE users SET name = ? WHERE id = ?")
        .bind(name)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    finish(tx, &account, id, (by, way), ("user.rename", ""), now).await
}

/// How much of the statistics the person gets; counts from their next request on. Under the same limits as the name.
pub async fn set_statistics_level(
    st: &Store,
    id: u64,
    level: StatisticsLevel,
    by: Option<u64>,
    way: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    if by == Some(id) {
        return Err(StoreError::State(
            "Die eigenen Statistiken stellt jemand anderes für Sie um.".into(),
        ));
    }
    let (account, _, mut tx) = account_change(st, id, by).await?;
    sqlx::query("UPDATE users SET statistics_level = ? WHERE id = ?")
        .bind(level.key())
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let change = ("user.statistics_level", level.label());
    finish(tx, &account, id, (by, way), change, now).await
}

/// The new sign-in address, checked: for the dialog before the mail and for the change itself.
pub async fn check_email(
    st: &Store,
    id: u64,
    email: &str,
    by: Option<u64>,
) -> Result<(Person, String), StoreError> {
    let email = crate::web::normalize_email(email.trim())
        .ok_or_else(|| StoreError::State("Bitte eine gültige E-Mail-Adresse eingeben.".into()))?;
    if by == Some(id) {
        return Err(StoreError::State(OWN.into()));
    }
    let account = account_store(st, by, id).await?;
    may_edit_account(&account, id, by).await?;
    let person = benutzer::benutzer(&account, id).await?;
    if person.email == email {
        return Err(StoreError::State(
            "Das ist schon die Adresse dieser Person.".into(),
        ));
    }
    let taken: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE email_norm = ? AND id <> ?")
            .bind(crate::store::norm_key(&email))
            .bind(id)
            .fetch_one(st.pool())
            .await?;
    if taken > 0 {
        return Err(StoreError::State(SCHON_DA.into()));
    }
    Ok((person_of(person, Vec::new()), email))
}

/// Sets the sign-in address at once. Setup links, pending changes and remembered devices of the old address
/// no longer count; running sessions stay. Returns the person as before.
pub async fn set_email(
    st: &Store,
    id: u64,
    email: &str,
    by: Option<u64>,
    way: &str,
    now: DateTime<Utc>,
) -> Result<Person, StoreError> {
    let (before, email) = check_email(st, id, email, by).await?;
    let (account, _, mut tx) = account_change(st, id, by).await?;
    sqlx::query("UPDATE users SET email = ? WHERE id = ?")
        .bind(&email)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|e| match e.as_database_error() {
            Some(d) if d.is_unique_violation() => StoreError::State(SCHON_DA.into()),
            _ => e.into(),
        })?;
    crate::anmeldung::offene_wege_schliessen(&mut tx, id).await?;
    crate::anmeldung::alles_vergessen(&mut tx, id).await?;
    finish(tx, &account, id, (by, way), ("user.email", ""), now).await?;
    Ok(before)
}

/// Ends every session, remembered device, pending sign-in and assistant connection.
pub async fn sign_out(
    st: &Store,
    id: u64,
    by: Option<u64>,
    way: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let (account, _, mut tx) = account_change(st, id, by).await?;
    sitzungen_loeschen(&mut *tx, Sitzungen::alle(id)).await?;
    crate::anmeldung::alles_vergessen(&mut tx, id).await?;
    crate::anmeldung::assistenten_trennen(&mut tx, id, now).await?;
    finish(tx, &account, id, (by, way), ("user.sign_out", ""), now).await
}

/// Gives or takes the right to manage all customers; only who has it, and never for oneself, so one remains.
pub async fn set_manages_all(
    st: &Store,
    id: u64,
    on: bool,
    by: Option<u64>,
    way: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    superadmin_gate(st, by).await?;
    if by == Some(id) {
        return Err(StoreError::State(
            "Das Recht, alle Newsletter zu verwalten, ändert jemand anderes für Sie.".into(),
        ));
    }
    let (account, person, mut tx) = account_change(st, id, by).await?;
    let (password, second_step, passkeys): (bool, bool, i64) = sqlx::query_as(
        "SELECT passwort_hash IS NOT NULL, totp_seit IS NOT NULL, \
         (SELECT COUNT(*) FROM passkeys p WHERE p.user_id = u.id) FROM users u WHERE u.id = ? FOR UPDATE",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if on && password && !second_step && passkeys == 0 {
        return Err(StoreError::State(format!(
            "Wer alle Newsletter verwaltet, braucht zum Passwort eine zweite Stufe. {} richtet sie zuerst unter „Mein Konto“ ein oder legt einen Passkey an.",
            person.name
        )));
    }
    if !on && person.kunden == 0 {
        return Err(StoreError::State(format!(
            "Bitte {} zuerst einem Newsletter zuordnen, sonst bliebe kein Zugang.",
            person.name
        )));
    }
    sqlx::query("UPDATE users SET superadmin = ? WHERE id = ?")
        .bind(on)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    // A password session without a second step must not become one that manages everything.
    if on && !second_step {
        sitzungen_loeschen(&mut *tx, Sitzungen::alle(id)).await?;
    }
    let details = if on { "erteilt" } else { "entzogen" };
    finish(
        tx,
        &account,
        id,
        (by, way),
        ("user.manages_all", details),
        now,
    )
    .await
}

#[derive(Debug, Clone)]
pub enum Action {
    Add {
        customer: u64,
        roles: Vec<String>,
    },
    Roles {
        customer: u64,
        roles: Vec<String>,
    },
    /// Roles for every newsletter of a group.
    GroupRoles {
        group: u64,
        roles: Vec<String>,
    },
    /// The last customer stays assigned: removing it blocks the access, only with `block`.
    Remove {
        customer: u64,
        block: bool,
    },
    Unlock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Saved,
    Blocked,
    /// Nothing changed: ask first whether the access shall be blocked.
    LastCustomer(String),
}

impl Outcome {
    pub(crate) fn last_customer(name: &str) -> Self {
        Self::LastCustomer(format!(
            "Das ist der letzte Newsletter von {name}. Ihn zu entfernen sperrt den Zugang: {name} wird sofort \
             abgemeldet und kann sich nicht mehr anmelden. Entsperren geht jederzeit."
        ))
    }
}

/// Customer ids of the person, ascending.
pub(crate) async fn memberships(st: &Store, user_id: u64) -> Result<Vec<u64>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT newsletter_id FROM newsletter_members WHERE user_id = ? ORDER BY newsletter_id",
    )
    .bind(user_id)
    .fetch_all(st.pool())
    .await?)
}

async fn customer_name(st: &Store, id: u64) -> Result<String, StoreError> {
    Ok(st.fuer(id).customer().await?.name)
}

async fn is_member(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    user_id: u64,
    customer: u64,
) -> Result<bool, StoreError> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM newsletter_members WHERE user_id = ? AND newsletter_id = ?",
    )
    .bind(user_id)
    .bind(customer)
    .fetch_one(&mut **tx)
    .await?;
    Ok(n > 0)
}

/// Every change lands in the audit log of the customer concerned. `by` `None` = local test without a person.
pub async fn change(
    st: &Store,
    id: u64,
    action: &Action,
    by: Option<u64>,
    way: &str,
    now: DateTime<Utc>,
) -> Result<Outcome, StoreError> {
    superadmin_gate(st, by).await?;
    let person = benutzer::benutzer(st, id).await?;
    let member_of = memberships(st, id).await?;
    let no_access = |name: &str| format!("{} hat keinen Zugang bei „{name}“.", person.name);
    match action {
        Action::Unlock => {
            let first = member_of.first().ok_or(StoreError::NotFound)?;
            entsperren_als(&st.fuer(*first), id, by, way, now).await?;
        }
        Action::GroupRoles { group, roles } => {
            set_group_roles(st, id, *group, roles, by, way, now).await?;
        }
        Action::Roles { customer, roles } => {
            let name = customer_name(st, *customer).await?;
            if !member_of.contains(customer) {
                return Err(StoreError::State(no_access(&name)));
            }
            let r: Vec<&str> = roles.iter().map(String::as_str).collect();
            set_person_roles_as(&st.fuer(*customer), id, &r, by, way, now).await?;
        }
        Action::Remove { customer, block } if member_of == [*customer] => {
            let name = customer_name(st, *customer).await?;
            require_no_group_access(st, id, *customer).await?;
            if person.gesperrt {
                return Err(StoreError::State("Der Zugang ist schon gesperrt.".into()));
            }
            if by == Some(id) {
                return Err(StoreError::State(SELBST.into()));
            }
            // Who manages all customers needs no assignment and keeps the access.
            if !person.superadmin {
                if !block {
                    return Ok(Outcome::last_customer(&person.name));
                }
                let reason = format!("Letzter Newsletter entfernt: {name}");
                sperren_als(&st.fuer(*customer), id, by, (way, &reason), now).await?;
                return Ok(Outcome::Blocked);
            }
            remove(st, *customer, &name, id, by, way, now).await?;
        }
        Action::Add { customer, roles } => {
            let name = customer_name(st, *customer).await?;
            let mut tx = st.pool().begin().await?;
            riegel(&mut tx).await?;
            if is_member(&mut tx, id, *customer).await? {
                return Err(StoreError::State(format!(
                    "{} hat schon Zugang bei „{name}“.",
                    person.name
                )));
            }
            let r: Vec<&str> = roles.iter().map(String::as_str).collect();
            membership(&mut tx, *customer, id, &r).await?;
            let mut details = format!("Newsletter: {name}");
            if !r.is_empty() {
                details.push_str(&format!("; Rollen: {}", r.join(", ")));
            }
            protokollieren(
                &mut *tx,
                *customer,
                by,
                way,
                "benutzer.kunde_hinzu",
                ("user", Some(id)),
                &details,
                now,
            )
            .await?;
            tx.commit().await?;
        }
        Action::Remove { customer, .. } => {
            let name = customer_name(st, *customer).await?;
            if !member_of.contains(customer) {
                return Err(StoreError::State(no_access(&name)));
            }
            require_no_group_access(st, id, *customer).await?;
            remove(st, *customer, &name, id, by, way, now).await?;
        }
    }
    Ok(Outcome::Saved)
}

/// Takes one membership away; also the removal by the administration of that customer.
pub(crate) async fn remove(
    st: &Store,
    customer: u64,
    name: &str,
    user_id: u64,
    by: Option<u64>,
    way: &str,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let mut tx = st.pool().begin().await?;
    riegel(&mut tx).await?;
    require_person(&mut tx, customer, by, user_id).await?;
    let managers = verwalter_zahl(&mut tx, customer).await?;
    // Roles there first, then the membership.
    membership(&mut tx, customer, user_id, &[]).await?;
    sqlx::query("DELETE FROM mandant_mitglieder WHERE user_id = ? AND mandant_id = ?")
        .bind(user_id)
        .bind(customer)
        .execute(&mut *tx)
        .await?;
    protokollieren(
        &mut *tx,
        customer,
        by,
        way,
        "benutzer.kunde_entfernt",
        ("user", Some(user_id)),
        &format!("Newsletter: {name}"),
        now,
    )
    .await?;
    mit_verwalter(tx, &[(customer, managers)])
        .await
        .map_err(|e| match e {
            StoreError::State(_) => StoreError::State(LETZTER.into()),
            e => e,
        })
}
