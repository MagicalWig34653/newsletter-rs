use super::{Ergebnis, Server};
use crate::{
    benutzer::{StatisticsLevel, statistics_level},
    rechte::{Umfang, Zugriff},
    verwaltung::{Range, overview_counts, overview_series_data},
};
use serde_json::{Value, json};

impl Server {
    /// The numbers of the overview and the series behind its three charts, the same as the administration shows.
    pub(super) async fn overview(
        &self,
        args: &Value,
        scope: &Umfang,
        rights: &Zugriff,
        user: Option<u64>,
    ) -> Ergebnis {
        let range = Range::parse(args["range"].as_str().unwrap_or("30d"))
            .ok_or("Der Zeitraum ist 30d, 12m oder all.")?;
        let failed = |_| "Die Übersicht konnte nicht geladen werden.".to_string();
        let counts = overview_counts(&self.store, scope).await.map_err(failed)?;
        let sends = rights
            .hat("versand.lesen")
            .then(|| rights.umfang("versand.lesen"));
        let series = overview_series_data(
            &self.store,
            scope,
            sends.as_ref(),
            range,
            chrono::Utc::now(),
        )
        .await
        .map_err(failed)?;
        let level = statistics_level(&self.store, user).await.map_err(failed)?;
        let series = serde_json::to_value(&series).map_err(|e| e.to_string())?;
        let mut text = format!(
            "{} angemeldet, {} unbestätigt, {} abgemeldet, {} unzustellbar.",
            counts.subscribed, counts.pending, counts.unsubscribed, counts.undeliverable
        );
        let points = series["subscribers"]
            .as_array()
            .filter(|_| level == StatisticsLevel::Detailed)
            .map_or(&[][..], Vec::as_slice);
        if let (Some(first), Some(last)) = (points.first(), points.last()) {
            text.push_str(&format!(
                " Angemeldete von {} bis {}: {} auf {}.",
                first["date"].as_str().unwrap_or_default(),
                last["date"].as_str().unwrap_or_default(),
                first["value"],
                last["value"]
            ));
        } else if level == StatisticsLevel::Detailed {
            text.push_str(" Noch keine Angemeldeten im Verlauf.");
        }
        let total = |key: &str| -> i64 {
            series["changes"]
                .as_array()
                .map_or(0, |rows| rows.iter().filter_map(|p| p[key].as_i64()).sum())
        };
        let (signups, unsubscribes) = (total("signups"), total("unsubscribes"));
        text.push_str(&format!(
            " Neue Anmeldungen: {signups}, Abmeldungen: {unsubscribes}."
        ));
        let sends = series["sends"].as_array().map(Vec::len);
        if let Some(sends) = sends {
            text.push_str(&format!(" {sends} Versände im Zeitraum."));
        }
        let mut data = json!({"level": level.key(), "counts": counts});
        match level {
            StatisticsLevel::Detailed => data["series"] = series,
            StatisticsLevel::Simple => {
                data["totals"] = json!({"range": series["range"], "signups": signups,
                                        "unsubscribes": unsubscribes, "sends": sends});
            }
        }
        Ok((text, data))
    }
}

pub(super) fn tool() -> Value {
    json!({
        "name": "overview",
        "title": "Übersicht mit Zahlen und Verläufen",
        "description": "Die Zahlen der Übersicht (angemeldet, unbestätigt, abgemeldet, entfernt, unzustellbar) und die Reihen der drei Diagramme: Angemeldete über die Zeit, neue Anmeldungen und Abmeldungen je Tag (30d) bzw. Monat (12m, all), die letzten Versände mit zugestellt und gescheitert (nur mit Recht für Versände). Die Reihen gibt es nur für Personen mit den Statistiken „Einfach und ausführlich“; bei „Einfach“ kommen statt der Reihen die Summen des Zeitraums. Tage und Monate in UTC.",
        "inputSchema": {"type": "object", "properties": {
            "newsletter": {"type": "string", "description": "Name des Newsletters (siehe newsletters)"},
            "range": {"type": "string", "enum": ["30d", "12m", "all"], "description": "Zeitraum, Standard 30d"}
        }},
        "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
    })
}
