use newsletter::config::Config;
use newsletter::mailer::SmtpMailer;
use newsletter::store::Store;
use newsletter::versand;
use newsletter::web::{Options, router};
use std::net::SocketAddr;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    if let Err(e) = run().await {
        tracing::error!("Abbruch: {e}");
        std::process::exit(1);
    }
}

type Fehler = Box<dyn std::error::Error>;

fn versand_settings(cfg: &Config) -> versand::Settings {
    versand::Settings {
        limits: versand::Limits {
            per_minute: cfg.sending.per_minute,
            per_hour: cfg.sending.per_hour,
            per_day: cfg.sending.per_day,
        },
        max_attempts: cfg.sending.max_attempts,
        public_url: cfg.public_url.clone(),
        sender_name: cfg.sender_name.clone(),
    }
}

async fn run() -> Result<(), Fehler> {
    let cfg = Config::from_env()?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("campaign") {
        return campaign(&cfg, &args[1..]).await;
    }
    let store = Store::connect(&cfg.database_url).await?;
    let mailer: Arc<dyn newsletter::mailer::Mailer> =
        Arc::new(SmtpMailer::new(&cfg.smtp, &cfg.sender_name)?);
    versand::spawn(
        store.clone(),
        mailer.clone(),
        versand_settings(&cfg),
        std::time::Duration::from_millis(cfg.sending.poll_ms),
    );
    let app = router(Options {
        store,
        mailer,
        public_url: cfg.public_url.clone(),
        consent_version: cfg.consent_version.clone(),
        sender_name: cfg.sender_name.clone(),
        accent_color: cfg.accent_color.clone(),
        texts: cfg.texts.clone(),
        trust_proxy: cfg.trust_proxy,
        signup_limit: 5,
        clock: Arc::new(chrono::Utc::now),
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
  newsletter campaign test ID ADRESSE    Test-Mail an genau diese Adresse
  newsletter campaign approve ID         Freigeben (legt die Sendungen an), gibt deren Zahl aus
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
        Ok((subject.clone(), text, html))
    };
    let store = Store::connect(&cfg.database_url).await?;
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
            let mailer = SmtpMailer::new(&cfg.smtp, &cfg.sender_name)?;
            versand::send_test(&store, &mailer, &versand_settings(cfg), id(1)?, to).await?;
        }
        Some("approve") => println!("{}", store.approve_campaign(id(1)?, now).await?),
        Some("pause") => store.pause_campaign(id(1)?).await?,
        Some("resume") => store.resume_campaign(id(1)?).await?,
        Some("report") => println!("{}", serde_json::to_string(&store.report(id(1)?).await?)?),
        _ => return Err(HILFE.into()),
    }
    Ok(())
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
