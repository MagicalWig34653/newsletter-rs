use newsletter::config::Config;
use newsletter::mailer::SmtpMailer;
use newsletter::store::Store;
use newsletter::versand;
use newsletter::web::{Options, router};
use std::net::SocketAddr;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    // Protokoll nach stderr: stdout gehört den Ausgaben der Unterkommandos (z. B. JSON).
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(protokollstufe())
        .init();
    if let Err(e) = run().await {
        tracing::error!("Abbruch: {e}");
        std::process::exit(1);
    }
}

/// Die Protokollstufe ist fest `info`; nur der E2E-Bau liest `RUST_LOG` (Testhaken, leiseres Protokoll).
fn protokollstufe() -> tracing_subscriber::EnvFilter {
    if cfg!(feature = "e2e") {
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())
    } else {
        "info".into()
    }
}

type Fehler = Box<dyn std::error::Error>;

fn versand_settings(cfg: &Config) -> versand::Settings {
    versand::Settings {
        max_attempts: cfg.sending.max_attempts,
        public_url: cfg.public_url.clone(),
    }
}

/// Werte, die früher in der Umgebung standen und jetzt in der Verwaltung gepflegt werden: Steht noch einer in
/// der Umgebung, sagt das Protokoll, dass er nicht mehr gilt (nie ein stilles Überschreiben).
const VERALTETE_VARIABLEN: &[&str] = &[
    "NEWSLETTER_SIGNUP_HEADING",
    "NEWSLETTER_SIGNUP_INTRO",
    "NEWSLETTER_SIGNUP_BUTTON",
    "NEWSLETTER_TOPIC",
    "NEWSLETTER_ACCENT_COLOR",
    "NEWSLETTER_CONSENT_VERSION",
    "NEWSLETTER_REPORT_TO",
    "NEWSLETTER_MCP_TEST_ADDRESSES",
    "NEWSLETTER_MCP_HTTP",
    "NEWSLETTER_FOTO_QUELLEN",
    "NEWSLETTER_TRUSTED_PROXIES",
];

fn veraltete_variablen_melden() {
    for k in VERALTETE_VARIABLEN {
        if std::env::var(k).is_ok_and(|v| !v.trim().is_empty()) {
            tracing::warn!(
                "{k} steht noch in der Umgebung, gilt aber nicht mehr: das stellt man jetzt in der Verwaltung ein"
            );
        }
    }
}

/// Übernimmt `SMTP_*` aus der Umgebung einmalig als Standard-Mailserver (Konzept Mandanten, Abschnitt 4).
async fn env_uebernehmen(
    cfg: &Config,
    store: &Store,
    installation: &newsletter::installation::Installation,
) -> Result<(), Fehler> {
    use newsletter::mailserver::Uebernahme;
    // Zuerst der Schlüsselwechsel: alles Weitere liest und schreibt mit dem neuen Schlüssel.
    if let Some(alt) = &cfg.schluessel_alt {
        let n = newsletter::mandanten::schluessel_wechseln(store, alt, &cfg.schluessel).await?;
        tracing::info!(
            "Schlüsselwechsel: {n} Geheimnisse neu verschlüsselt; NEWSLETTER_ENCRYPTION_KEY_OLD kann jetzt weg"
        );
    }
    let website = cfg
        .website
        .as_ref()
        .map(|z| (z.schluessel.as_str(), z.turnstile_secret.as_str()));
    if newsletter::mandanten::website_uebernehmen(
        store,
        website,
        &cfg.schluessel,
        chrono::Utc::now(),
    )
    .await?
    {
        tracing::info!(
            "Website-Anbindung aus der Umgebung übernommen; ab jetzt gilt die Verwaltung unter „Einstellungen“"
        );
    } else if cfg.website.is_some() {
        tracing::info!(
            "Website-Schlüssel aus der Umgebung gelten nicht mehr: geändert wird unter „Einstellungen“"
        );
    }
    // Nach der Website-Übernahme: Newsletter 1 bekommt die Werte der Umgebung einmal (Konzept Mehrfach-Newsletter 8.3).
    let env = newsletter::newsletter::EnvWerte {
        ueberschrift: cfg.texts.heading.clone(),
        einleitung: cfg.texts.intro.clone(),
        knopf: cfg.texts.button.clone(),
        thema: cfg.texts.topic.clone(),
        akzentfarbe: cfg.accent_color.clone(),
        einwilligung_version: cfg.consent_version.clone(),
        rueckmeldung_an: newsletter::mcp::adressliste(
            &std::env::var("NEWSLETTER_REPORT_TO").unwrap_or_default(),
        ),
        pruefadressen: newsletter::mcp::adressliste(
            &std::env::var("NEWSLETTER_MCP_TEST_ADDRESSES").unwrap_or_default(),
        ),
    };
    if newsletter::newsletter::env_uebernehmen(store, &env, chrono::Utc::now()).await? {
        tracing::info!(
            "Werte der Umgebung (Texte, Farbe, Adressen) übernommen; ab jetzt gelten die Einstellungen in der Verwaltung"
        );
    } else {
        veraltete_variablen_melden();
    }
    let env_installation = newsletter::installation::EnvInstallation {
        mcp_http: cfg.mcp_http,
        foto_quellen: newsletter::fotos::quellen(
            &std::env::var("NEWSLETTER_FOTO_QUELLEN").unwrap_or_default(),
        )?,
        proxys: cfg
            .trusted_proxies
            .0
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", "),
    };
    if newsletter::installation::uebernehmen(store, &env_installation, chrono::Utc::now()).await? {
        tracing::info!(
            "Schalter der Installation (Assistenten-Zugang, Foto-Quellen, Proxys) übernommen; ab jetzt gelten sie in der Verwaltung"
        );
    }
    installation.neu_lesen(store).await?;
    match newsletter::mailserver::env_uebernehmen(
        store,
        cfg.env_mailserver.as_ref(),
        &cfg.schluessel,
        chrono::Utc::now(),
    )
    .await?
    {
        Uebernahme::Angelegt(id) => tracing::info!(
            "Mailserver aus der Umgebung übernommen (Nr. {id}); ab jetzt gilt die Verwaltung unter „Mailserver“"
        ),
        Uebernahme::Nichts => tracing::info!(
            "Kein Mailserver in der Umgebung; bitte in der Verwaltung unter „Mailserver“ einen anlegen"
        ),
        Uebernahme::SchonErledigt(true) => tracing::warn!(
            "SMTP_* steht noch in der Umgebung, gilt aber nicht mehr: Mailserver werden in der Verwaltung gepflegt"
        ),
        Uebernahme::SchonErledigt(false) => {}
    }
    Ok(())
}

async fn run() -> Result<(), Fehler> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(
        args.first().map(String::as_str),
        Some("--version" | "version")
    ) {
        // Revision kommt beim Bau des Abbilds aus der CI (Docker-Argument REVISION).
        let rev = option_env!("NEWSLETTER_REVISION").unwrap_or("lokal");
        println!("newsletter {} ({rev})", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("migrate") {
        // Einmal-Job im Swarm: braucht nur die Datenbank; die benannte Sperre verhindert Doppelläufe.
        let store = Store::connect_ohne_migration(&database_url()?).await?;
        store.migrate().await?;
        tracing::info!("Migrationen eingespielt, Schema auf Stand");
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("import") {
        // Braucht nur die Datenbank, keinen Mailserver: der Import verschickt nie Mails.
        return import(&args[1..]).await;
    }
    if args.first().map(String::as_str) == Some("healthcheck") {
        // Für Container-Healthchecks: braucht nur NEWSLETTER_LISTEN.
        let listen = std::env::var("NEWSLETTER_LISTEN").unwrap_or_else(|_| "0.0.0.0:8080".into());
        return newsletter::healthcheck::pruefen(&listen)
            .await
            .map_err(Into::into);
    }
    let cfg = Config::from_env()?;
    if args.first().map(String::as_str) == Some("campaign") {
        return campaign(&cfg, &args[1..]).await;
    }
    if args.first().map(String::as_str) == Some("mcp") {
        return mcp(&cfg).await;
    }
    if args.first().map(String::as_str) == Some("benutzer") {
        return benutzer(&cfg, &args[1..]).await;
    }
    let store = if cfg.migrate_on_start {
        Store::connect(&cfg.database_url).await?
    } else {
        let s = Store::connect_ohne_migration(&cfg.database_url).await?;
        if !s.schema_aktuell().await? {
            tracing::warn!(
                "Schema nicht auf Stand: /ready meldet 503 bis `newsletter migrate` lief"
            );
        }
        s
    };
    let installation = newsletter::installation::Installation::neu(
        false,
        vec![],
        newsletter::proxy::TrustedProxies::default(),
    );
    installation.interne_ziele_erlauben(cfg.mailserver_intern);
    installation.link_check_local(cfg.link_check_local.then(|| cfg.listen.clone()));
    if store.schema_aktuell().await? {
        env_uebernehmen(&cfg, &store, &installation).await?;
    } else {
        // Swarm: die Replik startet neben dem Migrationsjob. Die einmalige Übernahme aus der Umgebung
        // (Mailserver, Website-Schlüssel) wird nachgeholt, sobald das Schema steht.
        let (cfg, store, installation) = (cfg.clone(), store.clone(), installation.clone());
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                match store.schema_aktuell().await {
                    Ok(true) => break,
                    Ok(false) => {}
                    Err(e) => tracing::warn!("Schema prüfen: {e}"),
                }
            }
            if let Err(e) = env_uebernehmen(&cfg, &store, &installation).await {
                tracing::error!("Übernahme aus der Umgebung nach der Migration: {e}");
            }
        });
    }
    installation.clone().laufend_lesen(store.clone());
    let mailer: Arc<dyn newsletter::mailer::Mailer> = Arc::new(SmtpMailer::new(
        cfg.schluessel.clone(),
        installation.clone(),
    ));
    versand::spawn(
        store.clone(),
        mailer.clone(),
        versand_settings(&cfg),
        std::time::Duration::from_millis(cfg.sending.poll_ms),
    );
    let mcp = Arc::new(mcp_server(
        &cfg,
        store.clone(),
        mailer.clone(),
        installation.clone(),
    )?);
    if installation.mcp_http() {
        tracing::info!("MCP-Endpunkt: {}/mcp (OAuth)", cfg.public_url);
    }
    match &cfg.passkey {
        Some(rp) => tracing::info!("Passkeys für {} (Ursprung {})", rp.id, rp.origin),
        None => tracing::warn!(
            "Passkeys aus: NEWSLETTER_PUBLIC_URL braucht https und einen Namen (lokal http://localhost:PORT); \
             ohne Passkeys kann sich niemand an der Verwaltung anmelden"
        ),
    }
    let app = router(Options {
        store,
        mailer,
        public_url: cfg.public_url.clone(),
        schluessel: cfg.schluessel.clone(),
        installation,
        signup_limit: 5,
        mail_limit_per_hour: 200,
        clock: Arc::new(chrono::Utc::now),
        mcp,
        versand: versand_settings(&cfg),
        passkey: cfg.passkey.clone(),
        turnstile_url: cfg.turnstile_url.clone(),
    });
    let listener = tokio::net::TcpListener::bind(&cfg.listen).await?;
    tracing::info!("lausche auf {}", listener.local_addr()?);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await?;
    Ok(())
}

const HILFE: &str = "Aufruf:
  newsletter campaign create --subject BETREFF --text DATEI [--html DATEI]   Entwurf anlegen, gibt die ID aus
  newsletter campaign update ID --subject BETREFF --text DATEI [--html DATEI] Entwurf ändern
  newsletter campaign test ID ADRESSE    Test-Mail an genau diese Adresse; oben darin steht der Freigabe-Code
  newsletter campaign approve ID CODE    Freigeben mit dem Code der letzten Test-Mail, gibt die Zahl der Sendungen aus
  newsletter campaign pause ID           Versand anhalten
  newsletter campaign resume ID          Versand fortsetzen
  newsletter campaign report ID          Bericht als JSON";

/// Internes Unterkommando zum Anlegen, Prüfen, Freigeben und Steuern eines Newsletters.
async fn campaign(cfg: &Config, args: &[String]) -> Result<(), Fehler> {
    let id = |i: usize| -> Result<u64, Fehler> {
        args.get(i)
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| format!("ID fehlt oder ungültig\n{HILFE}").into())
    };
    let opt = |name: &str| -> Option<&String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
    };
    let inhalt = || -> Result<(String, String, Option<String>), Fehler> {
        let subject = opt("--subject").ok_or(format!("--subject fehlt\n{HILFE}"))?;
        let text = opt("--text").ok_or(format!("--text fehlt\n{HILFE}"))?;
        let text = std::fs::read_to_string(text).map_err(|e| format!("{text}: {e}"))?;
        let html = match opt("--html") {
            Some(f) => Some(std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?),
            None => None,
        };
        if let Some(h) = &html
            && !newsletter::fotos::images_allowed(h, &cfg.public_url)
        {
            return Err("Bilder im HTML brauchen eine Adresse, die mit https:// beginnt. \
                        Eingebettete Bilder und http://-Adressen zeigen Mail-Programme nicht verlässlich an."
                .into());
        }
        Ok((subject.clone(), text, html))
    };
    let store = Store::connect(&cfg.database_url).await?;
    let installation = newsletter::installation::Installation::neu(
        false,
        vec![],
        newsletter::proxy::TrustedProxies::default(),
    );
    installation.interne_ziele_erlauben(cfg.mailserver_intern);
    env_uebernehmen(cfg, &store, &installation).await?;
    let now = chrono::Utc::now();
    match args.first().map(String::as_str) {
        Some("create") => {
            let (s, t, h) = inhalt()?;
            println!(
                "{}",
                store.create_campaign(&s, &t, h.as_deref(), now).await?
            );
        }
        Some("update") => {
            let (s, t, h) = inhalt()?;
            store.update_campaign(id(1)?, &s, &t, h.as_deref()).await?;
        }
        Some("test") => {
            let to = args.get(2).ok_or(format!("Adresse fehlt\n{HILFE}"))?;
            let mailer = SmtpMailer::new(cfg.schluessel.clone(), installation.clone());
            versand::send_test(&store, &mailer, &versand_settings(cfg), id(1)?, to).await?;
            eprintln!("Test-Mail verschickt; der Freigabe-Code steht oben in der Test-Mail.");
        }
        Some("approve") => {
            let code = args.get(2).ok_or(format!(
                "Freigabe-Code fehlt: er steht oben in der letzten Test-Mail\n{HILFE}"
            ))?;
            println!(
                "{}",
                store.approve_tested_campaign(id(1)?, code, now).await?
            );
        }
        Some("pause") => store.pause_campaign(id(1)?).await?,
        Some("resume") => store.resume_campaign(id(1)?).await?,
        Some("report") => println!("{}", serde_json::to_string(&store.report(id(1)?).await?)?),
        _ => return Err(HILFE.into()),
    }
    Ok(())
}

const BENUTZER_HILFE: &str = "Aufruf:
  newsletter benutzer anlegen --email ADRESSE --name NAME [--gruppe GRUPPE …]
      Legt einen Zugang an (Standard-Gruppe: Verwaltung) und gibt einen einmaligen Einrichtungslink aus,
      über den die Person Passkey oder Passwort einrichtet (60 Minuten gültig). Für den ersten Verwalter.
  newsletter benutzer link --email ADRESSE
      Notweg, wenn kein Mail-Code ankommt oder kein Gerät zur Hand ist: neuer Einrichtungslink (60 Minuten).
  newsletter benutzer zweistufig-aus --email ADRESSE
      Schaltet die zweite Stufe aus (Handy und Wiederherstellungscodes verloren) und beendet alle Anmeldungen.";

/// Unterkommando `benutzer`: ersten Verwalter anlegen und Notwege vom Server aus (nie ein Passwort in der Befehlszeile).
async fn benutzer(cfg: &Config, args: &[String]) -> Result<(), Fehler> {
    match args.first().map(String::as_str) {
        Some("anlegen") => {}
        Some(befehl @ ("link" | "zweistufig-aus")) => return notweg(cfg, befehl, &args[1..]).await,
        _ => return Err(BENUTZER_HILFE.into()),
    }
    let (mut email, mut name, mut gruppen) = (None, None, vec![]);
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        let wert = it
            .next()
            .cloned()
            .ok_or_else(|| format!("{a}: Wert fehlt\n{BENUTZER_HILFE}"))?;
        match a.as_str() {
            "--email" => email = Some(wert),
            "--name" => name = Some(wert),
            "--gruppe" => gruppen.push(wert),
            _ => return Err(format!("unbekannte Angabe {a:?}\n{BENUTZER_HILFE}").into()),
        }
    }
    let email = email.ok_or(format!("--email fehlt\n{BENUTZER_HILFE}"))?;
    let name = name.ok_or(format!("--name fehlt\n{BENUTZER_HILFE}"))?;
    if gruppen.is_empty() {
        gruppen.push("Verwaltung".into());
    }
    let g: Vec<&str> = gruppen.iter().map(String::as_str).collect();
    let store = Store::connect(&cfg.database_url).await?;
    let (_, token) = newsletter::benutzer::anlegen(
        &store,
        &email,
        &name,
        &g,
        None,
        newsletter::benutzer::link_ttl(),
        chrono::Utc::now(),
    )
    .await?;
    if cfg.passkey.is_none() {
        eprintln!(
            "Hinweis: Passkeys sind aus. NEWSLETTER_PUBLIC_URL braucht https und einen Namen (lokal http://localhost:PORT)."
        );
    }
    match token {
        Some(token) => println!(
            "{}",
            newsletter::links::einrichten_link(&cfg.public_url, &token)
        ),
        None => println!(
            "Dieses Konto gab es schon; es hat jetzt auch hier Zugang. Anmelden wie bisher."
        ),
    }
    Ok(())
}

/// Notweg am Server, wenn der Mail-Code nicht ankommt oder die zweite Stufe verloren ist.
async fn notweg(cfg: &Config, befehl: &str, args: &[String]) -> Result<(), Fehler> {
    let [schalter, email] = args else {
        return Err(BENUTZER_HILFE.into());
    };
    if schalter != "--email" {
        return Err(BENUTZER_HILFE.into());
    }
    let store = Store::connect(&cfg.database_url).await?;
    let unbekannt = "Kein aktiver Zugang mit dieser Adresse.";
    if befehl == "link" {
        let (_, token) =
            newsletter::benutzer::link_anfordern(&store, email, "server", chrono::Utc::now())
                .await?
                .ok_or(unbekannt)?;
        println!(
            "{}",
            newsletter::links::einrichten_link(&cfg.public_url, &token)
        );
    } else {
        let z = newsletter::anmeldung::zugang_nach_email(&store, email)
            .await?
            .ok_or(unbekannt)?;
        newsletter::benutzer::zweite_stufe_vom_server_aus(&store, z.id, chrono::Utc::now()).await?;
        println!("Zweite Stufe ist ausgeschaltet. Alle Anmeldungen dieser Person sind beendet.");
    }
    Ok(())
}

/// Werkzeuge des Assistenten mit der Konfiguration aus der Umgebung.
fn mcp_server(
    cfg: &Config,
    store: Store,
    mailer: Arc<dyn newsletter::mailer::Mailer>,
    installation: Arc<newsletter::installation::Installation>,
) -> Result<newsletter::mcp::Server, Fehler> {
    Ok(newsletter::mcp::Server {
        store,
        mailer,
        key: cfg.schluessel.clone(),
        settings: versand_settings(cfg),
        pruefadressen: Vec::new(),
        rueckmeldung: Vec::new(),
        // Fester Einhängeort im Stack; die Variable ist nur ein Testhaken.
        import_dir: std::env::var_os("NEWSLETTER_MCP_IMPORT_DIR")
            .filter(|v| !v.is_empty())
            .map(Into::into)
            .or_else(|| {
                let fest = std::path::PathBuf::from("/import");
                fest.is_dir().then_some(fest)
            }),
        installation,
    })
}

/// Unterkommando `mcp`: dieselben Werkzeuge über stdio, nur für lokale Tests (im Betrieb `/mcp`).
async fn mcp(cfg: &Config) -> Result<(), Fehler> {
    let store = Store::connect(&cfg.database_url).await?;
    let installation = newsletter::installation::Installation::neu(
        false,
        vec![],
        newsletter::proxy::TrustedProxies::default(),
    );
    installation.interne_ziele_erlauben(cfg.mailserver_intern);
    installation.link_check_local(cfg.link_check_local.then(|| cfg.listen.clone()));
    env_uebernehmen(cfg, &store, &installation).await?;
    let server = mcp_server(
        cfg,
        store,
        Arc::new(SmtpMailer::new(
            cfg.schluessel.clone(),
            installation.clone(),
        )),
        installation,
    )?;
    server
        .run(
            tokio::io::BufReader::new(tokio::io::stdin()),
            tokio::io::stdout(),
        )
        .await?;
    Ok(())
}

const IMPORT_HILFE: &str = "Aufruf:
  newsletter import mailchimp [--zip ZIP] [--angemeldet CSV] [--abgemeldet CSV] [--bereinigt CSV]
      [--zeitzone IANA, Standard Europe/Berlin] [--einwilligung-version TEXT, Standard mailchimp-import]
      [--ohne-bestaetigung uebernehmen|ueberspringen] [--json] [--ausfuehren]
  --zip nimmt das ZIP aus Mailchimp, wie es heruntergeladen wurde. Mindestens eine Datei. Ohne --ausfuehren ist es ein Trockenlauf: nichts wird gespeichert.
  Braucht nur DATABASE_URL; es werden keine Mails verschickt.";

/// Unterkommando `import mailchimp`: liest die Exportdateien und gleicht sie mit der Datenbank ab.
async fn import(args: &[String]) -> Result<(), Fehler> {
    use newsletter::import::{self, Art, Optionen};
    if args.first().map(String::as_str) != Some("mailchimp") {
        return Err(IMPORT_HILFE.into());
    }
    let mut dateien: Vec<(Art, String)> = vec![];
    let mut tz = import::DEFAULT_TIMEZONE;
    let mut opt = Optionen {
        einwilligung_version: import::SOURCE.into(),
        ohne_bestaetigung_ueberspringen: false,
        ausfuehren: false,
        // Die Kommandozeile gehört dem Betreiber des Servers: alle Newsletter.
        umfang: newsletter::rechte::Umfang::Alle,
        ziel: None,
    };
    let mut zips: Vec<String> = vec![];
    let mut json = false;
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        let mut wert = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{a}: Wert fehlt\n{IMPORT_HILFE}"))
        };
        match a.as_str() {
            "--zip" => zips.push(wert()?),
            "--angemeldet" => dateien.push((Art::Angemeldet, wert()?)),
            "--abgemeldet" => dateien.push((Art::Abgemeldet, wert()?)),
            "--bereinigt" => dateien.push((Art::Bereinigt, wert()?)),
            "--zeitzone" => {
                let v = wert()?;
                tz = v
                    .parse()
                    .map_err(|_| format!("--zeitzone: unbekannte Zeitzone {v:?}"))?;
            }
            "--einwilligung-version" => {
                let v = wert()?.trim().to_string();
                if v.is_empty() || v.chars().count() > 64 {
                    return Err("--einwilligung-version: 1 bis 64 Zeichen".into());
                }
                opt.einwilligung_version = v;
            }
            "--ohne-bestaetigung" => {
                opt.ohne_bestaetigung_ueberspringen = match wert()?.as_str() {
                    "uebernehmen" => false,
                    "ueberspringen" => true,
                    v => {
                        return Err(format!(
                            "--ohne-bestaetigung: uebernehmen oder ueberspringen, nicht {v:?}"
                        )
                        .into());
                    }
                }
            }
            "--json" => json = true,
            "--ausfuehren" => opt.ausfuehren = true,
            _ => return Err(format!("unbekannte Angabe {a:?}\n{IMPORT_HILFE}").into()),
        }
    }
    if dateien.is_empty() && zips.is_empty() {
        return Err(format!(
            "mindestens eine Datei nötig (--zip, --angemeldet, --abgemeldet oder --bereinigt)\n{IMPORT_HILFE}"
        )
        .into());
    }
    // Erst alle Dateien vollständig lesen; ein Fehler bricht ab, bevor etwas gespeichert wird.
    let datei = |pfad: &String| -> Result<(Vec<u8>, String), String> {
        let daten = std::fs::read(pfad).map_err(|e| format!("{pfad}: {e}"))?;
        let name = std::path::Path::new(pfad)
            .file_name()
            .map_or(pfad.clone(), |n| n.to_string_lossy().into_owned());
        Ok((daten, name))
    };
    let mut gelesen = vec![];
    let mut ausgelassen = vec![];
    for pfad in &zips {
        let (daten, name) = datei(pfad)?;
        let export = import::zip_lesen(&name, &daten, tz)?;
        gelesen.extend(export.dateien);
        ausgelassen.extend(export.ausgelassen);
    }
    for (art, pfad) in &dateien {
        let (daten, name) = datei(pfad)?;
        gelesen.push(import::lesen(*art, &name, &daten, tz)?);
    }
    let store = Store::connect(&database_url()?).await?;
    let mut bericht = import::importieren(&store, gelesen, &opt, chrono::Utc::now()).await?;
    bericht.ausgelassen = ausgelassen;
    if json {
        println!("{}", serde_json::to_string_pretty(&bericht)?);
    } else {
        print!("{}", bericht.text());
        if !bericht.gespeichert {
            println!("Zum Speichern mit --ausfuehren wiederholen.");
        }
    }
    Ok(())
}

/// Datenbank für Unterkommandos, die nur sie brauchen.
fn database_url() -> Result<String, Fehler> {
    Ok(newsletter::config::datenbank_url(&|k| {
        std::env::var(k).ok()
    })?)
}

async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = term => {} }
    tracing::info!("fahre herunter");
}
