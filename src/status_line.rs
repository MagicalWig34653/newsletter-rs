//! The status line of the signup protection ("Sicherheitsprüfung abgeschlossen.", card 4E74AE45): hidden unless the
//! newsletter or one of its embeds (the signup page, a form) says otherwise. Errors of the check show in any case.
//! The widget asks for the value when it loads (`status_line.js`), so no embed code changes.

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::signup_guard::SaveError;
use crate::store::{Store, StoreError};

const SIGNUP_PAGE: &str = "signup_page";

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    /// `signup_page`, or the name or number of a form; without it the value of the newsletter.
    #[serde(default)]
    pub embed: Option<String>,
    /// `visible`, `hidden`, or `default` for an embed that follows the newsletter.
    pub value: String,
}

fn name(visible: bool) -> &'static str {
    if visible { "visible" } else { "hidden" }
}

fn embed(own: Option<bool>, newsletter: bool) -> (&'static str, &'static str) {
    (own.map_or("default", name), name(own.unwrap_or(newsletter)))
}

/// The newsletter's value and the signup page's own one; without a row nothing was ever set.
async fn settings(st: &Store) -> Result<(bool, Option<bool>), StoreError> {
    let row: Option<(bool, Option<bool>)> = sqlx::query_as(
        "SELECT status_line_visible, signup_page_status_line FROM signup_guard_settings WHERE mandant_id = ?",
    )
    .bind(st.mandant())
    .fetch_optional(st.pool())
    .await?;
    Ok(row.unwrap_or_default())
}

async fn form_values(st: &Store) -> Result<Vec<(u64, String, Option<bool>)>, StoreError> {
    Ok(sqlx::query_as(
        "SELECT id, name, status_line_visible FROM optin_ways WHERE mandant_id = ? ORDER BY name",
    )
    .bind(st.mandant())
    .fetch_all(st.pool())
    .await?)
}

/// Every value of the newsletter `st` is scoped to, as the API and the assistant show it.
pub async fn overview(st: &Store) -> Result<Value, StoreError> {
    let (newsletter, page) = settings(st).await?;
    let (value, effective) = embed(page, newsletter);
    let forms: Vec<Value> = form_values(st)
        .await?
        .into_iter()
        .map(|(id, form, own)| {
            let (value, effective) = embed(own, newsletter);
            json!({"id": id, "name": form, "value": value, "effective": effective})
        })
        .collect();
    Ok(json!({
        "value": name(newsletter),
        "signup_page": {"value": value, "effective": effective},
        "forms": forms,
    }))
}

pub async fn on_signup_page(st: &Store) -> Result<bool, StoreError> {
    let (newsletter, page) = settings(st).await?;
    Ok(page.unwrap_or(newsletter))
}

/// Public: the widget of a form asks with the form's public id. An unknown one stays hidden.
pub async fn on_form(st: &Store, public_id: &str) -> Result<bool, StoreError> {
    let visible: Option<i64> = sqlx::query_scalar(
        "SELECT CAST(COALESCE(w.status_line_visible, s.status_line_visible, 0) AS SIGNED) FROM optin_ways w \
         LEFT JOIN signup_guard_settings s ON s.mandant_id = w.mandant_id WHERE w.public_id = ?",
    )
    .bind(public_id)
    .fetch_optional(st.pool())
    .await?;
    Ok(visible == Some(1))
}

/// Saves one value for the newsletter `st` is scoped to. `by`: who saves and how (`web`, `mcp`).
pub async fn save(
    st: &Store,
    change: &Change,
    by: (Option<u64>, &str),
    now: DateTime<Utc>,
) -> Result<(), SaveError> {
    let invalid = |text: &str| SaveError::Invalid(text.into());
    let value = match change.value.as_str() {
        "visible" => Some(true),
        "hidden" => Some(false),
        "default" if change.embed.is_some() => None,
        _ => {
            return Err(invalid(
                "Bitte „sichtbar“ (visible) oder „versteckt“ (hidden) wählen; bei einer Einbindung geht auch \
                 „wie beim Newsletter“ (default).",
            ));
        }
    };
    let place = match change.embed.as_deref().map(str::trim) {
        None => {
            sqlx::query(
                "INSERT INTO signup_guard_settings (mandant_id, status_line_visible, updated_at) VALUES (?, ?, ?) \
                 ON DUPLICATE KEY UPDATE status_line_visible = VALUES(status_line_visible), updated_at = VALUES(updated_at)",
            )
            .bind(st.mandant())
            .bind(value)
            .bind(now)
            .execute(st.pool())
            .await
            .map_err(StoreError::from)?;
            "Newsletter".to_string()
        }
        Some(SIGNUP_PAGE) => {
            sqlx::query(
                "INSERT INTO signup_guard_settings (mandant_id, signup_page_status_line, updated_at) VALUES (?, ?, ?) \
                 ON DUPLICATE KEY UPDATE signup_page_status_line = VALUES(signup_page_status_line), updated_at = VALUES(updated_at)",
            )
            .bind(st.mandant())
            .bind(value)
            .bind(now)
            .execute(st.pool())
            .await
            .map_err(StoreError::from)?;
            "Anmeldeseite".to_string()
        }
        Some(wanted) => {
            let form = match st.way_find(wanted).await {
                Ok(form) => form,
                Err(StoreError::NotFound) => return Err(invalid("Dieses Formular gibt es nicht.")),
                Err(e) => return Err(e.into()),
            };
            sqlx::query(
                "UPDATE optin_ways SET status_line_visible = ? WHERE id = ? AND mandant_id = ?",
            )
            .bind(value)
            .bind(form.id)
            .bind(st.mandant())
            .execute(st.pool())
            .await
            .map_err(StoreError::from)?;
            format!("Formular {}", form.name)
        }
    };
    let shown = match value {
        Some(true) => "sichtbar",
        Some(false) => "versteckt",
        None => "wie beim Newsletter",
    };
    crate::benutzer::protokollieren(
        st.pool(),
        st.mandant(),
        by.0,
        by.1,
        "signup_protection.save",
        ("mandant", Some(st.mandant())),
        &format!("Statuszeile {shown} ({place})"),
        now,
    )
    .await?;
    Ok(())
}
