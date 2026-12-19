//! Seite je Person (nur Superadmins): alle Kunden mit Gruppen; hinzufügen, entfernen, verschieben, entsperren.
//! Unabhängig vom gewählten Kunden; was passiert, entscheidet [`crate::benutzer::kunde_aendern`].

use super::*;
use crate::benutzer::{KundenAktion, KundenErgebnis};

pub(super) async fn lesen(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = match superadmin(&a, &h, false).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    match benutzer::kunden_uebersicht(&a.o.store, id).await {
        Ok((p, kunden)) => ok(json!({"person": p, "kunden": kunden, "ich": s.benutzer.id})),
        Err(e) => store_fehler("Person lesen", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Wunsch {
    aktion: String,
    kunde: u64,
    nach: u64,
    gruppen: Vec<String>,
    sperren: bool,
}

pub(super) async fn aendern(
    State(a): St,
    h: HeaderMap,
    Path(id): Path<u64>,
    body: Bytes,
) -> Response {
    let s = match superadmin(&a, &h, true).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    bestaetigt!(
        a,
        s,
        "Sie ändern, bei welchen Kunden eine Person Zugang hat."
    );
    let b: Wunsch = koerper!(body);
    let (kunde, gruppen) = (b.kunde, b.gruppen);
    // Bei welchem Kunden die Person neu dazukommt (dorther geht der Hinweis).
    let (aktion, neu) = match b.aktion.as_str() {
        "hinzufuegen" => (KundenAktion::Hinzufuegen { kunde, gruppen }, Some(kunde)),
        "gruppen" => (KundenAktion::Gruppen { kunde, gruppen }, None),
        "entfernen" => (
            KundenAktion::Entfernen {
                kunde,
                sperren: b.sperren,
            },
            None,
        ),
        "verschieben" => (
            KundenAktion::Verschieben {
                kunde,
                nach: b.nach,
                gruppen,
            },
            Some(b.nach),
        ),
        "entsperren" => (KundenAktion::Entsperren, None),
        _ => return fehler(StatusCode::BAD_REQUEST, "Die Anfrage ist ungültig."),
    };
    // Wie beim Verbinden eines Kontos: Wer neu Zugang bekommt, erfährt es per Mail, vorher die Rückfrage.
    // Ohne Mailserver dort oder bei gesperrtem Zugang geht keine raus.
    let mut hinweis = None;
    if let Some(m) = neu {
        let (person, kunden) = match benutzer::kunden_uebersicht(&a.o.store, id).await {
            Ok(v) => v,
            Err(e) => return store_fehler("Person lesen", e),
        };
        let ziel = format!("{id}:{m}");
        match kunden.iter().find(|k| k.id == m) {
            Some(k) if !k.mitglied && !person.gesperrt => {
                let ms = match a.o.store.mailserver_standard(m).await {
                    Ok(ms) => ms,
                    Err(e) => return failure("Mailserver lesen", e),
                };
                if let Some(ms) = ms {
                    let klick = mail_frage!(
                        a,
                        s,
                        h,
                        "kunde",
                        ziel,
                        MailFrage {
                            was: "Hinweis",
                            inhalt: format!(
                                "Ein Hinweis, dass die Person jetzt auch bei {} Zugang hat.",
                                k.name
                            ),
                            an: person.email.clone(),
                            betreff: zugang_betreff(&ms.absender_name),
                            absender: MailFrage::absender_von(&ms),
                            gueltig: None,
                            hinweis: Some("Kein neuer Link; angemeldet wird wie bisher.".into()),
                            knopf: "Speichern und E-Mail senden",
                        }
                    );
                    let mail = zugang_mail(&ms.absender_name, &person.email, &a.o.public_url);
                    hinweis = Some((klick, ms, mail));
                }
            }
            _ => {
                if let Some(r) = a
                    .mail_klicks
                    .doppelt(&h, s.benutzer.id, s.mandant, "kunde", &ziel)
                {
                    return r;
                }
            }
        }
    }
    let now = (a.o.clock)();
    match benutzer::kunde_aendern(&a.o.store, id, &aktion, Some(s.benutzer.id), "web", now).await {
        Ok(KundenErgebnis::Gespeichert) => {
            let mail = hinweis.is_some();
            if let Some((klick, ms, m)) = hinweis {
                klick.fertig();
                a.outbox.send("Einladung", ms, m);
            }
            ok(json!({"ergebnis": "gespeichert", "mail": mail}))
        }
        Ok(KundenErgebnis::Gesperrt) => ok(json!({"ergebnis": "gesperrt", "mail": false})),
        Ok(KundenErgebnis::LetzterKunde(t)) => api(
            StatusCode::CONFLICT,
            json!({"fehler": t, "letzter_kunde": true}),
        ),
        Err(e) => store_fehler("Kunden der Person ändern", e),
    }
}
