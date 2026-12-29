//! Fake DNS and SMTP servers on 127.0.0.1 for the mail server check.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, UdpSocket};

const A: u16 = 1;
const CNAME: u16 = 5;
const AAAA: u16 = 28;
const TXT: u16 = 16;
const MX: u16 = 15;

fn wire_name(name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for label in name.split('.').filter(|l| !l.is_empty()) {
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
    }
    out.push(0);
    out
}

/// The entries of a fake DNS; a test may change them while the server runs.
pub type Table = Arc<Mutex<HashMap<String, Vec<String>>>>;

/// Answers `TXT <name>`, `MX <name>`, `A <name>`, `AAAA <name>` and `CNAME <name>` from the table; names that are not
/// listed do not exist. A `SILENT <name>` entry gets no answer at all, a `FAIL <name>` entry a server failure. Two extra
/// keys stand for a broken name service: `DOWN` answers every question with a server failure, `LIE` answers every
/// address question for an unknown name with its value (a name service that invents answers).
pub async fn dns(table: &[(&str, &[&str])]) -> SocketAddr {
    let table: HashMap<String, Vec<String>> = table
        .iter()
        .map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect()))
        .collect();
    dns_from(Arc::new(Mutex::new(table))).await
}

/// Like [`dns`], reading the table anew for every question.
pub async fn dns_from(table: Table) -> SocketAddr {
    let socket = UdpSocket::bind("127.0.0.1:0").await.expect("DNS socket");
    let address = socket.local_addr().expect("DNS address");
    tokio::spawn(async move {
        let mut buf = [0u8; 1500];
        while let Ok((n, peer)) = socket.recv_from(&mut buf).await {
            let q = &buf[..n];
            let mut i = 12;
            let mut labels = Vec::new();
            while q[i] != 0 {
                let len = q[i] as usize;
                labels.push(String::from_utf8_lossy(&q[i + 1..i + 1 + len]).to_lowercase());
                i += 1 + len;
            }
            let kind = u16::from_be_bytes([q[i + 1], q[i + 2]]);
            let question = &q[12..i + 5];
            let name = labels.join(".");
            let listed = |mark: &str| {
                let table = table.lock().expect("table");
                table.contains_key(&format!("{mark} {name}"))
            };
            if listed("SILENT") {
                continue;
            }
            if listed("FAIL") {
                let mut out = q[..2].to_vec();
                out.extend_from_slice(&[0x81, 0x82, 0, 1, 0, 0, 0, 0, 0, 0]);
                out.extend_from_slice(question);
                let _ = socket.send_to(&out, peer).await;
                continue;
            }
            let prefix = match kind {
                TXT => "TXT",
                MX => "MX",
                A => "A",
                CNAME => "CNAME",
                AAAA => "AAAA",
                _ => "",
            };
            let (answers, exists, down) = {
                let table = table.lock().expect("table");
                let exists = table.keys().any(|k| k.ends_with(&format!(" {name}")));
                let answers = table.get(&format!("{prefix} {name}")).cloned();
                let lie = table.get("LIE").filter(|_| !exists && kind == A).cloned();
                (
                    answers.or(lie.clone()),
                    exists || lie.is_some(),
                    table.contains_key("DOWN"),
                )
            };
            let answers = answers.filter(|_| !down);
            let mut out = q[..2].to_vec();
            out.extend_from_slice(match (down, exists) {
                (true, _) => &[0x81, 0x82],
                (false, true) => &[0x81, 0x80],
                (false, false) => &[0x81, 0x83],
            });
            out.extend_from_slice(&[0, 1]);
            out.extend_from_slice(&(answers.as_ref().map_or(0, Vec::len) as u16).to_be_bytes());
            out.extend_from_slice(&[0, 0, 0, 0]);
            out.extend_from_slice(question);
            for value in answers.into_iter().flatten() {
                let data = if kind == MX {
                    let (preference, host) = value.split_once(' ').expect("MX value");
                    let mut d = preference
                        .parse::<u16>()
                        .expect("MX")
                        .to_be_bytes()
                        .to_vec();
                    d.extend(wire_name(host));
                    d
                } else if kind == CNAME {
                    wire_name(&value)
                } else if kind == A {
                    value
                        .parse::<std::net::Ipv4Addr>()
                        .expect("A value")
                        .octets()
                        .to_vec()
                } else if kind == AAAA {
                    value
                        .parse::<std::net::Ipv6Addr>()
                        .expect("AAAA value")
                        .octets()
                        .to_vec()
                } else {
                    value
                        .as_bytes()
                        .chunks(255)
                        .flat_map(|c| std::iter::once(c.len() as u8).chain(c.iter().copied()))
                        .collect()
                };
                out.extend_from_slice(&[0xc0, 0x0c]);
                out.extend_from_slice(&kind.to_be_bytes());
                out.extend_from_slice(&[0, 1, 0, 0, 0, 0]);
                out.extend_from_slice(&(data.len() as u16).to_be_bytes());
                out.extend(data);
            }
            let _ = socket.send_to(&out, peer).await;
        }
    });
    address
}

/// A plain SMTP server that remembers every command; `reject_sender` refuses `MAIL FROM`.
pub async fn smtp(reject_sender: bool) -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("SMTP socket");
    let port = listener.local_addr().expect("SMTP address").port();
    let commands = Arc::new(Mutex::new(Vec::new()));
    let seen = commands.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let seen = seen.clone();
            tokio::spawn(async move {
                let (read, mut write) = stream.into_split();
                let mut lines = BufReader::new(read).lines();
                let _ = write.write_all(b"220 fake.example.test ESMTP\r\n").await;
                while let Ok(Some(line)) = lines.next_line().await {
                    seen.lock().expect("commands").push(line.clone());
                    let upper = line.to_uppercase();
                    let answer: &str = if upper.starts_with("EHLO") {
                        "250-fake.example.test\r\n250 8BITMIME\r\n"
                    } else if upper.starts_with("MAIL FROM") && reject_sender {
                        "550 5.7.1 sender not allowed\r\n"
                    } else if upper.starts_with("QUIT") {
                        "221 bye\r\n"
                    } else {
                        "250 OK\r\n"
                    };
                    let _ = write.write_all(answer.as_bytes()).await;
                    if upper.starts_with("QUIT") {
                        break;
                    }
                }
            });
        }
    });
    (port, commands)
}
