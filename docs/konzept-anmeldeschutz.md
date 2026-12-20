# Kurz-Konzept: Schutz vor automatischen Anmeldungen (Torwache als Modul, Karte C613767C)

Stand 20.12.2026. Grundlage sind Linos Vorgaben vom 20.12. (15:51, 16:02, 21:39, 21:45) und das Torwache-Konzept,
Abschnitt 15 („Ein Kern, zwei Betriebsarten“). Dieses Papier beschreibt nur den Einbau ins Newsletter-System.

## Ziel

Kunden schalten in den Einstellungen einen Schutz ein, der Programme abweist, die massenhaft Adressen eintragen. Menschen
merken davon kaum etwas: Der Browser löst vor dem Absenden eine kurze Rechenaufgabe, es gibt kein Bilderrätsel. Der Schutz
ersetzt Cloudflare Turnstile, damit Seiten schneller laden und keine Daten an Cloudflare gehen.

## 1. Kern mit Statistik (Torwache, Paket 6)

- Der ganze Ablauf liegt im Crate `verification`: Aufgabe, Lösung, Token, Rate, IP-Listen, Zählen, Statistik und die
  Antworten an den Browser. Das Newsletter-System ruft ihn direkt auf, ohne zweiten Dienst und ohne zweite Logik.
- Speichern übernimmt das Gastsystem über die Schnittstelle `Store`: Tokens genau einmal verbrauchen, Zahlen je Stunde und
  Tag ablegen und lesen. Im Newsletter sind das drei Tabellen (`signup_guard_settings`, `signup_guard_used`,
  `signup_guard_counts`).
- Statistik mit Verlauf: je Einbindung angenommen (ausgeschaltete Wege eingeschlossen) und abgewiesen (auch ohne Token),
  14 Tage je Stunde, gut ein Jahr je Tag. Was gezählt und wie lange behalten wird, entscheidet der Kern.
- Gleiche Kennzahlen wie der Angriffs-Einblick im Formular-Backend (Karte 74ECA104): „angenommen“ und „abgewiesen“ mit
  Grund. Wenn das Formular-Backend Torwache nutzt, liest der Angriffs-Einblick die abgewiesenen Prüfungen aus der
  Torwache-Statistik und zählt sie nicht noch einmal.

## 2. Modul im Newsletter

| Teil | Was | Wo |
|---|---|---|
| Einstellungen | Karte „Schutz vor automatischen Anmeldungen“: Hauptschalter, drei Wege, Adressen der Website, Speichern | Einstellungen |
| Statistik | je Weg Zahlen der letzten 30 Tage, Balken je Tag, Tabelle „Zahlen je Tag“, leere und Fehlerzustände | dieselbe Karte |
| Anmeldeseite | lädt das Widget nur, wenn der Weg geschützt ist; ohne Lösung lehnt der Server mit einem klaren Hinweis ab | `/anmelden` |
| Formulare | Einbettcode nutzt das eigene Widget statt Turnstile, sobald der Weg an ist | Formulare |
| MCP | `signup_protection` (lesen, Zusammenfassung je Weg) und `signup_protection_save` (ändern) | MCP |

Jede Funktion gibt es genau einmal in der Oberfläche und einmal per MCP. Im Standard ist der Schutz aus.

## 3. Schalter je Eingangsweg

| Weg | Woran erkannt | Ein | Aus |
|---|---|---|---|
| Anmeldeseite unter der Systemadresse | Aufruf über die Adresse des Programms | Aufgabe nötig | Anmeldung geht durch, wird als angenommen gezählt |
| Anmeldeseite unter Ihrer Domain | Aufruf über die eigene Domain des Kunden | wie oben; ohne eingerichtete Domain „noch nicht eingerichtet“ | wie oben |
| Formulare auf Ihrer Website | eingebettete Formulare und Anmeldungen, die Ihre Website mit der PHP-Bibliothek (SDK) weiterreicht; Aufgabe nur von den eingetragenen Adressen | Aufgabe nötig, Einbettcode neu kopieren | bisheriger Weg (Turnstile, wenn eingerichtet) |

Formulare brauchen mindestens eine Website-Adresse; ohne sie speichert die Karte nicht und sagt, was fehlt. Ohne eigene
Domain ist der Domain-Schalter gesperrt und zeigt „Noch nicht eingerichtet“.

**SDK (Linos Vorgabe „wenn möglich SDK“):** Anmeldungen über die PHP-Bibliothek (`subscribe`, `preregister`,
`submitForm`) kommen von der Website des Kunden und gehören deshalb zum Schalter „Formulare auf Ihrer Website“. Die
Aufgabe löst der Browser des Besuchers auf der Website, der Server der Website reicht die Antwort im bisherigen Feld
weiter; an der Bibliothek ändert sich nichts. Der Weg „Über Ihre Website (SDK)“ unter „Adresse in E-Mails“ zeigt nur die
Links aus den Mails (Bestätigen, Abmelden, Fotos) und nimmt keine Anmeldungen an; dort gibt es nichts zu schützen.

## Ansicht (Bilder aus dem Browser-Test)

- Aus: `bilder/signup-protection/settings-off-desktop-light.png`
- Adresse der Website fehlt: `bilder/signup-protection/settings-website-missing-desktop-light.png`
- Eingeschaltet: `bilder/signup-protection/settings-on-desktop-dark.png`
- Anmeldeseite mit gelöster Prüfung: `bilder/signup-protection/signup-page-solved-phone-dark.png`
- Statistik: `bilder/signup-protection/statistics-desktop-light.png`, `statistics-phone-dark.png`

Alle Zustände liegen je Rechner und Handy, hell und dunkel vor (`make protection-images`).

## Offen für Lino

- Turnstile ganz entfernen, sobald die Websites umgestellt sind? Bis dahin bleibt es für den PHP-Weg und für Formulare,
  bei denen der Schutz aus ist.
- Websites der Praxen (Formular-Backend): Umstieg mit neuer Adresse und Schlüssel, Änderungen als Diff zur Freigabe.
