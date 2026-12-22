//! Preflight before access moves to roles (docs/konzept/newsletter-list.md, „Umstellung des Bestands“): every
//! newsletter has at most one inner list and nobody is only preregistered. It reads the old tables only, so it runs
//! against the database of the previous version, and it changes nothing. The report holds numbers, no addresses.

use sqlx::MySqlPool;
use std::fmt::Write;

/// What the preflight counted for one newsletter (the former customer).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct NewsletterCheck {
    pub name: String,
    pub inner_lists: i64,
    pub preregistered_only: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Preflight {
    /// The roles conversion has run: nothing left to check.
    pub converted: bool,
    pub newsletters: Vec<NewsletterCheck>,
}

/// Counts per newsletter. A database without the old tables has nothing to convert and passes.
pub async fn run(pool: &MySqlPool) -> Result<Preflight, sqlx::Error> {
    // After the conversion „only preregistered“ is normal; update.sh runs this before every update.
    if crate::access_conversion::done(pool).await? {
        return Ok(Preflight {
            converted: true,
            ..Preflight::default()
        });
    }
    let tables: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = DATABASE() \
         AND table_name IN ('mandanten', 'newsletters', 'contacts')",
    )
    .fetch_one(pool)
    .await?;
    if tables < 3 {
        return Ok(Preflight::default());
    }
    let newsletters = sqlx::query_as(
        // nl-frei: Systemlauf: check before the conversion, counts per newsletter only
        "SELECT m.name, (SELECT COUNT(*) FROM newsletters n WHERE n.mandant_id = m.id) AS inner_lists, \
         (SELECT COUNT(*) FROM contacts c WHERE c.mandant_id = m.id AND c.status = 'ohne') AS preregistered_only \
         FROM mandanten m ORDER BY m.id",
    )
    .fetch_all(pool)
    .await?;
    Ok(Preflight {
        converted: false,
        newsletters,
    })
}

impl Preflight {
    /// What has to be cleared up first, one sentence per finding.
    pub fn findings(&self) -> Vec<String> {
        let mut out = Vec::new();
        for n in &self.newsletters {
            // None at all is fine: the program creates the list on start.
            if n.inner_lists > 1 {
                out.push(format!(
                    "{}: die inneren Listen zu einer zusammenlegen.",
                    n.name
                ));
            }
            if n.preregistered_only > 0 {
                out.push(format!(
                    "{}: die {} Vorgemerkten bestätigen lassen oder löschen.",
                    n.name, n.preregistered_only
                ));
            }
        }
        out
    }

    pub fn passes(&self) -> bool {
        self.findings().is_empty()
    }

    /// The report for the operator, in German.
    pub fn report(&self) -> String {
        if self.converted {
            return "Vorprüfung: Die Umstellung auf Rollen ist schon gelaufen, es ist nichts zu klären."
                .into();
        }
        let mut out = String::from("Vorprüfung der Umstellung auf Rollen (ändert nichts):\n");
        for n in &self.newsletters {
            let lists = if n.inner_lists == 1 {
                "innere Liste"
            } else {
                "innere Listen"
            };
            let _ = writeln!(
                out,
                "  {}: {} {lists}, {} nur vorgemerkt",
                n.name, n.inner_lists, n.preregistered_only
            );
        }
        let findings = self.findings();
        if findings.is_empty() {
            out.push_str("Die Umstellung kann laufen.");
        } else {
            out.push_str(
                "Die Umstellung läuft nicht, es wurde nichts geändert. Vorher zu klären (mit der bisherigen Version):\n",
            );
            for f in findings {
                let _ = writeln!(out, "  - {f}");
            }
        }
        out
    }
}
