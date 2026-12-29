//! A fake IMAP mailbox on 127.0.0.1 (Mailpit speaks no IMAP): login, folder list, EXAMINE, UID SEARCH and UID FETCH.
//! It records every command, so a test can show that the program only reads.

use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

pub const PASSWORD: &str = "postfach-geheim";

#[derive(Default)]
pub struct Mailbox {
    /// (folder, raw mail); the UID is the position within the folder, from 1.
    pub mails: Vec<(String, String)>,
    /// Every command line received, without the tag.
    pub commands: Vec<String>,
}

pub type Shared = Arc<Mutex<Mailbox>>;

pub async fn start() -> (u16, Shared) {
    let shared = Shared::default();
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("IMAP socket");
    let port = listener.local_addr().expect("IMAP address").port();
    let served = shared.clone();
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            tokio::spawn(session(socket, served.clone()));
        }
    });
    (port, shared)
}

fn folder_mails(shared: &Shared, folder: &str) -> Vec<String> {
    let mailbox = shared.lock().expect("mailbox");
    mailbox
        .mails
        .iter()
        .filter(|(f, _)| f == folder)
        .map(|(_, m)| m.clone())
        .collect()
}

async fn session(socket: TcpStream, shared: Shared) {
    let (read, mut write) = socket.into_split();
    let mut lines = BufReader::new(read).lines();
    let mut folder = String::new();
    if write.write_all(b"* OK ready\r\n").await.is_err() {
        return;
    }
    while let Ok(Some(line)) = lines.next_line().await {
        let Some((tag, command)) = line.split_once(' ') else {
            return;
        };
        let upper = command.to_ascii_uppercase();
        if !upper.starts_with("LOGIN") {
            shared
                .lock()
                .expect("mailbox")
                .commands
                .push(command.into());
        }
        let mut out = String::new();
        if upper.starts_with("LOGIN") {
            if !command.contains(PASSWORD) {
                let _ = write
                    .write_all(format!("{tag} NO wrong password\r\n").as_bytes())
                    .await;
                continue;
            }
        } else if upper.starts_with("LIST") {
            out.push_str("* LIST (\\HasNoChildren) \"/\" \"INBOX\"\r\n");
            out.push_str("* LIST (\\HasNoChildren \\Junk) \"/\" \"Unerwuenscht\"\r\n");
        } else if upper.starts_with("EXAMINE") {
            folder = command[8..].trim().trim_matches('"').to_string();
            let n = folder_mails(&shared, &folder).len();
            out.push_str(&format!(
                "* {n} EXISTS\r\n* OK [UIDVALIDITY 7] ok\r\n* OK [UIDNEXT {}] ok\r\n",
                n + 1
            ));
        } else if upper.starts_with("UID SEARCH") {
            let from: usize = upper
                .rsplit_once("UID ")
                .and_then(|(_, r)| r.split(':').next())
                .and_then(|n| n.parse().ok())
                .unwrap_or(1);
            let uids: String = (from..=folder_mails(&shared, &folder).len())
                .map(|u| format!(" {u}"))
                .collect();
            out.push_str(&format!("* SEARCH{uids}\r\n"));
        } else if upper.starts_with("UID FETCH") {
            let set = command.split_whitespace().nth(2).unwrap_or_default();
            let mails = folder_mails(&shared, &folder);
            for uid in set.split(',').filter_map(|u| u.parse::<usize>().ok()) {
                let Some(mail) = mails.get(uid - 1) else {
                    continue;
                };
                let (part, data) = if upper.contains("HEADER") {
                    let end = mail.find("\r\n\r\n").map_or(mail.len(), |i| i + 4);
                    ("BODY[HEADER]", &mail[..end])
                } else {
                    ("BODY[]", mail.as_str())
                };
                out.push_str(&format!(
                    "* {uid} FETCH (UID {uid} {part} {{{}}}\r\n{data})\r\n",
                    data.len()
                ));
            }
        } else if upper.starts_with("LOGOUT") {
            let _ = write
                .write_all(format!("* BYE\r\n{tag} OK bye\r\n").as_bytes())
                .await;
            return;
        } else {
            let _ = write
                .write_all(format!("{tag} BAD not supported\r\n").as_bytes())
                .await;
            continue;
        }
        out.push_str(&format!("{tag} OK done\r\n"));
        if write.write_all(out.as_bytes()).await.is_err() {
            return;
        }
    }
}
