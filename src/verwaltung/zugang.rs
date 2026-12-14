//! Wege der Anmeldung mit Passwort, Mail-Code, zweiter Stufe und gemerkten Geräten (Karte CE6D8F74).
//! Sperre und Sitzung sind dieselben wie beim Passkey (übergeordnetes Modul).

use super::*;
use crate::anmeldung;
use crate::hilfe::sha256_hex;
use crate::sperre::Versuch;

const GERAET_COOKIE: &str = "nl_geraet";
/// Höchstens so viele Geräte-Kennungen im Cookie (gemeinsam genutzter Rechner).
const GERAETE_IM_COOKIE: usize = 5;

/// Gleiche Antwort für unbekannte Adresse, falsches Passwort und gesperrten Zugang.
pub(crate) const FALSCH: &str =
    "Anmeldung fehlgeschlagen. Bitte E-Mail und Passwort prüfen oder „Passwort vergessen“ wählen.";
pub(crate) const CODE_FALSCH: &str = "Der Code stimmt nicht oder ist abgelaufen. Nach fünf Versuchen oder zehn Minuten bitte neu anmelden.";
pub(crate) const NUR_ZWEITE_STUFE: &str = "Für Ihren Zugang geht das Passwort nur zusammen mit der zweiten Stufe. \
     Bitte melden Sie sich mit Passkey an oder wählen Sie „Passwort vergessen“.";
pub(crate) const KEIN_CODE: &str = "Der Code konnte gerade nicht verschickt werden. Bitte melden Sie sich mit \
     Passkey an oder wenden Sie sich an die Person, die Sie eingeladen hat.";
pub(crate) const ZU_VIELE_CODES: &str =
    "Zu viele Codes angefordert. Bitte in einer Stunde noch einmal versuchen.";

pub(crate) enum Schritt {
    Fertig(u64),
    Code(String),
    ZweiteStufe(String),
}

/// Die Geräte-Kennungen aus dem Cookie.
pub(crate) fn geraete_tokens(h: &HeaderMap) -> Vec<String> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .filter(|(k, _)| *k == GERAET_COOKIE)
        .flat_map(|(_, v)| v.split('.'))
        .filter(|t| !t.is_empty())
        .take(GERAETE_IM_COOKIE)
        .map(String::from)
        .collect()
}

fn geraet_cookie(a: &App, neu: &str, alt: &[String]) -> Option<HeaderValue> {
    let mut t = vec![neu.to_string()];
    t.extend(alt.iter().take(GERAETE_IM_COOKIE - 1).cloned());
    let secure = if a.o.public_url.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    // Path=/: auch die Anmeldung des Assistenten (/oauth) erkennt das Gerät.
    HeaderValue::from_str(&format!(
        "{GERAET_COOKIE}={}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}{secure}",
        t.join("."),
        anmeldung::GERAET_TAGE * 24 * 3600
    ))
    .ok()
}

/// Sperre für Passwörter: je eingegebener Adresse, ob es dazu ein Konto gibt oder nicht. Getrennt von der
/// Sperre des Kontos, damit fremde Fehlversuche weder Passkey noch Link blockieren.
fn passwort_schluessel(email: &str) -> String {
    format!(
        "passwort:{}",
        sha256_hex(crate::store::norm_key(email.trim()).as_bytes())
    )
}

/// Prüft die Sperren und belegt den Versuch, bis das Ergebnis feststeht. `konto` leer: nur die Adresse.
fn gesperrt_pruefen<'a>(
    a: &'a App,
    adresse: &str,
    konto: &str,
) -> Result<Versuch<'a>, Anmeldefehler> {
    let now = (a.o.clock)();
    if let Some(bis) = a.sperren.gesperrt_bis(adresse, now) {
        return Err(Anmeldefehler::Gesperrt { bis, konto: false });
    }
    if let Some(bis) = a.sperren.gesperrt_bis(konto, now) {
        return Err(Anmeldefehler::Gesperrt { bis, konto: true });
    }
    let mut schluessel = vec![(adresse, crate::sperre::ADRESSE)];
    if !konto.is_empty() {
        schluessel.push((konto, crate::sperre::KONTO));
    }
    a.sperren
        .versuch(&schluessel, now)
        .map_err(|i| Anmeldefehler::Gesperrt {
            bis: now + chrono::Duration::minutes(1),
            konto: i == 1,
        })
}

/// Erster Schritt: E-Mail und Passwort.
pub(crate) async fn passwort_anmelden(
    a: &App,
    ip: &str,
    email: &str,
    passwort: &str,
    geraete: &[String],
) -> Result<Schritt, Anmeldefehler> {
    let st = &a.o.store;
    let adresse = adress_schluessel(ip);
    let konto = passwort_schluessel(email);
    let _versuch = gesperrt_pruefen(a, &adresse, &konto)?;
    let z = anmeldung::zugang_nach_email(st, email)
        .await
        .map_err(Anmeldefehler::Store)?;
    let hash = z.as_ref().and_then(|z| z.passwort_hash.clone());
    if !anmeldung::stimmt(passwort, hash).await {
        tracing::info!(event = "anmelden.abgelehnt", grund = "Passwort");
        return Err(fehlschlag(a, &adresse, Some(&konto), z.map(|z| z.id)).await);
    }
    let Some(z) = z else {
        return Err(Anmeldefehler::Abgelehnt);
    };
    let now = (a.o.clock)();
    if z.zweistufig {
        let (vorgang, _) = anmeldung::vorgang_anlegen(st, z.id, false, now)
            .await
            .map_err(Anmeldefehler::Store)?;
        return Ok(Schritt::ZweiteStufe(vorgang));
    }
    if z.superadmin {
        return Err(Anmeldefehler::NurZweiteStufe);
    }
    if anmeldung::geraet_bekannt(st, z.id, geraete, now)
        .await
        .map_err(Anmeldefehler::Store)?
        == Some(true)
    {
        return Ok(Schritt::Fertig(z.id));
    }
    if !a.allow_n(
        &format!("code:{}", z.id),
        10,
        chrono::Duration::hours(1),
        now,
    ) {
        return Err(Anmeldefehler::ZuVieleCodes);
    }
    let Some(ms) = konto_mailserver(a, z.id).await else {
        return Err(Anmeldefehler::KeinCode);
    };
    let (vorgang, code) = anmeldung::vorgang_anlegen(st, z.id, true, now)
        .await
        .map_err(Anmeldefehler::Store)?;
    let mail = code_mail(&ms.absender_name, &z.email, &code.unwrap_or_default());
    // Nicht über den Postausgang: Die Person muss erfahren, wenn der Code nicht rausgeht.
    let sendung = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        a.o.mailer.send(&ms, mail),
    );
    match sendung.await {
        Ok(Ok(())) => Ok(Schritt::Code(vorgang)),
        Ok(Err(e)) => {
            tracing::error!("Anmelde-Code senden: {e}");
            Err(Anmeldefehler::KeinCode)
        }
        Err(e) => {
            tracing::error!("Anmelde-Code senden: {e}");
            Err(Anmeldefehler::KeinCode)
        }
    }
}

/// Zweiter Schritt: Code aus der Mail oder der App. Liefert die Person und, ob es der Code der App war.
pub(crate) async fn code_anmelden(
    a: &App,
    ip: &str,
    vorgang: &str,
    code: &str,
) -> Result<(u64, bool), Anmeldefehler> {
    let st = &a.o.store;
    let now = (a.o.clock)();
    let adresse = adress_schluessel(ip);
    let offen = anmeldung::vorgang(st, vorgang, now)
        .await
        .map_err(Anmeldefehler::Store)?;
    let Some((id, uid, hash)) = offen else {
        let _versuch = gesperrt_pruefen(a, &adresse, "")?;
        return Err(fehlschlag(a, &adresse, None, None).await);
    };
    let konto = format!("konto:{uid}");
    let _versuch = gesperrt_pruefen(a, &adresse, &konto)?;
    if !anmeldung::versuch_zaehlen(st, id)
        .await
        .map_err(Anmeldefehler::Store)?
    {
        return Err(Anmeldefehler::Abgelehnt);
    }
    let app = hash.is_none();
    // Inzwischen Rechte über alle Kunden oder die zweite Stufe: Der Code aus der Mail reicht nicht mehr.
    if !app
        && anmeldung::zugang(st, uid)
            .await
            .map_err(Anmeldefehler::Store)?
            .is_none_or(|z| z.superadmin || z.zweistufig)
    {
        return Err(Anmeldefehler::Abgelehnt);
    }
    let passt = match hash {
        Some(h) => anmeldung::mail_code_passt(vorgang, code, &h),
        None => anmeldung::zweite_stufe_pruefen(st, &a.o.schluessel, uid, code, now)
            .await
            .map_err(Anmeldefehler::Store)?,
    };
    if !passt {
        tracing::info!(event = "anmelden.abgelehnt", grund = "Code", user_id = uid);
        return Err(fehlschlag(a, &adresse, Some(&konto), Some(uid)).await);
    }
    if !anmeldung::vorgang_einloesen(st, id, now)
        .await
        .map_err(Anmeldefehler::Store)?
    {
        return Err(Anmeldefehler::Abgelehnt);
    }
    Ok((uid, app))
}

/// Nach dem zweiten Schritt: Hinweis-Mail bei unbekanntem Gerät und gegebenenfalls das Cookie dafür.
pub(crate) async fn geraet_nach_anmeldung(
    a: &App,
    h: &HeaderMap,
    uid: u64,
    app: bool,
    merken: bool,
) -> Result<Option<HeaderValue>, StoreError> {
    let st = &a.o.store;
    let now = (a.o.clock)();
    let alt = geraete_tokens(h);
    let bekannt = anmeldung::geraet_bekannt(st, uid, &alt, now).await?;
    let art = benutzer::geraet_aus(
        h.get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default(),
    );
    if bekannt.is_none() {
        hinweis_neues_geraet(a, uid, art).await;
    }
    // Mit App-Code wird das Gerät nur wiedererkannt (keine Hinweis-Mail mehr); der Code bleibt nötig.
    let neu = match (app, merken) {
        (true, _) if bekannt.is_none() => Some(false),
        (false, true) => Some(true),
        _ => None,
    };
    let Some(neu) = neu else { return Ok(None) };
    let token = anmeldung::geraet_anlegen(st, uid, art, neu, now).await?;
    Ok(geraet_cookie(a, &token, &alt))
}

async fn hinweis_neues_geraet(a: &App, uid: u64, art: &str) {
    let Ok(Some(z)) = anmeldung::zugang(&a.o.store, uid).await else {
        return;
    };
    let Some(ms) = konto_mailserver(a, uid).await else {
        return;
    };
    let sender = ms.absender_name.clone();
    let wann = (a.o.clock)()
        .with_timezone(&chrono_tz::Europe::Berlin)
        .format("%d.%m.%Y um %H:%M Uhr");
    let mail = crate::mailer::Mail {
        to: z.email,
        subject: format!("Neue Anmeldung in der Newsletter-Verwaltung ({sender})"),
        body: format!(
            "Guten Tag,\n\nam {wann} hat sich jemand auf einem neuen Gerät ({art}) mit Ihrem Zugang angemeldet.\n\n\
             Waren Sie das, ist nichts zu tun. Wenn nicht, wählen Sie auf der Anmeldeseite „Passwort vergessen“: \
             Ein neues Passwort beendet alle Anmeldungen.\n\nFreundliche Grüße\n{sender}\n"
        ),
        headers: vec![],
        html: None,
    };
    a.outbox.send("Hinweis neues Gerät", ms, mail);
}

fn code_mail(sender: &str, to: &str, code: &str) -> crate::mailer::Mail {
    crate::mailer::Mail {
        to: to.to_string(),
        subject: format!("Ihr Anmelde-Code ({sender})"),
        body: format!(
            "Guten Tag,\n\nIhr Anmelde-Code: {code}\n\nDer Code gilt 10 Minuten und nur für die Anmeldung, \
             die Sie gerade begonnen haben.\n\nWenn Sie sich nicht gerade anmelden, kennt jemand Ihr \
             Passwort. Wählen Sie dann auf der Anmeldeseite „Passwort vergessen“.\n\nFreundliche Grüße\n{sender}\n"
        ),
        headers: vec![],
        html: None,
    }
}

fn anmeldefehler(e: Anmeldefehler) -> Response {
    match e {
        Anmeldefehler::Abgelehnt => fehler(StatusCode::UNAUTHORIZED, FALSCH),
        Anmeldefehler::Gesperrt { bis, konto } => gesperrt(bis, konto),
        Anmeldefehler::NurZweiteStufe => fehler(StatusCode::FORBIDDEN, NUR_ZWEITE_STUFE),
        Anmeldefehler::KeinCode => fehler(StatusCode::SERVICE_UNAVAILABLE, KEIN_CODE),
        Anmeldefehler::ZuVieleCodes => fehler(StatusCode::TOO_MANY_REQUESTS, ZU_VIELE_CODES),
        Anmeldefehler::Store(e) => failure("Anmelden", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Passwortanmeldung {
    email: String,
    passwort: String,
}

pub(super) async fn anmelden_passwort(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    let ip = anmeldetor!(a, peer, h, "anmelden-passwort");
    let b: Passwortanmeldung = koerper!(body);
    match passwort_anmelden(&a, &ip, &b.email, &b.passwort, &geraete_tokens(&h)).await {
        Ok(Schritt::Fertig(uid)) => mit_sitzung(&a, uid, &ip, &h).await,
        Ok(Schritt::Code(v)) => ok(json!({"schritt": "code", "vorgang": v})),
        Ok(Schritt::ZweiteStufe(v)) => ok(json!({"schritt": "zweitfaktor", "vorgang": v})),
        Err(e) => anmeldefehler(e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Codeeingabe {
    vorgang: String,
    code: String,
    merken: bool,
}

pub(super) async fn anmelden_code(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    let ip = anmeldetor!(a, peer, h, "anmelden-code");
    let b: Codeeingabe = koerper!(body);
    let (uid, app) = match code_anmelden(&a, &ip, &b.vorgang, &b.code).await {
        Ok(x) => x,
        Err(Anmeldefehler::Abgelehnt) => return fehler(StatusCode::UNAUTHORIZED, CODE_FALSCH),
        Err(e) => return anmeldefehler(e),
    };
    let cookie = match geraet_nach_anmeldung(&a, &h, uid, app, b.merken).await {
        Ok(c) => c,
        Err(e) => return failure("Gerät merken", e),
    };
    let mut r = mit_sitzung(&a, uid, &ip, &h).await;
    if let Some(c) = cookie {
        r.headers_mut().append(header::SET_COOKIE, c);
    }
    r
}

pub(super) async fn passwort_vorschlag() -> Response {
    ok(json!({"passwort": anmeldung::vorschlag()}))
}

/// Was in einem Passwort dieser Person nicht vorkommen darf.
async fn kontext(a: &App, u: &benutzer::Benutzer) -> Result<Vec<String>, StoreError> {
    let mut k = vec![u.name.clone(), u.email.clone()];
    if let Some((lokal, domain)) = u.email.split_once('@') {
        k.push(lokal.to_string());
        k.push(
            domain
                .split('.')
                .next()
                .filter(|d| d.len() >= 6)
                .unwrap_or_default()
                .to_string(),
        );
    }
    for (m, name) in benutzer::mandanten_von(&a.o.store, u.id).await? {
        k.push(name);
        k.push(a.absender_name(m).await);
    }
    Ok(k)
}

async fn neues_passwort(
    a: &App,
    u: &benutzer::Benutzer,
    passwort: &str,
) -> Result<String, Response> {
    let k = kontext(a, u)
        .await
        .map_err(|e| failure("Passwort prüfen", e))?;
    let k: Vec<&str> = k.iter().map(String::as_str).collect();
    anmeldung::passwort_pruefen(passwort, &k)
        .map_err(|t| fehler(StatusCode::UNPROCESSABLE_ENTITY, t))?;
    anmeldung::hashen(passwort)
        .await
        .map_err(|e| failure("Passwort speichern", e))
}

/// Ein Link per Mail ersetzt die zweite Stufe nicht: Ist sie aktiv, braucht auch er ihren Code.
pub(super) async fn zweite_stufe_fuer_link(
    a: &App,
    ip: &str,
    uid: u64,
    code: &str,
) -> Result<(), Response> {
    let z = anmeldung::zugang(&a.o.store, uid)
        .await
        .map_err(|e| failure("Zugang lesen", e))?;
    if !z.is_some_and(|z| z.zweistufig) {
        return Ok(());
    }
    // „feld“: Die Seite meldet den Fehler am Codefeld, nicht am Passwort.
    let am_codefeld = |text: &str| {
        api(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({"fehler": text, "feld": "code"}),
        )
    };
    if code.trim().is_empty() {
        return Err(am_codefeld(
            "Bitte geben Sie den Code aus Ihrer Authenticator-App oder einen Wiederherstellungscode ein.",
        ));
    }
    let adresse = adress_schluessel(ip);
    let konto = format!("konto:{uid}");
    let _versuch = gesperrt_pruefen(a, &adresse, &konto).map_err(anmeldefehler)?;
    match anmeldung::zweite_stufe_pruefen(&a.o.store, &a.o.schluessel, uid, code, (a.o.clock)())
        .await
    {
        Ok(true) => Ok(()),
        Ok(false) => match fehlschlag(a, &adresse, Some(&konto), Some(uid)).await {
            Anmeldefehler::Gesperrt { bis, konto } => Err(gesperrt(bis, konto)),
            _ => Err(am_codefeld("Der Code stimmt nicht.")),
        },
        Err(e) => Err(failure("Code prüfen", e)),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LinkPasswort {
    token: String,
    passwort: String,
    code: String,
}

pub(super) async fn einrichten_passwort(
    State(a): St,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    let ip = anmeldetor!(a, peer, h, "einrichten");
    let b: LinkPasswort = koerper!(body);
    let now = (a.o.clock)();
    let (lid, u) = match benutzer::link_pruefen(&a.o.store, &b.token, now).await {
        Ok(x) => x,
        Err(e) => return link_ungueltig(e),
    };
    match anmeldung::zugang(&a.o.store, u.id).await {
        Ok(Some(z)) if z.superadmin && !z.zweistufig => {
            return fehler(
                StatusCode::UNPROCESSABLE_ENTITY,
                "Mit Rechten über alle Kunden geht ein Passwort nur zusammen mit der zweiten Stufe. \
                 Bitte richten Sie hier einen Passkey ein.",
            );
        }
        Ok(_) => {}
        Err(e) => return failure("Zugang lesen", e),
    }
    let hash = match neues_passwort(&a, &u, &b.passwort).await {
        Ok(h) => h,
        Err(r) => return r,
    };
    if let Err(r) = zweite_stufe_fuer_link(&a, &ip, u.id, &b.code).await {
        return r;
    }
    match anmeldung::passwort_per_link(&a.o.store, lid, u.id, &hash, now).await {
        Ok(()) => mit_sitzung(&a, u.id, &ip, &h).await,
        Err(e) => link_ungueltig(e),
    }
}

pub(super) async fn konto_anmeldung(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, false, None);
    let uid = s.benutzer.id;
    let daten = async {
        Ok::<_, StoreError>((
            anmeldung::zugang(&a.o.store, uid).await?,
            anmeldung::codes_uebrig(&a.o.store, uid).await?,
            anmeldung::geraete(&a.o.store, uid, &geraete_tokens(&h), (a.o.clock)()).await?,
            crate::passkey::liste(&a.o.store, uid).await?,
        ))
    };
    match daten.await {
        Ok((Some(z), codes, geraete, passkeys)) => ok(json!({
            "passwort": z.passwort_hash.is_some(),
            "zweistufig": z.zweistufig,
            "codes_uebrig": codes,
            "passkeys": passkeys.len(),
            "nur_mit_zweiter_stufe": z.superadmin,
            "geraete": geraete,
        })),
        Ok(_) => fehler(StatusCode::UNAUTHORIZED, "sitzung"),
        Err(e) => failure("Anmeldung lesen", e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Eingabe {
    passwort: String,
    code: String,
}

async fn zugang_oder_antwort(a: &App, uid: u64) -> Result<anmeldung::Zugang, Response> {
    match anmeldung::zugang(&a.o.store, uid).await {
        Ok(Some(z)) => Ok(z),
        Ok(None) => Err(fehler(StatusCode::UNAUTHORIZED, "sitzung")),
        Err(e) => Err(failure("Zugang lesen", e)),
    }
}

pub(super) async fn konto_passwort(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, None);
    bestaetigt!(a, s, "Sie ändern Ihr Passwort.");
    let b: Eingabe = koerper!(body);
    let z = match zugang_oder_antwort(&a, s.benutzer.id).await {
        Ok(z) => z,
        Err(r) => return r,
    };
    if z.superadmin && !z.zweistufig {
        return fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Mit Rechten über alle Kunden geht ein Passwort nur zusammen mit der zweiten Stufe. \
             Schalten Sie diese zuerst ein.",
        );
    }
    let hash = match neues_passwort(&a, &s.benutzer, &b.passwort).await {
        Ok(h) => h,
        Err(r) => return r,
    };
    let speichern = async {
        let mut tx = a.o.store.pool().begin().await?;
        anmeldung::passwort_speichern(&mut tx, s.benutzer.id, Some(&hash), Some(s.id)).await?;
        tx.commit().await?;
        Ok::<_, StoreError>(())
    };
    if let Err(e) = speichern.await {
        return failure("Passwort speichern", e);
    }
    log(
        &a,
        &s,
        "benutzer.passwort",
        ("user", Some(s.benutzer.id)),
        "",
    )
    .await;
    ok(json!({"ergebnis": "gespeichert"}))
}

pub(super) async fn konto_passwort_entfernen(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, true, None);
    bestaetigt!(a, s, "Sie entfernen Ihr Passwort.");
    match crate::passkey::liste(&a.o.store, s.benutzer.id).await {
        Ok(l) if l.is_empty() => {
            return fehler(
                StatusCode::CONFLICT,
                "Legen Sie erst einen Passkey an, sonst können Sie sich nicht mehr anmelden.",
            );
        }
        Ok(_) => {}
        Err(e) => return failure("Passkeys lesen", e),
    }
    let entfernen = async {
        let mut tx = a.o.store.pool().begin().await?;
        anmeldung::passwort_speichern(&mut tx, s.benutzer.id, None, Some(s.id)).await?;
        tx.commit().await?;
        Ok::<_, StoreError>(())
    };
    if let Err(e) = entfernen.await {
        return failure("Passwort entfernen", e);
    }
    log(
        &a,
        &s,
        "benutzer.passwort",
        ("user", Some(s.benutzer.id)),
        "entfernt",
    )
    .await;
    ok(json!({"ergebnis": "entfernt"}))
}

pub(super) async fn zweistufig_beginnen(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, true, None);
    bestaetigt!(a, s, "Sie schalten die zweite Stufe ein.");
    let geheimnis =
        match anmeldung::zweite_stufe_beginnen(&a.o.store, &a.o.schluessel, s.benutzer.id).await {
            Ok(Some(g)) => g,
            Ok(None) => {
                return fehler(
                    StatusCode::CONFLICT,
                    "Die zweite Stufe ist schon eingeschaltet.",
                );
            }
            Err(e) => return failure("Zweite Stufe beginnen", e),
        };
    let absender = a.absender_name(s.mandant).await;
    let wer = if absender.is_empty() {
        "Newsletter".to_string()
    } else {
        format!("Newsletter {absender}")
    };
    let uri = anmeldung::otpauth_uri(&wer, &s.benutzer.email, &geheimnis);
    let qr = match anmeldung::qr_svg(&uri) {
        Ok(q) => q,
        Err(e) => return failure("QR-Code", e),
    };
    ok(json!({"geheimnis": geheimnis, "uri": uri, "qr": qr}))
}

pub(super) async fn zweistufig_aktivieren(State(a): St, h: HeaderMap, body: Bytes) -> Response {
    let s = tor!(a, h, true, None);
    bestaetigt!(a, s, "Sie schalten die zweite Stufe ein.");
    let b: Eingabe = koerper!(body);
    let uid = s.benutzer.id;
    let now = (a.o.clock)();
    if !a.allow_n(
        &format!("zweistufig:{uid}"),
        10,
        chrono::Duration::minutes(1),
        now,
    ) {
        return fehler(
            StatusCode::TOO_MANY_REQUESTS,
            "Zu viele Versuche. Bitte in einer Minute noch einmal versuchen.",
        );
    }
    match anmeldung::zweite_stufe_aktivieren(&a.o.store, &a.o.schluessel, uid, &b.code, now).await {
        Ok(Some(codes)) => {
            // Gemerkte Geräte sind jetzt nur noch bekannt: Ab sofort zählt der Code der App.
            if let Err(e) = anmeldung::geraete_vergessen_merken(&a.o.store, uid).await {
                return failure("Geräte vergessen", e);
            }
            log(&a, &s, "benutzer.zweistufig", ("user", Some(uid)), "ein").await;
            ok(json!({"codes": codes}))
        }
        Ok(None) => fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Der Code stimmt nicht. Bitte den aktuellen Code aus der App eingeben.",
        ),
        Err(e) => failure("Zweite Stufe aktivieren", e),
    }
}

pub(super) async fn zweistufig_aus(State(a): St, h: HeaderMap) -> Response {
    let s = tor!(a, h, true, None);
    bestaetigt!(a, s, "Sie schalten die zweite Stufe aus.");
    let z = match zugang_oder_antwort(&a, s.benutzer.id).await {
        Ok(z) => z,
        Err(r) => return r,
    };
    if z.superadmin && z.passwort_hash.is_some() {
        return fehler(
            StatusCode::CONFLICT,
            "Mit Rechten über alle Kunden geht ein Passwort nur mit der zweiten Stufe. Entfernen Sie erst das Passwort.",
        );
    }
    if let Err(e) = anmeldung::zweite_stufe_aus(&a.o.store, s.benutzer.id).await {
        return failure("Zweite Stufe ausschalten", e);
    }
    log(
        &a,
        &s,
        "benutzer.zweistufig",
        ("user", Some(s.benutzer.id)),
        "aus",
    )
    .await;
    ok(json!({"ergebnis": "aus"}))
}

pub(super) async fn geraet_entfernen(State(a): St, h: HeaderMap, Path(id): Path<u64>) -> Response {
    let s = tor!(a, h, true, None);
    match anmeldung::geraet_entfernen(&a.o.store, s.benutzer.id, id).await {
        Ok(()) => ok(json!({"ergebnis": "entfernt"})),
        Err(e) => store_fehler("Gerät entfernen", e),
    }
}

/// Erneute Bestätigung mit Passwort (und Code, wenn die zweite Stufe aktiv ist).
pub(super) async fn bestaetigen_mit_passwort(
    a: &App,
    ip: &str,
    s: &Sitzung,
    passwort: &str,
    code: &str,
) -> Result<(), Response> {
    let uid = s.benutzer.id;
    let adresse = adress_schluessel(ip);
    let konto = format!("konto:{uid}");
    let _versuch = gesperrt_pruefen(a, &adresse, &konto).map_err(anmeldefehler)?;
    let z = zugang_oder_antwort(a, uid).await?;
    if z.superadmin && !z.zweistufig {
        return Err(fehler(StatusCode::UNPROCESSABLE_ENTITY, NUR_ZWEITE_STUFE));
    }
    let falsch = |e: Anmeldefehler| match e {
        Anmeldefehler::Gesperrt { bis, konto } => gesperrt(bis, konto),
        _ => fehler(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Die Bestätigung hat nicht geklappt. Bitte Passwort und Code prüfen.",
        ),
    };
    if !anmeldung::stimmt(passwort, z.passwort_hash).await {
        return Err(falsch(
            fehlschlag(a, &adresse, Some(&konto), Some(uid)).await,
        ));
    }
    if z.zweistufig
        && !anmeldung::zweite_stufe_pruefen(&a.o.store, &a.o.schluessel, uid, code, (a.o.clock)())
            .await
            .map_err(|e| failure("Code prüfen", e))?
    {
        return Err(falsch(
            fehlschlag(a, &adresse, Some(&konto), Some(uid)).await,
        ));
    }
    Ok(())
}
