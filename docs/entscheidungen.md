# Entscheidungen

Kurze Einträge: Datum, Entscheidung, Grund. Neue Einträge unten anhängen.

## 03.12.2026 – Leser-IP nur über eingetragene Proxys

**Entscheidung:** `X-Forwarded-For` zählt nur, wenn die Verbindung von einer Adresse aus
`NEWSLETTER_TRUSTED_PROXIES` kommt (CIDR, IPv4/IPv6), und wird von rechts gelesen (`src/proxy.rs`). Die alte
Schaltvariable `NEWSLETTER_TRUST_PROXY` bricht den Start ab.
**Grund:** Ein einfacher Schalter hätte jedem Absender erlaubt, eine fremde IP in Drosselung und
Einwilligungsnachweis vorzutäuschen.

## 04.12.2026 – Weitergereichte Anmeldung über den Website-Server: derselbe Weg

**Entscheidung:** Reicht der Server der Website die Anmeldung weiter, wird er mit seiner festen Adresse
in `NEWSLETTER_TRUSTED_PROXIES` eingetragen und setzt `X-Forwarded-For`. Kein zweiter Mechanismus (etwa ein
gemeinsames Geheimnis oder signierter Kopf). Ohne feste, eigene Adresse des Website-Servers gilt der Link
auf `/anmelden`.
**Grund:** Die Proxy-Liste löst das Problem schon fälschungssicher (eine Angabe zählt nur von eingetragenen
Absendern); ein zweiter Weg wäre doppelte Pflege. Beleg: E2E-Test
`n2_weitergereichte_anmeldung_ueber_den_website_server`.
