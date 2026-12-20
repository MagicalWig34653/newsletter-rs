//! The page per person: all customers with their groups; add, remove, change groups, unlock. Moving a person to
//! another customer is [`crate::assign`]. Only for who manages all customers.

use crate::assign::superadmin_gate;
use crate::benutzer::{
    self, Benutzer, LETZTER, SELBST, entsperren_als, gruppen_setzen_als, mit_verwalter,
    mitgliedschaft, protokollieren, require_person, riegel, sperren_als, verwalter_zahl,
};
use crate::store::{Store, StoreError};
use chrono::{DateTime, Utc};
use serde::Serialize;

/// One customer as seen by a person.
#[derive(Debug, Clone, Serialize)]
pub struct CustomerAccess {
    pub id: u64,
    pub name: String,
    pub member: bool,
    /// All groups of the customer, by name.
    pub groups: Vec<String>,
    /// The person's groups there.
    pub selected: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Person {
    pub id: u64,
    pub email: String,
    pub name: String,
    pub blocked: bool,
    /// Has set up a sign-in (otherwise the invitation is still open).
    pub set_up: bool,
    pub manages_all: bool,
    pub customers: Vec<CustomerAccess>,
}

fn person_of(p: Benutzer, customers: Vec<CustomerAccess>) -> Person {
    Person {
        id: p.id,
        email: p.email,
        name: p.name,
        blocked: p.gesperrt,
        set_up: p.eingerichtet,
        manages_all: p.superadmin,
        customers,
    }
}

/// The person with all customers (also those without access), the first customer first.
pub async fn overview(st: &Store, id: u64) -> Result<Person, StoreError> {
    let person = benutzer::benutzer(st, id).await?;
    let member_of = memberships(st, id).await?;
    let mut customers = Vec::new();
    for m in crate::mandanten::liste(st).await? {
        let s = st.fuer(m.id);
        customers.push(CustomerAccess {
            id: m.id,
            member: member_of.contains(&m.id),
            groups: benutzer::gruppen(&s)
                .await?
                .into_iter()
                .map(|g| g.name)
                .collect(),
            selected: benutzer::benutzer(&s, id).await?.gruppen,
            name: m.name,
        });
    }
    Ok(person_of(person, customers))
}

#[derive(Debug, Clone)]
pub enum Action {
    Add {
        customer: u64,
        groups: Vec<String>,
    },
    Groups {
        customer: u64,
        groups: Vec<String>,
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

/// Customer ids of the person, ascending.
async fn memberships(st: &Store, user_id: u64) -> Result<Vec<u64>, StoreError> {
    Ok(sqlx::query_scalar(
        "SELECT mandant_id FROM mandant_mitglieder WHERE user_id = ? ORDER BY mandant_id",
    )
    .bind(user_id)
    .fetch_all(st.pool())
    .await?)
}

async fn customer_name(st: &Store, id: u64) -> Result<String, StoreError> {
    Ok(st.fuer(id).kunde().await?.name)
}

async fn is_member(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    user_id: u64,
    customer: u64,
) -> Result<bool, StoreError> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM mandant_mitglieder WHERE user_id = ? AND mandant_id = ?",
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
        Action::Groups { customer, groups } => {
            let name = customer_name(st, *customer).await?;
            if !member_of.contains(customer) {
                return Err(StoreError::State(no_access(&name)));
            }
            if groups.is_empty() {
                return Err(StoreError::State(
                    "Bitte mindestens eine Gruppe wählen oder den Kunden entfernen.".into(),
                ));
            }
            let g: Vec<&str> = groups.iter().map(String::as_str).collect();
            gruppen_setzen_als(&st.fuer(*customer), id, &g, by, way, now).await?;
        }
        Action::Remove { customer, block } if member_of == [*customer] => {
            let name = customer_name(st, *customer).await?;
            if person.gesperrt {
                return Err(StoreError::State("Der Zugang ist schon gesperrt.".into()));
            }
            if by == Some(id) {
                return Err(StoreError::State(SELBST.into()));
            }
            // Who manages all customers needs no assignment and keeps the access.
            if !person.superadmin {
                if !block {
                    return Ok(Outcome::LastCustomer(format!(
                        "Das ist der letzte Kunde von {}. Ihn zu entfernen sperrt den Zugang.",
                        person.name
                    )));
                }
                let reason = format!("Letzter Kunde entfernt: {name}");
                sperren_als(&st.fuer(*customer), id, by, (way, &reason), now).await?;
                return Ok(Outcome::Blocked);
            }
            remove(st, *customer, &name, id, by, way, now).await?;
        }
        Action::Add { customer, groups } => {
            let name = customer_name(st, *customer).await?;
            let mut tx = st.pool().begin().await?;
            riegel(&mut tx).await?;
            if is_member(&mut tx, id, *customer).await? {
                return Err(StoreError::State(format!(
                    "{} hat schon Zugang bei „{name}“.",
                    person.name
                )));
            }
            let g: Vec<&str> = groups.iter().map(String::as_str).collect();
            mitgliedschaft(&mut tx, *customer, id, &g).await?;
            let mut details = format!("Kunde: {name}");
            if !g.is_empty() {
                details.push_str(&format!("; Gruppen: {}", g.join(", ")));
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
    // Groups there first, then the membership.
    mitgliedschaft(&mut tx, customer, user_id, &[]).await?;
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
        &format!("Kunde: {name}"),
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
