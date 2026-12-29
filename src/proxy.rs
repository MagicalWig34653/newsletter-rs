//! Real reader IP behind our own proxies: `X-Forwarded-For` only counts when the connection comes from a
//! trusted proxy (private networks, plus the additions from the administration).

use std::net::IpAddr;

/// A network in CIDR notation (a single address is a network with the full prefix length).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Network {
    pub addr: IpAddr,
    pub prefix: u8,
}

/// Trusted proxies; empty = trust no header.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustedProxies(pub Vec<Network>);

impl TrustedProxies {
    /// Reads a comma-separated list of addresses and networks (IPv4 and IPv6). Empty is allowed;
    /// every invalid entry is an error.
    pub fn parse(s: &str) -> Result<Self, String> {
        if s.trim().is_empty() {
            return Ok(Self::default());
        }
        s.split(',')
            .map(|e| {
                Network::parse(e.trim()).ok_or_else(|| {
                    format!(
                        "Proxy-Adressen: ungültiger Eintrag {:?} (erwartet IP-Adresse oder Netz wie 10.0.0.0/8)",
                        e.trim()
                    )
                })
            })
            .collect::<Result<_, _>>()
            .map(TrustedProxies)
    }

    /// The proxies the program trusts without any entry: connections from private networks (Docker network, 10/8,
    /// 172.16/12, 192.168/16, loopback, IPv6 fc00::/7 and ::1) plus the additions from the administration. If the
    /// connection comes straight from the internet, `X-Forwarded-For` is ignored.
    pub fn automatic(extra: TrustedProxies) -> Self {
        let mut networks: Vec<Network> = [
            "127.0.0.0/8",
            "10.0.0.0/8",
            "172.16.0.0/12",
            "192.168.0.0/16",
            "::1",
            "fc00::/7",
        ]
        .iter()
        .filter_map(|n| Network::parse(n))
        .collect();
        networks.extend(extra.0);
        TrustedProxies(networks)
    }

    /// Without the networks that count as proxy automatically anyway (e.g. 10.0.0.0/8 or the Docker network): this
    /// way only real additions remain in the administration.
    pub fn without_automatic(self) -> Self {
        let auto = Self::automatic(Self::default());
        TrustedProxies(
            self.0
                .into_iter()
                .filter(|n| {
                    !auto
                        .0
                        .iter()
                        .any(|a| a.contains(n.addr.to_canonical()) && n.prefix >= a.prefix)
                })
                .collect(),
        )
    }

    /// Whether the address belongs to a trusted proxy.
    pub fn contains(&self, ip: IpAddr) -> bool {
        let ip = ip.to_canonical();
        self.0.iter().any(|n| n.contains(ip))
    }

    /// IP address of the reader: if the connection (`peer`) comes from a trusted proxy, `X-Forwarded-For` (all
    /// header lines in order) is read from right to left and the first entry that is not a trusted proxy is
    /// taken. Otherwise, with an empty or invalid chain, the address of the connection applies.
    pub fn client_ip<'a>(&self, peer: IpAddr, xff: impl IntoIterator<Item = &'a str>) -> IpAddr {
        let peer = peer.to_canonical();
        if !self.contains(peer) {
            return peer;
        }
        let chain: Vec<&str> = xff.into_iter().flat_map(|h| h.split(',')).collect();
        let mut outermost = None;
        for e in chain.iter().rev() {
            let Some(ip) = entry(e.trim()) else {
                return peer;
            };
            if !self.contains(ip) {
                return ip;
            }
            outermost = Some(ip);
        }
        outermost.unwrap_or(peer)
    }
}

/// One entry from `X-Forwarded-For`: address, also with port (`1.2.3.4:5678`, `[2001:db8::1]:443`).
fn entry(e: &str) -> Option<IpAddr> {
    e.parse::<IpAddr>()
        .or_else(|_| e.parse::<std::net::SocketAddr>().map(|s| s.ip()))
        .ok()
        .map(|ip| ip.to_canonical())
}

impl std::fmt::Display for Network {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let full = if self.addr.is_ipv4() { 32 } else { 128 };
        if self.prefix == full {
            write!(f, "{}", self.addr)
        } else {
            write!(f, "{}/{}", self.addr, self.prefix)
        }
    }
}

impl Network {
    fn parse(e: &str) -> Option<Self> {
        let (a, p) = match e.split_once('/') {
            Some((a, p)) => (a, Some(p)),
            None => (e, None),
        };
        let addr: IpAddr = a.parse().ok()?;
        let max = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = match p {
            None => max,
            Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => p.parse().ok()?,
            Some(_) => return None,
        };
        if prefix > max {
            return None;
        }
        // A single mapped IPv4 address (::ffff:a.b.c.d) counts as IPv4; networks stay as they are.
        Some(match p {
            None => {
                let addr = addr.to_canonical();
                let prefix = if addr.is_ipv4() { 32 } else { 128 };
                Network { addr, prefix }
            }
            Some(_) => Network { addr, prefix },
        })
    }

    fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr, ip) {
            (IpAddr::V4(n), IpAddr::V4(i)) => {
                let mask = u32::MAX
                    .checked_shl(32 - u32::from(self.prefix))
                    .unwrap_or(0);
                u32::from(n) & mask == u32::from(i) & mask
            }
            (IpAddr::V6(n), IpAddr::V6(i)) => {
                let mask = u128::MAX
                    .checked_shl(128 - u32::from(self.prefix))
                    .unwrap_or(0);
                u128::from(n) & mask == u128::from(i) & mask
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn list(s: &str) -> TrustedProxies {
        TrustedProxies::parse(s).unwrap()
    }

    #[test]
    fn parse_list() {
        assert_eq!(list(""), TrustedProxies::default());
        assert_eq!(list("  "), TrustedProxies::default());
        let l = list(" 10.0.0.0/8, 192.0.2.1 ,2001:db8::/32,::1");
        assert_eq!(l.0.len(), 4);
        assert_eq!(
            l.0[1],
            Network {
                addr: ip("192.0.2.1"),
                prefix: 32
            }
        );
        assert_eq!(
            l.0[3],
            Network {
                addr: ip("::1"),
                prefix: 128
            }
        );
        for invalid in [
            "abc",
            "10.0.0.0/33",
            "2001:db8::/129",
            "10.0.0.1/",
            "/8",
            "10.0.0.0/8,,192.0.2.1",
            "10.0.0.0/x",
            "999.1.1.1",
        ] {
            let e = TrustedProxies::parse(invalid).unwrap_err();
            assert!(e.contains("Proxy-Adressen"), "{invalid}: {e}");
        }
    }

    #[test]
    fn networks_contain() {
        let l = list("10.0.0.0/8, 192.0.2.1, 2001:db8::/32, 172.16.0.0/12");
        assert!(l.contains(ip("10.255.1.2")));
        assert!(!l.contains(ip("11.0.0.1")));
        assert!(l.contains(ip("192.0.2.1")));
        assert!(!l.contains(ip("192.0.2.2")));
        assert!(l.contains(ip("172.31.255.255")));
        assert!(!l.contains(ip("172.32.0.0")));
        assert!(l.contains(ip("2001:db8:ffff::1")));
        assert!(!l.contains(ip("2001:db9::1")));
        // IPv4 mapped into IPv6 (dual-stack socket) counts like IPv4
        assert!(l.contains(ip("::ffff:10.1.2.3")));
        assert!(list("0.0.0.0/0").contains(ip("203.0.113.9")));
        assert!(list("::ffff:10.0.0.1").contains(ip("10.0.0.1")));
        assert!(
            !list("::ffff:10.0.0.0/104").contains(ip("10.0.0.1")),
            "no overflow"
        );
        assert!(!list("0.0.0.0/0").contains(ip("2001:db8::1")));
    }

    #[test]
    fn empty_list_trusts_no_header() {
        let l = TrustedProxies::default();
        assert_eq!(
            l.client_ip(ip("192.0.2.1"), ["198.51.100.7"]),
            ip("192.0.2.1")
        );
    }

    #[test]
    fn forged_header_from_foreign_address() {
        let l = list("10.0.0.0/8");
        assert_eq!(
            l.client_ip(ip("203.0.113.5"), ["198.51.100.7, 10.0.0.1"]),
            ip("203.0.113.5")
        );
    }

    #[test]
    fn one_proxy_hop() {
        let l = list("10.0.0.1");
        // The reader added something on the left; that does not count.
        assert_eq!(
            l.client_ip(ip("10.0.0.1"), ["1.1.1.1, 198.51.100.7"]),
            ip("198.51.100.7")
        );
    }

    #[test]
    fn two_proxy_hops() {
        let l = list("10.0.0.0/8, 192.0.2.1");
        assert_eq!(
            l.client_ip(ip("10.0.0.2"), ["203.0.113.1, 198.51.100.7, 192.0.2.1"]),
            ip("198.51.100.7")
        );
        // split across two header lines
        assert_eq!(
            l.client_ip(ip("10.0.0.2"), ["203.0.113.1, 198.51.100.8", "192.0.2.1"]),
            ip("198.51.100.8")
        );
    }

    #[test]
    fn ipv6() {
        let l = list("2001:db8::/32");
        assert_eq!(
            l.client_ip(ip("2001:db8::10"), ["2001:db8:1::5, 2001:db9::7"]),
            ip("2001:db9::7")
        );
        assert_eq!(
            l.client_ip(ip("::ffff:192.0.2.1"), ["198.51.100.7"]),
            ip("192.0.2.1"),
            "foreign connection, address without IPv6 mapping"
        );
        assert_eq!(
            list("::1").client_ip(ip("::1"), ["[2001:db9::7]:4711"]),
            ip("2001:db9::7")
        );
    }

    #[test]
    fn empty_or_invalid_chain() {
        let l = list("10.0.0.1");
        let peer = ip("10.0.0.1");
        assert_eq!(l.client_ip(peer, []), peer);
        assert_eq!(l.client_ip(peer, [""]), peer);
        assert_eq!(l.client_ip(peer, [" , "]), peer);
        assert_eq!(l.client_ip(peer, ["198.51.100.7, unknown"]), peer);
        assert_eq!(l.client_ip(peer, ["198.51.100.7, 300.1.1.1"]), peer);
        // only trusted entries: the outermost counts
        assert_eq!(l.client_ip(peer, ["10.0.0.1"]), peer);
        assert_eq!(
            l.client_ip(peer, ["198.51.100.7, 10.0.0.1"]),
            ip("198.51.100.7")
        );
        // port on the entry
        assert_eq!(l.client_ip(peer, ["198.51.100.7:5678"]), ip("198.51.100.7"));
    }
}
