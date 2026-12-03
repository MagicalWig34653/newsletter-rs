use newsletter::config::Config;
use newsletter::mailer::SmtpMailer;
use newsletter::store::Store;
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

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = Config::from_env()?;
    let store = Store::connect(&cfg.database_url).await?;
    let mailer = SmtpMailer::new(&cfg.smtp, &cfg.sender_name)?;
    let app = router(Options {
        store,
        mailer: Arc::new(mailer),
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
