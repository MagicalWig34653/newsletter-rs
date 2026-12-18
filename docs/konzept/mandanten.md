# Konzept: Mandanten, Mailserver und Absender

Stand 5.12.2026 · Karte „Mandanten, Mailserver und Absender in der PWA verwalten“

**Auftrag (Lino, 5.12.):** „Die Mandantenverwaltung soll in der PWA einstellbar sein. Beim Setup wurde ich nach
dem Absendernamen gefragt. Das soll man alles je Mailserver einstellen können. Es soll nicht nur einen
Mailserver geben. Theoretisch soll das System viele Kunden, Mailserver, Newsletter usw. verwalten können.“

**Kurz:** Absender und Postausgang wandern aus der Server-Konfiguration in die Verwaltung. Es gibt beliebig viele
Mailserver, jeder mit eigenem Absender und eigener Versandgrenze; ein Newsletter wählt seinen Mailserver.
Alle Daten hängen ab sofort an einem *Mandanten* (einem Kunden), damit später mehrere Kunden auf einem System
laufen können, ohne dass Tabellen umgebaut werden. Die Einrichtung des Servers fragt nur noch Technik ab.

## 1. Datenmodell

```
Mandant (Kunde)
 ├── Mailserver (1 … n, genau einer ist Standard)
 │     Bezeichnung · Server · Port · Verschlüsselung · Benutzer · Passwort (verschlüsselt)
 │     Absendername · Absenderadresse · Antwort an · Grenzen je Minute/Stunde/Tag
 ├── Newsletter (Versände) ── wählt einen Mailserver (Vorgabe: Standard)
 │     └── Sendungen je Kontakt
 ├── Kontakte (Empfänger)
 ├── Gruppen mit Rechten ── Benutzer (Mitgliedschaft macht jemanden zum Verwalter dieses Mandanten)
 ├── Fotos, Protokoll
 └── (Stufe 2) Website-Schlüssel und Turnstile, Texte der Anmeldeseite, Akzentfarbe
```

| Tabelle | Neu | Bemerkung |
|---|---|---|
| `mandanten` | ja | `id`, `name`, `angelegt`, `env_uebernommen` (Zeitpunkt der einmaligen Übernahme, siehe 4) |
| `mailserver` | ja | Felder wie oben, `mandant_id`, `standard` (höchstens einer je Mandant), `geaendert` |
| `contacts` | `mandant_id` | Eindeutigkeit der Adresse **je Mandant** (dieselbe Adresse darf bei zwei Kunden stehen) |
| `campaigns` | `mandant_id`, `mailserver_id` | Mailserver beim Anlegen = Standard; änderbar, solange Entwurf |
| `user_groups` | `mandant_id` | Gruppenname eindeutig je Mandant; Rechte gelten im Mandanten der Gruppe |
| `fotos`, `audit_log` | `mandant_id` | |
| Sendungen, Sitzungen, Passkeys, OAuth | – | hängen an Newsletter bzw. Benutzer und erben den Mandanten |

Die Migration legt den Mandanten 1 an (Name „Standard“) und setzt bei allen vorhandenen Zeilen
`mandant_id = 1`. Vorhandene Daten bleiben gültig, nichts geht verloren.

**Was die Seiten zeigen:** Die Anmeldeseite zeigt den Absendernamen des Standard-Mailservers, die Seitenleiste der
Verwaltung den Namen des aktiven Kunden. Bestätigungs-, Willkommens- und Abmelde-Mails gehen über den
Standard-Mailserver, ein Newsletter und seine Rückmeldung über den Mailserver des Newsletters.

## 2. Rechte

- **Neues Recht „Mailserver und Absender einrichten“** (`mailserver.verwalten`): Mailserver ansehen, anlegen,
  ändern, löschen, Test-Mail schicken. Die Gruppe „Verwaltung“ bekommt es mit der Migration.
- Wer Newsletter schreibt (`versand.bearbeiten`), sieht nur Bezeichnung und Absender der Mailserver, um einen
  auszuwählen – keine Server, Benutzer oder Grenzen.
- Das Passwort verlässt den Server nie wieder: Die Oberfläche bekommt nur „Passwort gespeichert: ja/nein“.
  Leer lassen beim Bearbeiten heißt „unverändert“.
- **Verwalter je Mandant:** Mitglied einer Gruppe dieses Mandanten. **Superadmin** (Stufe 2): darf alle Mandanten
  sehen, anlegen und umschalten; der erste Benutzer aus der Einrichtung wird Superadmin.

## 3. Mailserver: Regeln

- Mehrere Mailserver je Mandant; genau einer ist Standard (der erste angelegte automatisch).
- **Löschen geht nicht**, wenn es der letzte ist, wenn er Standard ist (erst einen anderen zum Standard machen)
  oder wenn ein nicht fertig verschickter Newsletter ihn nutzt. Fertige Newsletter verlieren nur den Verweis.
- **Test-Mail je Mailserver** an die angemeldete Person: sofortige Antwort „angekommen beim Mailserver“ oder der
  Grund in einfacher Sprache (Server nicht erreichbar, Anmeldung abgelehnt, Verschlüsselung passt nicht).
- **Grenzen je Mailserver** (Mails je Minute, Stunde, Tag): Der Versand zählt je Mailserver. Zwei Newsletter
  über zwei Mailserver bremsen sich nicht gegenseitig.
- Verschlüsselung wie bisher: STARTTLS (Standard), TLS ab Verbindungsbeginn (Port 465) oder ohne – ohne
  Verschlüsselung nur ohne Benutzer und Passwort (Testserver).
- Prüfungen beim Speichern: gültige Absenderadresse, Absendername ohne Zeilenumbruch, ohne `<`, `>` und ohne
  E-Mail-Adresse, Port 1–65535. Die Prüfung gilt auch für die einmalige Übernahme.

## 4. Einmalige Übernahme der bisherigen Werte

Beim **ersten Start** nach dem Update (genauer: solange beim Mandanten 1 `env_uebernommen` leer ist):

1. Stehen `SMTP_FROM` und `SMTP_HOST` in der Umgebung, legt das Programm daraus den ersten Mailserver an:
   Server, Port, Verschlüsselung, Benutzer, Passwort (`SMTP_PASS` bzw. `SMTP_PASS_FILE`, verschlüsselt),
   Absenderadresse, Absendername (`NEWSLETTER_SENDER_NAME`), Grenzen (`NEWSLETTER_SEND_PER_*`). Er wird Standard.
2. Danach wird `env_uebernommen` gesetzt – auch wenn nichts in der Umgebung stand. Das geschieht in einer
   Transaktion mit Zeilensperre, sodass zwei gleichzeitig startende Instanzen nichts doppelt anlegen.

**Passwort im Swarm:** Solange das alte Secret `<STACK>_smtp_pass` existiert, bindet `update.sh` es ein
(`stack.smtp-pass.yaml`), sodass der erste Start das Passwort mit übernimmt. Unter Compose kommt es aus `SMTP_PASS`.

**Zweiter Start:** nichts passiert, es gilt die Verwaltung.
**Weichen die Werte später ab** (alte `.env` liegt noch da): Sie werden nicht mehr gelesen. Das Programm schreibt
beim Start einen Hinweis ins Log („SMTP_* steht noch in der Umgebung, gilt aber nicht mehr – Mailserver in der
Verwaltung ändern“). Es gibt keinen zweiten Weg, der still die Verwaltung überschreibt.
**Frische Installation ohne diese Werte:** Es gibt zunächst keinen Mailserver. Die Übersicht und die Seite
„Mailserver“ sagen das deutlich; Anmeldungen werden gespeichert, Bestätigungs-Mails gehen erst, wenn ein
Mailserver angelegt ist (das Log nennt den Grund).

## 5. Schlüssel zum Verschlüsseln der Passwörter

- **Woher:** `NEWSLETTER_ENCRYPTION_KEY` (32 Byte, Base64), im Swarm immer als Secret `<STACK>_encryption_key`
  (`NEWSLETTER_ENCRYPTION_KEY_FILE`). `setup.sh` erzeugt ihn selbst (`openssl rand -base64 32`); niemand muss ihn
  abtippen. Wer ihn außerhalb des Swarm aufbewahren will (Umzug, Wiederherstellung), erzeugt ihn vorher selbst und
  übergibt ihn mit `--encryption-key-file`; dann gehört die Datei in die Datensicherung *getrennt* von der
  Datenbank. Beim Update vom alten Stand legt `update.sh` das fehlende Secret einmal an; ein vorhandenes ersetzt
  es nie.
- **Verfahren:** AES-256-GCM, je Passwort eine neue Zufallszahl (Nonce). Gespeichert wird
  `v1:<Kennung des Schlüssels>:<Nonce>:<Geheimtext>`; die Kennung sind die ersten 8 Zeichen des SHA-256 des
  Schlüssels. So erkennt das Programm einen falschen Schlüssel, statt Unsinn zu entschlüsseln.
- **Fehlt der Schlüssel** oder ist er kein 32-Byte-Wert: Das Programm startet nicht und sagt, was fehlt.
- **Falscher Schlüssel** (Kennung passt nicht): Das Programm startet, der Mailserver zeigt „Passwort lässt sich
  nicht lesen – bitte neu eingeben“, Mails über ihn schlagen mit diesem Grund fehl.
- **Wechsel (Rotation, Stufe 2):** neuer Schlüssel in `NEWSLETTER_ENCRYPTION_KEY`, der alte zusätzlich in
  `NEWSLETTER_ENCRYPTION_KEY_OLD`; beim Start werden alle Passwörter mit dem neuen verschlüsselt, danach kann der
  alte weg. Das Format mit Kennung ist dafür in Stufe 1 schon da.

## 6. Einrichtung des Servers (setup.sh, settings.sh)

`setup.sh` fragt nur noch: Stackname, öffentliche Adresse, Port, Datenbank (Server, Name, Benutzer, Passwort,
TLS), Website-Anbindung (wie bisher, optional) und den ersten Verwalter (Adresse, Name). Den Schlüssel zum
Verschlüsseln erzeugt es selbst als Secret. **Keine Fragen mehr** nach Absendername, Absenderadresse, Server,
Port, Verschlüsselung, Benutzer oder Passwort des Postausgangs. Das Secret `<STACK>_smtp_pass` entfällt bei neuen Installationen.
In `.env.example` und der Tabelle von `settings.sh` stehen die alten Postausgangs-Werte nur noch leer in der Gruppe
„Übernahme vom alten Stand“: Eine alte `.env` bleibt damit gültig und liefert beim ersten Start die Übernahme;
bei einer neuen Installation bleiben sie leer. Nach dem ersten Anmelden legt der Verwalter unter
„Mailserver“ den Postausgang an und schickt eine Test-Mail.

## 7. Seiten der Verwaltung (Stufe 1)

Neuer Eintrag **„Mailserver“** im Bereich Verwaltung (nur mit dem neuen Recht).

**Liste** (390 px: Karten untereinander; Desktop: zwei Spalten)

```
Mailserver                                              [ + Mailserver anlegen ]
Über diese Mailserver gehen Newsletter und Bestätigungs-Mails hinaus.

┌──────────────────────────────────────────────┐
│ Hauptpostfach                    ★ Standard  │
│ Absender: Beispielpraxis <news@example.test> │
│ Server: smtp.example.test, Port 587 (STARTTLS)│
│ Höchstens 10/Minute · 60/Stunde · 500/Tag    │
│ [Test-Mail an mich]  [Bearbeiten]  [Löschen] │
│ ✓ Test-Mail ist beim Mailserver angekommen.  │
└──────────────────────────────────────────────┘
```

Leer: „Noch kein Mailserver eingerichtet. Ohne Mailserver gehen keine Bestätigungs-Mails und keine Newsletter
hinaus.“ mit dem Knopf „Ersten Mailserver anlegen“.

**Bearbeiten / Anlegen**

```
Absender                              Postausgang
  Bezeichnung   [Hauptpostfach      ]   Server        [smtp.example.test]
  Absendername  [Beispielpraxis     ]   Port          [587]
  Absenderadr.  [news@example.test  ]   Verschlüssel. [STARTTLS (üblich, Port 587) ▾]
  Antwort an    [                   ]   Benutzer      [news@example.test]
                                        Passwort      [•••• gespeichert – leer lassen behält es]
Versandgrenzen   je Minute [10]  je Stunde [60]  je Tag [500]   (0 = keine Grenze)
[✓] Standard für Bestätigungs-Mails und neue Newsletter
                                                   [Abbrechen]  [Speichern]
```

**Test-Mail:** Ergebnis direkt an der Karte – grün „Test-Mail an a@example.test ist beim Mailserver
angekommen. Bitte im Postfach nachsehen.“ oder rot mit Grund, z. B. „Der Mailserver hat die Anmeldung
abgelehnt. Bitte Benutzer und Passwort prüfen.“

**Ohne Recht:** Hinweisseite „Nicht freigegeben“ wie bei den anderen Seiten.

**Newsletter:** Im Entwurf eine Auswahl „Versenden über“ mit den Mailservern (Vorgabe: Standard); in der
Ansicht eines freigegebenen Newsletters steht der gewählte Absender. Die Seite **Einstellungen** zeigt
Absender und Grenzen nicht mehr, sondern verweist auf „Mailserver“.

## 8. Stufen

**Stufe 1 (jetzt, auf eigenem Branch, nach dem ersten Versand zusammenführen):**
Tabellen `mandanten` und `mailserver`, `mandant_id` überall (Abschnitt 1), Mailserver-Seite mit Anlegen,
Bearbeiten, Löschen, Standard und Test-Mail, Passwort verschlüsselt, neues Recht, Auswahl je Newsletter,
Grenzen je Mailserver, einmalige Übernahme aus der Umgebung, `setup.sh`/`settings.sh` nur noch Technik.
Getestet mit E2E-Tests gegen MariaDB und Mailpit (Rust und Browser).

**Stufe 2 (eigene Karte):** Mandanten in der Verwaltung anlegen und umbenennen, Verwalter je Mandant einladen,
Umschalter oben für Superadmins, Website-Schlüssel und Turnstile je Mandant (statt Secrets), Texte der
Anmeldeseite und Akzentfarbe je Mandant, Assistent (MCP) mandantenfähig, Schlüsselwechsel (Abschnitt 5),
Anmeldeseite je Mandant (eigene Adresse oder Pfad).

Stand 7.12.: Stufe 2 ist umgesetzt. Anmeldeseite je Mandant als Pfad `/k/<kennung>/`; Einzelheiten und die
Schutzregeln zwischen den Kunden stehen in `docs/entscheidungen.md` (7.12.).

**Nicht Teil:** Empfangen von Rückläufern (Bounces) über IMAP, eigene Mailserver-Software.

## 9. Was sich für den Betrieb ändert

| Bisher | Neu |
|---|---|
| `NEWSLETTER_SENDER_NAME`, `SMTP_HOST`, `SMTP_PORT`, `SMTP_TLS`, `SMTP_USER`, `SMTP_FROM`, `NEWSLETTER_SEND_PER_*` in `.env` | nur noch als einmalige Quelle für die Übernahme (Gruppe „Übernahme vom alten Stand“, leer bei neuen Installationen); `setup.sh` fragt sie nicht mehr ab |
| Secret `<STACK>_smtp_pass` | entfällt bei neuen Installationen; beim Update vom alten Stand bleibt es für die Übernahme eingebunden und wird nach dem ersten Versand gelöscht |
| – | Secret `<STACK>_encryption_key`, Pflicht; `setup.sh` erzeugt es, beim Update vom alten Stand `update.sh` |
| Rückweg mit `update.sh --rollback` | geht mit dem neuen deploy-Checkout; `<STACK>_smtp_pass` und `SMTP_*` bis nach dem ersten Versand stehen lassen |
| Postausgang ändern per `settings.sh` + Redeploy | in der Verwaltung, wirkt sofort |
