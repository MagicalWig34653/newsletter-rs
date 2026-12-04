# Entscheidungen

Getroffene Entscheidungen mit Datum und Grund, neueste unten. Widerspricht ein neuer Auftrag einem Eintrag,
wird erst nachgefragt.

| Datum | Entscheidung | Grund |
|---|---|---|
| 4.12.2026 | Verwaltung und OAuth-Anmeldung des Assistenten (`/mcp`) gehen **nur per Passkey** (WebAuthn). Passwort-Anmeldung, `/verwaltung/passwort` und Argon2 sind entfernt. | Auftrag (Karte 37B8D811); gleiche Bauart wie Todolino, thermoctl und form-backend. Kein Passwort heißt nichts, was sich erraten, wiederverwenden oder abfischen lässt. |
| 4.12.2026 | Der erste Verwalter entsteht über `newsletter benutzer anlegen`, das einen **einmaligen Einrichtungslink** (60 Minuten) ausgibt. Weitere Personen kommen per Einladung (48 Stunden). | Kein Standardzugang auf dem Server; die Einladung braucht länger, weil Eingeladene sie oft nicht sofort öffnen. |
| 4.12.2026 | **Mehrere Passkeys** je Konto; der letzte lässt sich nicht entfernen (`409`). | Sonst sperrt man sich mit einem Klick aus. |
| 4.12.2026 | Ein **neuer Passkey** kommt über einen Link per Mail (60 Minuten, einmal): selbst angefordert über „Kein Passkey zur Hand?“ (Antwort immer gleich) oder von einem Verwalter geschickt. Das Einlösen beendet alle Sitzungen. | Ersatz für den früheren Passwort-Reset mit gleicher Sicherheit (Zugriff aufs Postfach); ohne ihn wäre ein verlorenes Handy beim einzigen Verwalter ein Server-Eingriff. |
| 4.12.2026 | Prüfung der Passkeys **im Programm selbst** (ES256 mit `p256`, CBOR mit `ciborium`) statt `webauthn-rs`. | `webauthn-rs` braucht OpenSSL; das bricht den Multi-Arch-Build (amd64 + arm64) ohne Systembibliotheken. Der Umfang (nur ES256, ohne Attestierung) ist klein und vollständig getestet. |
| 4.12.2026 | Regeln: auffindbare Schlüssel und Benutzerprüfung Pflicht, keine Attestierung; Challenge 5 Minuten, einmal, an Zweck und Person/Link gebunden; zurückfallender Zähler wird abgelehnt; nach außen gleiche Antwort für jeden Fehler, Grund nur im Log. | Übliche Mindestanforderungen; die gleiche Antwort verrät nicht, ob es eine Adresse oder einen Schlüssel gibt. |
| 4.12.2026 | Domain und Ursprung der Passkeys kommen aus `NEWSLETTER_PUBLIC_URL` (überschreibbar mit `NEWSLETTER_PASSKEY_RP_ID`/`_ORIGIN`). Ohne `https://` und Namen (außer `localhost`) sind Passkeys aus, das Programm warnt beim Start. | Browser lassen Passkeys nur so zu; Tests laufen deshalb unter `http://localhost`. |
