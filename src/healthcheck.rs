//! Subcommand `newsletter healthcheck`: queries `/ready` of the running program.
//! For container health checks in the runtime image, which has neither a shell nor curl.

use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Address under which the running program is reachable locally: a wildcard address
/// (`0.0.0.0`, `[::]`) from `NEWSLETTER_LISTEN` is replaced by the loopback address.
pub fn target(listen: &str) -> Result<String, String> {
    let addr: std::net::SocketAddr = listen
        .parse()
        .map_err(|_| format!("NEWSLETTER_LISTEN invalid: {listen:?}"))?;
    let ip = match addr.ip() {
        std::net::IpAddr::V4(v) if v.is_unspecified() => std::net::Ipv4Addr::LOCALHOST.into(),
        std::net::IpAddr::V6(v) if v.is_unspecified() => std::net::Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    };
    Ok(std::net::SocketAddr::new(ip, addr.port()).to_string())
}

/// Checks `GET /ready` at `listen`; `Ok` only on status 200.
pub async fn check(listen: &str) -> Result<(), String> {
    let target = target(listen)?;
    let query = async {
        let mut s = tokio::net::TcpStream::connect(&target).await?;
        s.write_all(b"GET /ready HTTP/1.0\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await?;
        let mut response = Vec::new();
        s.read_to_end(&mut response).await?;
        Ok::<_, std::io::Error>(response)
    };
    let response = tokio::time::timeout(std::time::Duration::from_secs(5), query)
        .await
        .map_err(|_| format!("{target}: no response within 5 s"))?
        .map_err(|e| format!("{target}: {e}"))?;
    let line = String::from_utf8_lossy(&response);
    let line = line.lines().next().unwrap_or_default();
    match line.split_whitespace().nth(1) {
        Some("200") => Ok(()),
        _ => Err(format!("{target}/ready: {line:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_becomes_loopback() {
        assert_eq!(target("0.0.0.0:8080").unwrap(), "127.0.0.1:8080");
        assert_eq!(target("[::]:9000").unwrap(), "[::1]:9000");
        assert_eq!(target("127.0.0.1:4000").unwrap(), "127.0.0.1:4000");
        assert_eq!(target("10.1.2.3:80").unwrap(), "10.1.2.3:80");
        assert!(target("no-port").is_err());
        assert!(target("0.0.0.0:x").is_err());
    }

    /// One-shot server that answers one request with `response` and returns the request.
    async fn server(response: &'static str) -> (String, tokio::task::JoinHandle<String>) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let h = tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let mut buf = vec![0u8; 1024];
            let n = s.read(&mut buf).await.unwrap();
            s.write_all(response.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&buf[..n]).into_owned()
        });
        (addr, h)
    }

    #[tokio::test]
    async fn status_200_is_healthy() {
        let (addr, h) = server("HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok").await;
        check(&addr).await.unwrap();
        assert!(h.await.unwrap().starts_with("GET /ready HTTP/1."));
    }

    #[tokio::test]
    async fn other_status_is_unhealthy() {
        let (addr, _h) = server("HTTP/1.1 503 Service Unavailable\r\n\r\n").await;
        let e = check(&addr).await.unwrap_err();
        assert!(e.contains("503"), "{e}");
    }

    #[tokio::test]
    async fn unreachable_is_unhealthy() {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        assert!(check(&format!("127.0.0.1:{port}")).await.is_err());
    }
}
