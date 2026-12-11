//! Echte Leser-IP hinter eigenen Proxys: `X-Forwarded-For` zählt nur, wenn die Verbindung von einem
//! vertrauenswürdigen Proxy kommt (private Netze, dazu die Zusätze aus der Verwaltung).

use std::net::IpAddr;

/// Ein Netz in CIDR-Schreibweise (eine einzelne Adresse ist ein Netz mit voller Präfixlänge).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Netz {
    pub addr: IpAddr,
    pub prefix: u8,
}

/// Vertrauenswürdige Proxys; leer = keinem Header trauen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustedProxies(pub Vec<Netz>);

impl TrustedProxies {
    /// Liest eine kommagetrennte Liste von Adressen und Netzen (IPv4 und IPv6). Leer ist erlaubt;
    /// jeder ungültige Eintrag ist ein Fehler.
    pub fn parse(s: &str) -> Result<Self, String> {
        if s.trim().is_empty() {
            return Ok(Self::default());
        }
        s.split(',')
            .map(|e| {
                Netz::parse(e.trim()).ok_or_else(|| {
                    format!(
                        "Proxy-Adressen: ungültiger Eintrag {:?} (erwartet IP-Adresse oder Netz wie 10.0.0.0/8)",
                        e.trim()
                    )
                })
            })
            .collect::<Result<_, _>>()
            .map(TrustedProxies)
    }

    /// Die Proxys, denen das Programm ohne Eintrag traut: Verbindungen aus privaten Netzen (Docker-Netz, 10/8,
    /// 172.16/12, 192.168/16, Loopback, IPv6 fc00::/7 und ::1) plus die Zusätze der Verwaltung. Kommt die Verbindung
    /// direkt aus dem Internet, wird `X-Forwarded-For` ignoriert.
    pub fn automatisch(zusatz: TrustedProxies) -> Self {
        let mut netze: Vec<Netz> = [
            "127.0.0.0/8",
            "10.0.0.0/8",
            "172.16.0.0/12",
            "192.168.0.0/16",
            "::1",
            "fc00::/7",
        ]
        .iter()
        .filter_map(|n| Netz::parse(n))
        .collect();
        netze.extend(zusatz.0);
        TrustedProxies(netze)
    }

    /// Ohne die Netze, die ohnehin automatisch als Proxy gelten (z. B. 10.0.0.0/8 oder das Docker-Netz): so bleiben
    /// in der Verwaltung nur echte Zusätze stehen.
    pub fn ohne_automatische(self) -> Self {
        let auto = Self::automatisch(Self::default());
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

    /// Ob die Adresse zu einem vertrauenswürdigen Proxy gehört.
    pub fn contains(&self, ip: IpAddr) -> bool {
        let ip = ip.to_canonical();
        self.0.iter().any(|n| n.contains(ip))
    }

    /// IP-Adresse des Lesers: Kommt die Verbindung (`peer`) von einem vertrauenswürdigen Proxy, wird
    /// `X-Forwarded-For` (alle Kopfzeilen in Reihenfolge) von rechts nach links gelesen und der erste
    /// Eintrag genommen, der kein vertrauenswürdiger Proxy ist. Sonst, bei leerer oder ungültiger
    /// Kette, gilt die Adresse der Verbindung.
    pub fn client_ip<'a>(&self, peer: IpAddr, xff: impl IntoIterator<Item = &'a str>) -> IpAddr {
        let peer = peer.to_canonical();
        if !self.contains(peer) {
            return peer;
        }
        let kette: Vec<&str> = xff.into_iter().flat_map(|h| h.split(',')).collect();
        let mut aeusserster = None;
        for e in kette.iter().rev() {
            let Some(ip) = eintrag(e.trim()) else {
                return peer;
            };
            if !self.contains(ip) {
                return ip;
            }
            aeusserster = Some(ip);
        }
        aeusserster.unwrap_or(peer)
    }
}

/// Ein Eintrag aus `X-Forwarded-For`: Adresse, auch mit Port (`1.2.3.4:5678`, `[2001:db8::1]:443`).
fn eintrag(e: &str) -> Option<IpAddr> {
    e.parse::<IpAddr>()
        .or_else(|_| e.parse::<std::net::SocketAddr>().map(|s| s.ip()))
        .ok()
        .map(|ip| ip.to_canonical())
}

impl std::fmt::Display for Netz {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let voll = if self.addr.is_ipv4() { 32 } else { 128 };
        if self.prefix == voll {
            write!(f, "{}", self.addr)
        } else {
            write!(f, "{}/{}", self.addr, self.prefix)
        }
    }
}

impl Netz {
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
        // Eine einzelne verpackte IPv4-Adresse (::ffff:a.b.c.d) gilt als IPv4; Netze bleiben, wie sie sind.
        Some(match p {
            None => {
                let addr = addr.to_canonical();
                let prefix = if addr.is_ipv4() { 32 } else { 128 };
                Netz { addr, prefix }
            }
            Some(_) => Netz { addr, prefix },
        })
    }

    fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr, ip) {
            (IpAddr::V4(n), IpAddr::V4(i)) => {
                let maske = u32::MAX
                    .checked_shl(32 - u32::from(self.prefix))
                    .unwrap_or(0);
                u32::from(n) & maske == u32::from(i) & maske
            }
            (IpAddr::V6(n), IpAddr::V6(i)) => {
                let maske = u128::MAX
                    .checked_shl(128 - u32::from(self.prefix))
                    .unwrap_or(0);
                u128::from(n) & maske == u128::from(i) & maske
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

    fn liste(s: &str) -> TrustedProxies {
        TrustedProxies::parse(s).unwrap()
    }

    #[test]
    fn liste_lesen() {
        assert_eq!(liste(""), TrustedProxies::default());
        assert_eq!(liste("  "), TrustedProxies::default());
        let l = liste(" 10.0.0.0/8, 192.0.2.1 ,2001:db8::/32,::1");
        assert_eq!(l.0.len(), 4);
        assert_eq!(
            l.0[1],
            Netz {
                addr: ip("192.0.2.1"),
                prefix: 32
            }
        );
        assert_eq!(
            l.0[3],
            Netz {
                addr: ip("::1"),
                prefix: 128
            }
        );
        for falsch in [
            "abc",
            "10.0.0.0/33",
            "2001:db8::/129",
            "10.0.0.1/",
            "/8",
            "10.0.0.0/8,,192.0.2.1",
            "10.0.0.0/x",
            "999.1.1.1",
        ] {
            let e = TrustedProxies::parse(falsch).unwrap_err();
            assert!(e.contains("Proxy-Adressen"), "{falsch}: {e}");
        }
    }

    #[test]
    fn netze_enthalten() {
        let l = liste("10.0.0.0/8, 192.0.2.1, 2001:db8::/32, 172.16.0.0/12");
        assert!(l.contains(ip("10.255.1.2")));
        assert!(!l.contains(ip("11.0.0.1")));
        assert!(l.contains(ip("192.0.2.1")));
        assert!(!l.contains(ip("192.0.2.2")));
        assert!(l.contains(ip("172.31.255.255")));
        assert!(!l.contains(ip("172.32.0.0")));
        assert!(l.contains(ip("2001:db8:ffff::1")));
        assert!(!l.contains(ip("2001:db9::1")));
        // IPv4 in IPv6 verpackt (Dual-Stack-Socket) zählt wie IPv4
        assert!(l.contains(ip("::ffff:10.1.2.3")));
        assert!(liste("0.0.0.0/0").contains(ip("203.0.113.9")));
        assert!(liste("::ffff:10.0.0.1").contains(ip("10.0.0.1")));
        assert!(
            !liste("::ffff:10.0.0.0/104").contains(ip("10.0.0.1")),
            "kein Überlauf"
        );
        assert!(!liste("0.0.0.0/0").contains(ip("2001:db8::1")));
    }

    #[test]
    fn leere_liste_traut_keinem_header() {
        let l = TrustedProxies::default();
        assert_eq!(
            l.client_ip(ip("192.0.2.1"), ["198.51.100.7"]),
            ip("192.0.2.1")
        );
    }

    #[test]
    fn gefaelschter_header_von_fremder_adresse() {
        let l = liste("10.0.0.0/8");
        assert_eq!(
            l.client_ip(ip("203.0.113.5"), ["198.51.100.7, 10.0.0.1"]),
            ip("203.0.113.5")
        );
    }

    #[test]
    fn eine_proxy_stufe() {
        let l = liste("10.0.0.1");
        // Der Leser hat links selbst etwas eingetragen; das zählt nicht.
        assert_eq!(
            l.client_ip(ip("10.0.0.1"), ["1.1.1.1, 198.51.100.7"]),
            ip("198.51.100.7")
        );
    }

    #[test]
    fn zwei_proxy_stufen() {
        let l = liste("10.0.0.0/8, 192.0.2.1");
        assert_eq!(
            l.client_ip(ip("10.0.0.2"), ["203.0.113.1, 198.51.100.7, 192.0.2.1"]),
            ip("198.51.100.7")
        );
        // auf zwei Kopfzeilen verteilt
        assert_eq!(
            l.client_ip(ip("10.0.0.2"), ["203.0.113.1, 198.51.100.8", "192.0.2.1"]),
            ip("198.51.100.8")
        );
    }

    #[test]
    fn ipv6() {
        let l = liste("2001:db8::/32");
        assert_eq!(
            l.client_ip(ip("2001:db8::10"), ["2001:db8:1::5, 2001:db9::7"]),
            ip("2001:db9::7")
        );
        assert_eq!(
            l.client_ip(ip("::ffff:192.0.2.1"), ["198.51.100.7"]),
            ip("192.0.2.1"),
            "fremde Verbindung, Adresse ohne IPv6-Verpackung"
        );
        assert_eq!(
            liste("::1").client_ip(ip("::1"), ["[2001:db9::7]:4711"]),
            ip("2001:db9::7")
        );
    }

    #[test]
    fn leere_oder_ungueltige_kette() {
        let l = liste("10.0.0.1");
        let peer = ip("10.0.0.1");
        assert_eq!(l.client_ip(peer, []), peer);
        assert_eq!(l.client_ip(peer, [""]), peer);
        assert_eq!(l.client_ip(peer, [" , "]), peer);
        assert_eq!(l.client_ip(peer, ["198.51.100.7, unbekannt"]), peer);
        assert_eq!(l.client_ip(peer, ["198.51.100.7, 300.1.1.1"]), peer);
        // nur vertrauenswürdige Einträge: der äußerste zählt
        assert_eq!(l.client_ip(peer, ["10.0.0.1"]), peer);
        assert_eq!(
            l.client_ip(peer, ["198.51.100.7, 10.0.0.1"]),
            ip("198.51.100.7")
        );
        // Port am Eintrag
        assert_eq!(l.client_ip(peer, ["198.51.100.7:5678"]), ip("198.51.100.7"));
    }
}
