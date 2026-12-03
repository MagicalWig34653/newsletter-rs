//! Unterkommando `newsletter healthcheck`: fragt `/healthz` des laufenden Programms ab.
//! Für Container-Healthchecks im Laufzeit-Abbild, das weder Shell noch curl enthält.

use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Adresse, unter der das laufende Programm lokal erreichbar ist: eine Platzhalter-Adresse
/// (`0.0.0.0`, `[::]`) aus `NEWSLETTER_LISTEN` wird durch die Loopback-Adresse ersetzt.
pub fn ziel(listen: &str) -> Result<String, String> {
    let addr: std::net::SocketAddr = listen
        .parse()
        .map_err(|_| format!("NEWSLETTER_LISTEN ungültig: {listen:?}"))?;
    let ip = match addr.ip() {
        std::net::IpAddr::V4(v) if v.is_unspecified() => std::net::Ipv4Addr::LOCALHOST.into(),
        std::net::IpAddr::V6(v) if v.is_unspecified() => std::net::Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    };
    Ok(std::net::SocketAddr::new(ip, addr.port()).to_string())
}

/// Prüft `GET /healthz` unter `listen`; `Ok` nur bei Status 200.
pub async fn pruefen(listen: &str) -> Result<(), String> {
    let ziel = ziel(listen)?;
    let abfrage = async {
        let mut s = tokio::net::TcpStream::connect(&ziel).await?;
        s.write_all(b"GET /healthz HTTP/1.0\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await?;
        let mut antwort = Vec::new();
        s.read_to_end(&mut antwort).await?;
        Ok::<_, std::io::Error>(antwort)
    };
    let antwort = tokio::time::timeout(std::time::Duration::from_secs(5), abfrage)
        .await
        .map_err(|_| format!("{ziel}: keine Antwort in 5 s"))?
        .map_err(|e| format!("{ziel}: {e}"))?;
    let zeile = String::from_utf8_lossy(&antwort);
    let zeile = zeile.lines().next().unwrap_or_default();
    match zeile.split_whitespace().nth(1) {
        Some("200") => Ok(()),
        _ => Err(format!("{ziel}/healthz: {zeile:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platzhalter_wird_loopback() {
        assert_eq!(ziel("0.0.0.0:8080").unwrap(), "127.0.0.1:8080");
        assert_eq!(ziel("[::]:9000").unwrap(), "[::1]:9000");
        assert_eq!(ziel("127.0.0.1:4000").unwrap(), "127.0.0.1:4000");
        assert_eq!(ziel("10.1.2.3:80").unwrap(), "10.1.2.3:80");
        assert!(ziel("kein-port").is_err());
        assert!(ziel("0.0.0.0:x").is_err());
    }

    /// Einmaliger Server, der auf eine Anfrage mit `antwort` reagiert und die Anfrage zurückgibt.
    async fn server(antwort: &'static str) -> (String, tokio::task::JoinHandle<String>) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let h = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = vec![0u8; 1024];
            let n = s.read(&mut buf).await.unwrap();
            s.write_all(antwort.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&buf[..n]).into_owned()
        });
        (addr, h)
    }

    #[tokio::test]
    async fn status_200_ist_gesund() {
        let (addr, h) = server("HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok").await;
        pruefen(&addr).await.unwrap();
        assert!(h.await.unwrap().starts_with("GET /healthz HTTP/1."));
    }

    #[tokio::test]
    async fn anderer_status_ist_krank() {
        let (addr, _h) = server("HTTP/1.1 503 Service Unavailable\r\n\r\n").await;
        let e = pruefen(&addr).await.unwrap_err();
        assert!(e.contains("503"), "{e}");
    }

    #[tokio::test]
    async fn nicht_erreichbar_ist_krank() {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert!(pruefen(&format!("127.0.0.1:{port}")).await.is_err());
    }
}
