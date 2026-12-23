//! The public IP lists of the built-in bot check (card 91DB21BA): fetched once a day, only while a newsletter has one
//! switched on, and handed to the core. A visitor address never leaves this program.
//! shortcut: the lists live in memory and are fetched again after a restart; keep a copy in the database if the
//! sources ever turn out to be unreachable for days.

use std::time::Duration;

use verification::settings::IpList;

pub const ALL: [IpList; 3] = [IpList::Tor, IpList::SpamhausDrop, IpList::Datacenter];
const LARGEST_FILE: usize = 10 * 1024 * 1024;

/// Name in settings, the API and MCP.
pub fn key(list: IpList) -> &'static str {
    list.name()
}

fn urls(list: IpList) -> String {
    let (variable, default) = match list {
        IpList::Tor => (
            "NEWSLETTER_IP_LIST_TOR",
            "https://check.torproject.org/torbulkexitlist",
        ),
        IpList::SpamhausDrop => (
            "NEWSLETTER_IP_LIST_SPAMHAUS_DROP",
            "https://www.spamhaus.org/drop/drop.txt,https://www.spamhaus.org/drop/dropv6.txt",
        ),
        IpList::Datacenter => (
            "NEWSLETTER_IP_LIST_DATACENTER",
            "https://raw.githubusercontent.com/X4BNet/lists_vpn/main/output/datacenter/ipv4.txt,\
             https://raw.githubusercontent.com/X4BNet/lists_vpn/main/output/datacenter/ipv6.txt",
        ),
    };
    std::env::var(variable).unwrap_or_else(|_| default.into())
}

/// `https` only; plain `http` for this machine (a local mirror, tests).
fn allowed(url: &str) -> bool {
    url.starts_with("https://")
        || url
            .strip_prefix("http://127.0.0.1:")
            .is_some_and(|rest| !rest.contains('@'))
}

/// The files of one list as downloaded.
pub async fn fetch(list: IpList) -> Result<Vec<String>, String> {
    // A redirect could leave https, so none is followed.
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("newsletter")
        .build()
        .map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for url in urls(list).split(',').map(str::trim) {
        if !allowed(url) {
            return Err(format!("{url}: only https addresses"));
        }
        let mut answer = client.get(url).send().await.map_err(|e| e.to_string())?;
        if !answer.status().is_success() {
            return Err(format!("{url}: HTTP {}", answer.status()));
        }
        let mut body = Vec::new();
        while let Some(part) = answer.chunk().await.map_err(|e| e.to_string())? {
            body.extend_from_slice(&part);
            if body.len() > LARGEST_FILE {
                return Err(format!("{url}: larger than 10 MB"));
            }
        }
        files.push(String::from_utf8(body).map_err(|_| format!("{url}: not text"))?);
    }
    Ok(files)
}
