//! Rejections of the signup protection broken down by website, form and step (card 3D2D4F65): the rows in the
//! database and the view the settings page and the assistant share. Only a host name, a form id, a reason and a number
//! per day are kept.

use std::collections::{BTreeMap, BTreeSet};

use chrono::DateTime;
use serde_json::{Value, json};
use verification::{OTHER, RejectedCount, RejectionStep};

use crate::store::{Store, StoreError};

/// Distinct website names kept per newsletter and day; the rest is counted together as [`OTHER`].
pub const HOSTS_PER_DAY: usize = 20;

fn signed(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

/// The host name an `Origin` header names, as the core keeps it: empty if no web page named itself, [`OTHER`] for
/// anything that is not a short, plain host name (an IP address included).
pub fn host_of_origin(origin: Option<&str>) -> String {
    let Some(rest) = origin.and_then(|o| {
        o.strip_prefix("https://")
            .or_else(|| o.strip_prefix("http://"))
    }) else {
        return String::new();
    };
    let (host, port) = rest.split_once(':').unwrap_or((rest, ""));
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-._".contains(&b);
    if rest.is_empty() {
        String::new()
    } else if host.is_empty()
        || host.len() > 100
        || !host.bytes().all(plain)
        || !port.bytes().all(|b| b.is_ascii_digit())
        || host.parse::<std::net::IpAddr>().is_ok()
    {
        OTHER.into()
    } else {
        host
    }
}

/// `c7` of `c7-forms`: the newsletter a way belongs to.
fn newsletter_of(integration: &str) -> &str {
    integration.split_once('-').map_or(integration, |(c, _)| c)
}

/// Adds the rows up with the stored ones. A website name that would be one too many for its newsletter and day is
/// counted under [`OTHER`].
pub async fn add(st: &Store, rows: &[RejectedCount]) -> Result<(), sqlx::Error> {
    let mut known: BTreeMap<(String, u64), BTreeSet<String>> = BTreeMap::new();
    let mut tx = st.pool().begin().await?;
    for row in rows {
        let mut hostname = row.hostname.as_str();
        if !hostname.is_empty() && hostname != OTHER {
            let newsletter = newsletter_of(&row.integration).to_string();
            let names = match known.entry((newsletter, row.day)) {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => {
                    let stored: Vec<String> = sqlx::query_scalar(
                        "SELECT DISTINCT hostname FROM signup_guard_rejections \
                         WHERE day = ? AND integration LIKE ? AND hostname NOT IN ('', '*')",
                    )
                    .bind(signed(row.day))
                    .bind(format!("{}-%", e.key().0))
                    .fetch_all(&mut *tx)
                    .await?;
                    e.insert(stored.into_iter().collect())
                }
            };
            if names.contains(hostname) || names.len() < HOSTS_PER_DAY {
                names.insert(hostname.to_string());
            } else {
                hostname = OTHER;
            }
        }
        sqlx::query(
            "INSERT INTO signup_guard_rejections (day, integration, hostname, form, step, reason, count) \
             VALUES (?, ?, ?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE count = count + VALUES(count)",
        )
        .bind(signed(row.day))
        .bind(&row.integration)
        .bind(hostname)
        .bind(&row.form)
        .bind(row.step.key())
        .bind(&row.reason)
        .bind(signed(row.count))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

/// The stored rows whose day starts in `from_ms..to_ms`.
pub async fn read(st: &Store, from_ms: u64, to_ms: u64) -> Result<Vec<RejectedCount>, sqlx::Error> {
    let rows: Vec<(i64, String, String, String, String, String, i64)> = sqlx::query_as(
        "SELECT CAST(day AS SIGNED), integration, hostname, form, step, reason, CAST(count AS SIGNED) \
         FROM signup_guard_rejections WHERE day >= ? AND day < ?",
    )
    .bind(signed(from_ms))
    .bind(signed(to_ms))
    .fetch_all(st.pool())
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(day, integration, hostname, form, step, reason, count)| {
            Some(RejectedCount {
                integration,
                day: u64::try_from(day).ok()?,
                hostname,
                form,
                step: RejectionStep::from_key(&step)?,
                reason,
                count: u64::try_from(count).ok()?,
            })
        })
        .collect())
}

pub async fn forget(st: &Store, before_ms: u64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM signup_guard_rejections WHERE day < ?")
        .bind(signed(before_ms))
        .execute(st.pool())
        .await?;
    Ok(())
}

/// The name of the form a row belongs to. An id that no form of the newsletter has is never shown: it can be made up.
fn form_label(way: &str, form: &str, names: &BTreeMap<String, String>) -> String {
    match way {
        "system" => "Anmeldeseite, Systemadresse".into(),
        "domain" => "Anmeldeseite, eigene Domain".into(),
        _ => match form {
            "" => "Formular nicht bekannt (alter Code)".into(),
            OTHER => "verschiedene".into(),
            id => names
                .get(id)
                .cloned()
                .unwrap_or_else(|| "Unbekanntes Formular".into()),
        },
    }
}

#[derive(Default)]
struct Site {
    count: u64,
    last_day: u64,
    /// Somebody was turned away on a form of the website, which allowing the website helps with.
    on_forms: bool,
    rows: BTreeMap<(String, RejectionStep), u64>,
}

/// The names of the newsletter's forms by their public id.
pub async fn form_names(st: &Store, customer: u64) -> Result<BTreeMap<String, String>, StoreError> {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT public_id, name FROM optin_ways WHERE mandant_id = ?")
            .bind(customer)
            .fetch_all(st.pool())
            .await?;
    Ok(rows.into_iter().collect())
}

/// Per reason: the websites (most rejections first, the collected rest last), each with form, step and number.
/// `rows` holds only the rows of one newsletter. `form_hosts`: the websites that are allowed already.
pub fn view(
    rows: &[RejectedCount],
    names: &BTreeMap<String, String>,
    form_hosts: &[String],
) -> BTreeMap<String, Value> {
    let mut reasons: BTreeMap<&str, BTreeMap<&str, Site>> = BTreeMap::new();
    for row in rows {
        let way = row.integration.split_once('-').map_or("", |(_, way)| way);
        let site = reasons
            .entry(&row.reason)
            .or_default()
            .entry(&row.hostname)
            .or_default();
        site.count += row.count;
        site.last_day = site.last_day.max(row.day);
        site.on_forms |= way == "forms";
        *site
            .rows
            .entry((form_label(way, &row.form, names), row.step))
            .or_default() += row.count;
    }
    reasons
        .into_iter()
        .map(|(reason, sites)| {
            let total: u64 = sites.values().map(|s| s.count).sum();
            let mut sites: Vec<(&str, Site)> = sites.into_iter().collect();
            sites.sort_by(|a, b| {
                (a.0 == OTHER)
                    .cmp(&(b.0 == OTHER))
                    .then(b.1.count.cmp(&a.1.count))
                    .then(a.0.cmp(b.0))
            });
            let sites: Vec<Value> = sites
                .into_iter()
                .map(|(hostname, site)| {
                    let allowed = form_hosts.iter().any(|h| h == hostname);
                    let allowable = reason == "bad_origin"
                        && site.on_forms
                        && !allowed
                        && crate::signup_guard::normalize_form_host(hostname)
                            .is_ok_and(|h| h == hostname);
                    let last_day = DateTime::from_timestamp_millis(signed(site.last_day))
                        .map(|d| d.format("%Y-%m-%d").to_string())
                        .unwrap_or_default();
                    let mut rows: Vec<_> = site.rows.into_iter().collect();
                    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                    let rows: Vec<Value> = rows
                        .into_iter()
                        .map(|((form, step), count)| {
                            json!({"form": form, "step": step.key(), "count": count})
                        })
                        .collect();
                    json!({"hostname": hostname, "count": site.count, "last_day": last_day,
                           "allowed": allowed, "allowable": allowable, "rows": rows})
                })
                .collect();
            (reason.to_string(), json!({"total": total, "sites": sites}))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::host_of_origin;

    #[test]
    fn only_a_plain_host_name_is_kept() {
        for (origin, kept) in [
            (Some("https://Www.Example.test:8443"), "www.example.test"),
            (Some("http://example.test."), "example.test"),
            (Some("https://192.0.2.1"), "*"),
            (Some("https://[2001:db8::1]"), "*"),
            (Some("https://example.test/path?q=1"), "*"),
            (Some("https://a@example.test"), "*"),
            (Some("null"), ""),
            (None, ""),
        ] {
            assert_eq!(host_of_origin(origin), kept, "{origin:?}");
        }
    }
}
