# Entscheidungen

Kurze Einträge: Datum, Entscheidung, Grund. Neue Einträge unten anfügen.

## 2026-12-04 – Erster Versand: Fotos nur als Link

Entscheidung (Lino, 07:11): Für den ersten Versand reichen Fotos als `https://`-Link im HTML; Fotos aus dem
Chat kommen in Stufe 2.
Grund: Der erste Versand (Mo 7.12.) sollte nicht an einer neuen Ablage hängen.

## 2026-12-04 – Stufe 2: Fotos aus dem Chat über den Download-Link des Anhangs

Entscheidung: Neues Werkzeug `foto_uebernehmen` (Recht `assistent.versenden`). Der Assistent gibt den
Download-Link des Fotos aus dem Chat weiter (z. B. den kurzlebigen Link eines Chat-Anhangs) und eine kurze
Beschreibung als Alternativtext. Das Programm lädt das Foto selbst und liefert ein fertiges `<img>` für
`entwurf_speichern`.
Grund: Ein Assistent kann die Bytes eines Chat-Bildes nicht verlässlich als Werkzeug-Argument weitergeben
(ein Handyfoto wären Millionen Zeichen Base64); einen Download-Link geben Chat-Plattformen für Anhänge her.

## 2026-12-04 – Stufe 2: Quellen, Ablage, Größe, Löschfrist

- **Nur eingetragene Quellen:** `NEWSLETTER_FOTO_QUELLEN` (Ursprünge, durch Komma getrennt); ohne Eintrag
  ist die Übernahme aus. Keine Umleitungen, 20 s Zeitlimit, höchstens 15 MB. Grund: Das Programm ruft
  sonst beliebige Adressen ab (auch interne Dienste im Servernetz).
- **Ablage in der Datenbank** (Tabelle `fotos`), öffentlich unter `/fotos/<zufall>.jpg`. Grund: kein
  zusätzliches Volume im Einsatz, die Fotos sind in der Datensicherung der Datenbank enthalten; ein
  Foto ist nach dem Verkleinern meist 100–300 KB groß.
- **Größe/Format:** Exif-Drehung angewendet, auf 1200 Pixel Breite verkleinert (600 Pixel in der Mail,
  doppelt für scharfe Bildschirme), als JPEG (Qualität 82) neu gespeichert. Angenommen werden JPEG, PNG und
  WebP; HEIC nicht (die Meldung sagt, was zu tun ist). Grund: Mail-Programme zeigen JPEG überall; das neue
  Speichern entfernt Exif-Daten wie Aufnahmeort und Gerät.
- **Löschfrist:** Fotos, die in keinem Newsletter vorkommen, löscht das Programm nach 7 Tagen (bei jedem
  neuen Foto und stündlich). Fotos in Newslettern bleiben, solange der Newsletter da ist. Grund: Mail-Programme
  laden Bilder beim Öffnen, auch Wochen nach dem Versand.
- **Alternativtext ist Pflicht** (`beschreibung`, höchstens 300 Zeichen). Grund: Barrierefreiheit und
  Anzeige, wenn ein Mail-Programm Bilder blockiert.

## 2026-12-04 – Anmeldung nur per Passkey (Karte 37B8D811)

- **Nur Passkey** (WebAuthn) für Verwaltung und OAuth-Anmeldung des Assistenten (`/mcp`); Passwort-Anmeldung,
  `/verwaltung/passwort` und Argon2 sind entfernt. Grund: Auftrag; gleiche Bauart wie Todolino, thermoctl und
  form-backend. Ohne Passwort gibt es nichts, was sich erraten, wiederverwenden oder abfischen lässt.
- **Erster Verwalter** über `newsletter benutzer anlegen`, das einen einmaligen Einrichtungslink (60 Minuten)
  ausgibt; weitere Personen per Einladung (48 Stunden). Grund: kein Standardzugang; Eingeladene öffnen die
  Einladung oft nicht sofort.
- **Mehrere Passkeys** je Konto, der letzte lässt sich nicht entfernen (`409`). Grund: sonst sperrt man sich mit
  einem Klick aus.
- **Neuer Passkey** über einen Link per Mail (einmal): selbst angefordert über „Kein Passkey zur Hand?“
  (60 Minuten, Antwort immer gleich) oder von einem Verwalter geschickt (48 Stunden wie eine Einladung); das
  Einlösen beendet alle Sitzungen.
  Grund: ersetzt den Passwort-Reset mit gleicher Sicherheit (Zugriff aufs Postfach); ohne ihn wäre ein
  verlorenes Handy beim einzigen Verwalter ein Server-Eingriff.
- **Prüfung im Programm** (ES256 mit `p256`, CBOR mit `ciborium`) statt `webauthn-rs`. Grund: `webauthn-rs`
  braucht OpenSSL und bricht den Multi-Arch-Build; der Umfang (nur ES256, ohne Attestierung) ist klein und
  vollständig getestet.
- **Regeln:** auffindbare Schlüssel und Benutzerprüfung Pflicht, keine Attestierung; Challenge 5 Minuten,
  einmal, an Zweck und Person bzw. Link gebunden; zurückfallender Zähler wird abgelehnt; nach außen gleiche
  Antwort für jeden Fehler, der Grund steht nur im Log. Grund: übliche Mindestanforderungen; die gleiche
  Antwort verrät nicht, ob es eine Adresse oder einen Schlüssel gibt.
- **Passkey im Autofill (21.12.2026):** Die Anmeldeseite bietet den Passkey zusätzlich im E-Mail-Feld an
  (Conditional UI); der Knopf bleibt. Das Angebot holt seine Challenge mit eigener Mengenbegrenzung
  (`passkey/optionen?autofill=true`) und erneuert sie kurz vor Ablauf. Grund: Es läuft bei jedem Seitenaufruf und
  darf die Versuche des Knopfs nicht aufbrauchen.
- **Domain und Ursprung** kommen aus `NEWSLETTER_PUBLIC_URL` (überschreibbar mit `NEWSLETTER_PASSKEY_RP_ID` und
  `NEWSLETTER_PASSKEY_ORIGIN`). Ohne `https://` und Namen (außer `localhost`) sind Passkeys aus, das Programm
  warnt beim Start. Grund: Browser lassen Passkeys nur so zu; Tests laufen deshalb unter `http://localhost`.

## 2026-12-04 Betrieb im Swarm wie Todolino/Timetrack

- **Entscheidung:** Swarm-Stack `deploy/swarm/stack.yaml` mit `deploy/swarm/update.sh` (Trockenlauf, Backup,
  Migrationsjob, rollierend, Rückweg) und Abbild `ghcr.io/magicalwig34653/newsletter-rs` (linux/amd64 + linux/arm64,
  Tags `sha-<kurz>` und `latest` bei jedem Push auf `main`, Semver bei Releases `v1.2.3`).
- **Grund:** Lino 4.12. ~18:10 „Mach dass es so läuft wie Timetrack oder Todolino“; damit ist auch das neue
  GHCR-Paket `newsletter-rs` gewollt. Aufbau nach der Vorlage `vorlagen/server-projekt` des Regelwerks.

## 2026-12-04 Eine `.env` im Wurzelordner für Swarm und Compose

- **Entscheidung:** `.env.example` liegt im Wurzelordner und ersetzt `deploy/beispiel.env`. Compose zieht nach
  `deploy/compose/compose.yaml` um und liest dieselbe `.env`; es behält eigene MariaDB und Mailpit für einen Host
  ohne Swarm und hält die Passwörter weiter in `.env` (Regel COMPOSE ist „kann“).
- **Grund:** Regeln ENV-WURZEL/ENV-ORT; keine zweite Env-Datei neben der neuen. Compose bleibt als zweiter Weg (F4).

## 2026-12-04 Geheimnisse als `DATABASE_URL_FILE` und `SMTP_PASS_FILE`

- **Entscheidung:** Das Programm liest `DATABASE_URL` und `SMTP_PASS` wahlweise aus einer Datei (`*_FILE`); beides
  zugleich ist ein Fehler. Im Swarm sind das die Secrets `<STACK>_database_url` und `<STACK>_smtp_pass`.
- **Grund:** Regel SECRETS. Die ganze Datenbank-URL als ein Secret statt Host/Nutzer/Passwort einzeln: kleinste
  Änderung am Programm, Host und TLS-Optionen (`?ssl-mode=required`) stehen mit im Secret.

## 2026-12-04 Migration als Einmal-Job, `/health` und `/ready`

- **Entscheidung:** `newsletter migrate` spielt die Migrationen unter der bestehenden Sperre
  `GET_LOCK('migration:<db>')` ein; im Swarm migrieren die Repliken nicht selbst (`NEWSLETTER_MIGRATE_ON_START=aus`).
  `/health` prüft nur den Prozess, `/ready` Datenbank und Schema (alle Migrationen dieses Abbilds eingespielt, neuere
  stören nicht). `/healthz` bleibt als Alias von `/ready`; `newsletter healthcheck` prüft `/ready`. Ohne Swarm
  (Compose, Tests) bleibt das Einspielen beim Start der Standard.
- **Grund:** Regeln MIGRATION-JOB und HEALTH. Weil `/ready` neuere Migrationen duldet, startet beim Rückweg das
  vorige Abbild gegen das neuere Schema (expand/contract); vorher brach `sqlx` den Start dann ab.

## 2026-12-04 Eine Replik

- **Entscheidung:** `NEWSLETTER_REPLICAS=1` als Standard, `order: start-first` beim Update.
- **Grund:** Die Drosselung der Anmeldungen zählt im Prozessspeicher (Konzept, Abschnitt 6); mehrere Repliken
  hätten je eigene Zähler. Der Versand ist per `GET_LOCK('versand:<db>')` und `SKIP LOCKED` gegen Doppelläufe
  geschützt, daher ist die kurze Überlappung zweier Instanzen beim Update unschädlich.

## 2026-12-04 Entscheidungen in dieser Datei statt `docs/adr/`

- **Entscheidung:** ADRs stehen hier in `docs/entscheidungen.md`.
- **Grund:** Pflege-Takt des Orchestrators (Lino 4.12.) verlangt diese Datei; die Regel ADR ist „soll“.

## 2026-12-03 – Leser-IP nur über eingetragene Proxys

Entscheidung: `X-Forwarded-For` zählt nur, wenn die Verbindung von einer Adresse aus
`NEWSLETTER_TRUSTED_PROXIES` kommt (CIDR, IPv4/IPv6), und wird von rechts gelesen (`src/proxy.rs`). Die alte
Schaltvariable `NEWSLETTER_TRUST_PROXY` bricht den Start ab.
Grund: Ein einfacher Schalter hätte jedem Absender erlaubt, eine fremde IP in Drosselung und
Einwilligungsnachweis vorzutäuschen.

## 2026-12-04 – Weitergereichte Anmeldung über den Website-Server: derselbe Weg (Karte 3B2615AD)

Entscheidung: Reicht der Server der Website die Anmeldung weiter, wird er mit seiner festen Adresse in
`NEWSLETTER_TRUSTED_PROXIES` eingetragen und setzt `X-Forwarded-For`. Kein zweiter Mechanismus (etwa ein
gemeinsames Geheimnis oder signierter Kopf). Ohne feste, eigene Adresse des Website-Servers gilt der Link auf
`/anmelden`.
Grund: Die Proxy-Liste löst das Problem schon fälschungssicher (eine Angabe zählt nur von eingetragenen
Absendern); ein zweiter Weg wäre doppelte Pflege. Beleg: E2E-Test
`n2_weitergereichte_anmeldung_ueber_den_website_server`.

## 2026-12-04 – Mailchimp-Import nimmt das Export-ZIP direkt (Karte 8511A5E2)

- **ZIP in derselben Importlösung** (`import::zip_lesen`, genutzt von `import mailchimp --zip` und der Seite
  *Import*), die Art folgt aus dem Dateinamen. Grund: Der Export kommt als ZIP; Entpacken und Zuordnen von Hand
  ist eine Fehlerquelle.
- **Kleiner eigener ZIP-Leser mit `flate2`** (war schon im Abhängigkeitsbaum) statt des Crates `zip`. Grund:
  `zip` bringt mehrere neue Crates mit; gebraucht werden nur Inhaltsverzeichnis, Deflate und Prüfsumme.
  **Ersetzt am 20.12.2026** (unten: „ZIP nur noch mit dem Crate `zip`“).
- **Unbekanntes CSV im ZIP bricht ab**, `nonsubscribed_…` und SMS werden genannt, aber nicht übernommen.
  Grund: Nichts fehlt unbemerkt, und niemand wird ohne Anmeldung angeschrieben.
- **`UNSUB_TIME`/`CLEAN_TIME` im Feld der Angemeldeten wird abgelehnt.** Grund: Sonst würden Abgemeldete wieder
  angeschrieben.
- **Der Assistent (`import_mailchimp`) bleibt bei einzelnen CSV-Dateien.** Grund: Für den ersten Versand
  genügen Verwaltung und Unterkommando.

## 2026-12-05 Abbild nur über die CI, Werte in `.env` mit Leerzeichen quotiert

- **Entscheidung:** Das Abbild für GHCR kommt weiter nur aus `.github/workflows/image.yml` (je Plattform nativ
  gebaut, Smoke, Swarm-Smoke, dann Push per Digest; Tags `sha-<kurz>` und `latest`). Kein zweiter Push vom Mac,
  auch wenn ein Auftrag `:<kurz>` ohne Präfix nennt.
- **Grund:** Der Weg ist seit dem 4.12. entschieden (Eintrag „Betrieb im Swarm“, Linos Antwort auf F1); `update.sh`
  und die Deploy-Anleitung erwarten `sha-<kurz>`. Ein zweiter Weg hätte abweichende Tags und Abbilder ohne Smoke.
- **Entscheidung:** Werte mit Leerzeichen stehen in `.env.example` in Anführungszeichen; ein Test liest die
  Vorlage wie `update.sh` mit Bash ein.
- **Grund:** Der Anmeldetext ohne Anführungszeichen ließ den Swarm-Smoke scheitern (Image-Lauf 47488431213) und
  hätte `update.sh` auf dem Server ebenso abbrechen lassen.

## 2026-12-05 Erstinstallation und Einstellungen per `setup.sh` und `settings.sh`

- **Entscheidung:** `deploy/swarm/setup.sh` legt bei der Erstinstallation `.env` (Modus 0600, aus `.env.example`)
  und die Secrets `<STACK>_database_url` und `<STACK>_smtp_pass` an und ruft dann `update.sh` auf (erst
  `--dry-run`). `deploy/swarm/settings.sh` ändert Werte per Menü oder `--set`, geprüft gegen
  `deploy/swarm/config-registry.tsv`. Ausgerollt wird nur über `update.sh`, neu dafür `update.sh --redeploy`
  (gleicher Stand, neue Werte, ohne Migration). Beide schreiben Werte mit Leerzeichen in Anführungszeichen und
  überschreiben nie still eine vorhandene `.env` oder ein Secret. Vorbild: Formular-Backend, ohne dessen
  Server-Key, Start-Passwort, Mandanten, Compose-Sonderfälle und Registry-Abfragen.
- **Grund:** Lino im Review: setup.sh und settings.sh fehlten im Deploy-Branch. Der Handweg (`cp .env.example`,
  `sed`, `docker secret create`) war fehleranfällig (nicht quotierte Werte ließen `update.sh` scheitern), und nach
  einer Änderung an `.env` gab es nur ein `docker stack deploy` von Hand. Eine Tabelle für Prüfung und Menü hält
  beide Skripte gleich; `scripts/test-deploy-skripte.sh` (in `make test` und der CI) und der Swarm-Smoke prüfen sie.

## 2026-12-05 – Website-Anbindung über eine PHP-Bibliothek mit Schlüssel und Turnstile (Karte 3B2615AD)

- **Entscheidung (Lino, Review BBE6748F):** Der Server der Website reicht Anmeldungen mit einer kleinen
  PHP-Bibliothek (`sdk/php`, nach dem Muster des Formular-Backend-SDK) an `POST /api/website/anmelden` weiter.
  Sie weist sich mit einem gemeinsamen Schlüssel aus (HMAC-SHA256 über Zeit und Inhalt, ±5 Minuten) und schickt
  die Leser-IP und die Turnstile-Antwort mit. Das ersetzt für die Website den Eintrag vom 4.12. (Website-Server in
  `NEWSLETTER_TRUSTED_PROXIES`); der Proxy-Weg für `/api/anmelden` bleibt für andere Einsätze bestehen.
- **Grund:** Der Schlüssel hängt nicht an einer festen ausgehenden Adresse des Website-Servers (geteiltes
  Hosting); Turnstile schützt das Formular vor Programmen, bevor eine Bestätigungs-Mail rausgeht.
- **Entscheidung:** Turnstile (Cloudflare), keine Alternative. Das Programm prüft die Antwort selbst (mit der
  Leser-IP) und lehnt ab, wenn Turnstile nicht erreichbar ist (`503`, nichts gespeichert).
- **Grund:** Die Formulare der Website nutzen Turnstile schon über das Formular-Backend; Widget und Schlüsselpaar
  sind also vorhanden, der Leser sieht dieselbe Prüfung. Ohne Prüfung durchzulassen hieße, dass ein Ausfall den
  Schutz abschaltet.
- **Entscheidung:** Im Swarm sind Schlüssel und Turnstile-Geheimnis immer Secrets (`<STACK>_website_key`,
  `<STACK>_turnstile_secret`); eine leere Datei schaltet die Website-Anbindung aus. Ohne beide zusammen oder mit
  einem Schlüssel unter 32 Zeichen startet das Programm nicht.

## 2026-12-05 – Kein externes Netz `proxy`: Host-Port wie Todolino (Review D60DF04D an Karte E2CEA4FC)

- **Entscheidung:** Der Stack hängt an keinem fremden Netz mehr. Er bringt sein Overlay-Netz `intern` mit und
  veröffentlicht die App über das Routing Mesh auf `NEWSLETTER_SWARM_PORT` (Standard 38090; Todolino 38080). Der
  TLS-Proxy des Servers leitet auf `127.0.0.1:38090`. `setup.sh` fragt den Port ab und braucht kein Docker-Netz.
  Ersetzt den Eintrag darunter (setup.sh legt `proxy` an), noch vor jedem Deploy.
- **Grund:** Lino: „Wozu überhaupt das Netz? Wie löst es z.b. Todolino?“ Todolino und das Formular-Backend kommen
  ohne fremdes Netz aus; das Netz `proxy` war nur für einen Traefik im Swarm gedacht, den es auf dem Server nicht
  braucht. Ein Host-Port ist dieselbe Einrichtung wie bei den anderen Diensten.
- **Folge:** Über das Routing Mesh kommt der Proxy aus dem Netz `ingress` an; dieses Netz gehört in
  `NEWSLETTER_TRUSTED_PROXIES`. Der Port ist auf allen Schnittstellen offen (Swarm kann nicht auf 127.0.0.1 binden)
  und muss nach außen gesperrt sein (`DOCKER-USER`), sonst ließe sich die Leser-IP per direktem Aufruf vortäuschen.
  Der Swarm-Smoke prüft die gespeicherte Leser-IP über diesen Weg.

## 2026-12-05 – `setup.sh` legt das fehlende Overlay-Netz `proxy` an (Review an Karte E2CEA4FC)

- **Entscheidung:** Fehlt das Netz `proxy`, legt `setup.sh` es zusammen mit den Secrets an
  (`docker network create --driver overlay --attachable proxy`); der Trockenlauf zeigt das, danach nennt es den
  Anschluss des zentralen Proxys (`docker service update --network-add proxy …`). Gibt es `proxy`, aber nicht als
  `overlay/swarm`, bricht `setup.sh` ab, bevor etwas angelegt ist.
- **Grund:** Beim ersten Versuch brach `setup.sh` mit „Overlay-Netz proxy fehlt“ ab, ohne weiterzuhelfen. Das
  Formular-Backend legt sein Netz ebenso selbst an. Ein fremdes Netz gleichen Namens wird nie entfernt oder
  umgebaut, weil andere Dienste daran hängen können.

## 2026-12-05 Weniger CI-Läufe (Karte 5974F6C5)

- **Entscheidung:** `ci.yml` läuft bei `push` nur auf `main`, Branches über ihren Pull Request; ein neuer Lauf
  für denselben PR bzw. Branch bricht den älteren ab (`concurrency`, `cancel-in-progress`). Entwurfs-PRs bekommen
  nur `test` und `gitleaks`, `e2e` startet mit „Ready for review“. Von Hand geht jeder Workflow per
  `workflow_dispatch`.
- **Entscheidung:** Der Multi-Arch-Build (`image.yml`) läuft nur für `main` und Release-Tags, nicht mehr für
  Branches und PRs; auf `main` wird kein laufender Build abgebrochen, damit jeder Stand sein `sha-<kurz>` bekommt
  (Eintrag „Betrieb im Swarm“). `deploy-branch.yml` bricht einen älteren Lauf ab, der neue überträgt den ganzen
  Stand. Zeitpläne (`schedule`) gab es keine.
- **Grund:** Jeder Push auf einen Branch mit PR startete CI und Image doppelt (push und pull_request), je
  Iteration rund 2 × 6 Minuten Multi-Arch-Build auf zwei Runnern. Ein kaputtes Dockerfile fällt jetzt erst auf
  `main` auf; der Smoke vor dem Push verhindert dort ein schlechtes Abbild in GHCR.

## 2026-12-05 – Mandanten, Mailserver und Absender in der Verwaltung (Karte C1C8F813, Konzept `docs/konzept/mandanten.md`)

- **Entscheidung:** Postausgang, Absender und Versandgrenzen stehen nicht mehr in der Umgebung, sondern als
  Mailserver in der Datenbank (Tabelle `mailserver`); mehrere je Mandant, genau einer ist Standard. Jeder Newsletter
  wählt seinen Mailserver (Vorgabe: Standard); Bestätigungs-, Willkommens-, Abmelde- und Rückmelde-Mails gehen über
  den Standard. Alles hängt an einem Mandanten (`mandanten`, `mandant_id` in Kontakten, Newslettern, Gruppen, Fotos,
  Protokoll); Stufe 1 arbeitet nur mit Mandant 1, Stufe 2 (eigene Teilkarte) bringt mehrere Mandanten.
- **Grund:** Lino: „Das soll man alles je Mailserver einstellen können. Es soll nicht nur einen Mailserver geben.
  Theoretisch soll das System viele Kunden, Mailserver, Newsletter usw. verwalten können.“ Die Spalte `mandant_id`
  jetzt schon (mit Vorgabe 1) erspart später eine zweite Umstellung aller Tabellen.
- **Entscheidung:** Neues Recht `mailserver.verwalten` (Gruppe „Verwaltung“ bekommt es per Migration). Die Auswahl im
  Newsletter braucht nur `versand.bearbeiten` und zeigt nur Bezeichnung und Absender, keine Zugangsdaten.
- **Entscheidung:** Das Passwort steht nur verschlüsselt in der Datenbank (AES-256-GCM, `v1:<Kennung>:<Nonce>:…`,
  Schlüssel `NEWSLETTER_ENCRYPTION_KEY`, im Swarm als Secret `<STACK>_encryption_key`) und geht nie an die
  Oberfläche; leer gelassen bleibt es beim Bearbeiten unverändert. Ohne gültigen Schlüssel startet das Programm
  nicht. Passt der Schlüssel nicht (Kennung anders), zeigt die Verwaltung „Passwort neu eingeben“, statt still zu
  scheitern. `setup.sh` erzeugt den Schlüssel, `update.sh` legt ihn bei bestehenden Installationen an, ersetzt ihn nie.
- **Entscheidung:** Einmalige Übernahme beim ersten Start: Aus `SMTP_*`, `NEWSLETTER_SENDER_NAME` und
  `NEWSLETTER_SEND_PER_*` entsteht der Standard-Mailserver, unter Zeilensperre und mit Zeitstempel am Mandanten.
  Spätere Starts ändern nichts, auch mit anderen Werten (nur ein Hinweis im Protokoll). Die alten Variablen bleiben
  als leere Gruppe „Einmalige Übernahme“ in `.env.example` und der Registry, damit alte `.env`-Dateien gültig bleiben.
- **Grund:** Der Versand am Mo 7.12. darf nicht an einer neuen Einrichtung hängen; ein Update ohne Handarbeit muss
  weiter verschicken. Eine Übernahme bei jedem Start würde Änderungen in der Verwaltung still überschreiben.
- **Entscheidung:** Der Swarm-Stack bindet `<STACK>_smtp_pass` nicht mehr ein; das Passwort wird nach dem Update
  einmal in der Verwaltung eingetragen (die Karte zeigt „Passwort fehlt“). Ein Rückweg über diese Fassung hinweg
  braucht den alten Checkout von `deploy`; `smtp_pass` erst löschen, wenn die Test-Mail über den neuen Weg ankam.
- **Entscheidung:** Der Mailserver gehört zum geprüften Stand eines Newsletters (Fingerabdruck der Test-Mail): Wer ihn
  wechselt, muss eine neue Test-Mail schicken. Wählen lässt er sich nur im Entwurf. Löschen geht nicht beim Standard
  und nicht, solange ein nicht fertiger Newsletter ihn nutzt; fertige Newsletter behalten ihren Bericht.
- **Entscheidung:** Drosselung je Mailserver: Die Grenzen zählen die Sendungen aller Newsletter desselben
  Mailservers; zwei Mailserver bremsen sich nicht gegenseitig.

## 2026-12-06 – Deploy-Skripte auf Formular-Backend-Niveau (Karte 1EC18CA9)

- **Entscheidung:** Alle Betriebsskripte (Swarm und Compose) laden `deploy/swarm/lib.sh`: Farben, Meldungen,
  Terminal-Oberfläche (whiptail/dialog, sonst Zeilenmodus, ohne Terminal nur Optionen), gemeinsame Update-Hilfen. Die
  Compose-Skripte sind dünne Hüllen oder eigene Skripte auf derselben Bibliothek; bestehende Pfade, Optionen und
  `stack.yaml` bleiben unverändert (nur Ergänzungen).
- **Grund:** Vorher gab es drei Kopien derselben Hilfen und für Compose nur eine Datei. Eine Bibliothek hält Bedienung
  und Prüfungen gleich (221+ Skripttests, `shellcheck -x`).

## 2026-12-06 – `setup.sh` fragt nur Serverdinge; der Absender gehört in die Verwaltung

- **Entscheidung:** `setup.sh` fragt keinen Absendernamen. Der eigene Weg dafür aus diesem Branch (Einstellung
  „Absendername“, Tabelle `settings`) ist vor dem Merge wieder entfallen: Seit dem 7.12. stehen Postausgang und
  Absender als Mailserver in der Verwaltung (Eintrag vom 5.12.), eine zweite Lösung dafür gibt es nicht.
- **Grund:** Lino am 6.12.: „Fragt auch noch nach Absender“ – das ist keine Serverfrage.

## 2026-12-06 – Compose: Passwörter in `.env`, Sicherung und Rückspielen mit eigenen Skripten

- **Entscheidung:** Unter Compose erzeugt `setup.sh` die Datenbank-Passwörter und schreibt sie in `.env` (0600,
  nie in Ausgaben); `settings.sh` meldet Geheimnisse dort nicht als Fehler. `backup.sh` sichert per `mariadb-dump`
  im Container (Passwort bleibt dort), `restore.sh` verlangt eine Bestätigung. `/health` und `/ready` nennen die Version.
- **Grund:** Compose hat keine Docker-Secrets; die Alternative wäre ein zweites Secret-System. Die Version in der
  Antwort macht `healthcheck.sh` und die Prüfung nach einem Update eindeutig.

## 2026-12-06 – Nachbesserung Abnahme: Bilder aus echtem Swarm, kein Merge vor dem Versand

- **Entscheidung:** Die Bilder des Swarm-Weges entstehen in einem echten Wegwerf-Swarm (`scripts/bilder-swarm.sh`),
  nicht mehr mit Docker-Attrappe. Die Änderungsliste steht im Bestätigungsdialog selbst (blätterbar), nur Neues seit dem
  laufenden Stand. k6/deploy-niveau wird erst nach Linos Review und nach dem Versand vom 7.12. nach `main` gemerged.
- **Grund:** Abnahme f-8eada36c (Befunde 1–3, 9): Entscheidung ohne sichtbare Änderungen und nie echt gelaufener Swarm;
  der Branch `deploy` speist den Kubus-Server.

## 2026-12-07 – Update ohne Handarbeit und Rückweg (Karte C1C8F813)

- **Entscheidung:** Solange das Secret `<STACK>_smtp_pass` existiert, bindet `update.sh` es über
  `deploy/swarm/stack.smtp-pass.yaml` ein; die einmalige Übernahme nimmt damit auch das Passwort. Ersetzt den Punkt
  vom 5.12. („Der Swarm-Stack bindet `<STACK>_smtp_pass` nicht mehr ein“). Neue Installationen haben das Secret nicht.
- **Grund:** Auftrag 7.12. „Update ohne Handarbeit“: ohne Passwort gingen nach dem Update keine Bestätigungs-Mails und
  kein Versand raus, bis jemand es in der Verwaltung einträgt. Wer das Stack ausrollt (auch neue Skripte), muss die
  Zusatzdatei auf dieselbe Weise einbinden.
- **Entscheidung:** `update.sh` legt den fehlenden Schlüssel an, bevor es `.env` oder den Stack ändert. Compose bricht
  ohne `NEWSLETTER_ENCRYPTION_KEY` mit Anleitung ab (Compose hat kein Update-Skript, das ihn erzeugen könnte).
- **Entscheidung:** Rückweg ohne Zurückspielen der Datenbank: Swarm `update.sh --rollback`, Compose alter Tag mit
  `NEWSLETTER_MIGRATE_ON_START=aus` (dafür reicht `compose.yaml` die Variable durch). Die Befehle `campaign`,
  `benutzer`, `import` des alten Abbilds laufen dabei nicht; Verwaltung und Assistent genügen für den Versand.
- **Grund:** Das alte Abbild ist veröffentlicht und lässt sich nicht mehr ändern; Migration 14 nimmt nichts weg, was es
  braucht. Belegt mit `scripts/update-probe.sh` (`docs/abnahme/update-probe.md`).

## 2026-12-07 – Mandanten Stufe 2: mehrere Kunden (Karte 6C8D35D0, Konzept `docs/konzept/mandanten.md` §8)

- **Entscheidung:** Der gewählte Kunde steht in keiner Sitzung, sondern geht mit jeder Anfrage mit (`X-Mandant`, beim
  CSV-Download `?kunde=`) und wird jedes Mal gegen die Mitgliedschaft geprüft. Jeder Reiter merkt sich seine Wahl.
- **Grund:** Zwei Reiter mit zwei Kunden dürfen sich nicht gegenseitig umschalten; sonst landet eine Eingabe beim
  falschen Kunden.
- **Entscheidung:** Zugang zu einem Kunden ist eine eigene Zeile (`mandant_mitglieder`); die Rechte kommen aus den
  Gruppen dieses Kunden, Superadmins haben überall alle. Neues Recht `kunde.verwalten` (Farbe, Texte, Adressen,
  Website-Anbindung). Wer den ersten Verwalter am Server anlegt, macht ihn zum Superadmin; die Migration macht die
  älteste Person mit „Benutzer verwalten“ dazu. Sperrt mit nur einem Kunden jemand den letzten Superadmin, geht die
  Rolle an die sperrende Person.
- **Entscheidung (Schutz zwischen Kunden):** Wer einen Mailserver einrichtet, liest alle Mails darüber. Darum gehen
  Einrichtungs- und Anmeldelinks von Superadmins und von Personen mit mehreren Kunden immer über den ersten Kunden.
  Ein vorhandenes Konto mit einem weiteren Kunden verbinden dürfen nur Superadmins und die Kommandozeile; es gibt
  dabei keinen neuen Link, nur eine Hinweis-Mail. Sobald es mehrere Kunden gibt, sperrt oder „verlinkt“ ein
  Kunden-Verwalter weder Superadmins noch Personen mehrerer Kunden.
- **Bekannte Grenze:** Ein böswilliger Kunden-Verwalter kann vorab ein Konto für eine fremde Adresse anlegen, das ein
  Superadmin später anderswo verbindet. Kunden-Verwalter sind deshalb Vertrauenspersonen, keine Selbstbedienung.
- **Entscheidung:** Nur der erste Kunde fällt auf die Werte der Umgebung zurück (Texte, Rückmeldung, Prüfadressen,
  Import-Ordner des Assistenten). Bei weiteren Kunden ist leer wirklich leer.
- **Entscheidung:** Öffentliche Seiten weiterer Kunden liegen unter `/k/<kennung>/` (Pfad statt eigener Adresse: kein
  DNS, kein Zertifikat, kein Proxy-Eintrag je Kunde). Die Kennung bleibt beim Umbenennen, damit Links in
  verschickten Mails gelten. Passkeys und Einrichtungslinks bleiben unter der einen Adresse.
- **Entscheidung:** Website-Anmeldungen behalten ihre eine Adresse `/api/website/anmelden`; der Kunde ist der, dessen
  Schlüssel zur Signatur passt. Die PHP-Bibliothek bleibt unverändert. `NEWSLETTER_WEBSITE_KEY` und
  `NEWSLETTER_TURNSTILE_SECRET` werden einmalig für den ersten Kunden übernommen, danach gilt die Verwaltung.
- **Entscheidung:** Der Assistent bekommt bei jedem Werkzeug `kunde` und das Werkzeug `kunden`. Gibt es nur einen
  erlaubten, braucht es keine Angabe; sonst fragt er nach, statt zu raten.
- **Entscheidung:** Schlüsselwechsel wie in §5; im Swarm bindet `update.sh` `stack.schluessel-alt.yaml` ein, solange
  `<STACK>_encryption_key_old` existiert (dasselbe Muster wie beim alten Postausgangs-Passwort).
- **Entscheidung:** Migration heißt `0020`: der offene Zweig `k6/deploy-niveau` bringt eine eigene `0014`, die neben
  der vorhandenen umbenannt werden muss; 0015–0019 bleiben dafür frei.
- **Rückweg:** Migration 20 fügt nur hinzu. Das Abbild davor trennt aber keine Kunden: zurück darauf nur, solange es
  genau einen Kunden gibt, sonst bekäme ein Newsletter die Empfänger aller Kunden.

## 2026-12-07 – Kunde sichtbar, Farbe wählbar (Abnahme Karte 6C8D35D0)

- **Entscheidung:** Wer mehrere Kunden hat, sieht den aktiven Kunden auf dem Handy in der Kopfleiste und im Dialog
  „Benutzer einladen“. Mit nur einem Kunden bleibt beides wie bisher.
- **Grund:** Sonst landen Eingaben oder Zugänge beim falschen Kunden; mit einem Kunden wäre der Name nur Füllstoff.
- **Entscheidung:** Akzentfarbe über das Farbfeld des Browsers neben dem Code, ohne eigene Farbauswahl.
- **Grund:** Auf Handy und Desktop vorhanden, kein zusätzlicher Code; der Kontrast wird wie bisher in `theme.rs`
  angepasst.

## 2026-12-07 – Merge von k6/deploy-niveau nach `main`, zwei bzw. drei Fragen

- **Entscheidung:** Lino am 7.12. 18:35 (Frage B9E36E71): PR #24 mergen. Ersetzt „erst nach dem Versand“ vom 6.12.
- **Entscheidung:** `setup.sh` fragt unter Compose Adresse und erste Person, im Swarm zusätzlich die Datenbank. Keine
  SMTP-Fragen und keine SMTP-Optionen mehr.
- **Entscheidung:** `deploy/compose/update.sh` legt den fehlenden Schlüssel an und setzt beim Rückweg
  `NEWSLETTER_MIGRATE_ON_START=aus`, beim nächsten Update wieder `an`. Ersetzt „Compose hat kein Update-Skript“ (7.12.).
- **Grund:** Die Einrichtungsskripte aus beiden Branches sind zusammengeführt; was `main` in die Verwaltung gelegt hat,
  fragt das Skript nicht noch einmal ab.

## 2026-12-08 – Datenbank wie bei Todolino: Angaben in `.env`, nur das Passwort als Secret, ohne TLS (Karte 6A89D576)

- **Entscheidung (Lino, 8.12.):** `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER` in `.env`, Passwort im Secret
  `<STACK>_db_password`, kein TLS, `--db-tls` entfällt. Ersetzt für den Swarm den Eintrag vom 4.12. „Die ganze
  Datenbank-URL als ein Secret“. Die Namen der Secrets stehen als `*_SECRET` in `.env`; `settings.sh --secret-file`
  legt zum Ändern ein neues an.
- **Grund:** `setup.sh` verlangte TLS, das Programm ist ohne TLS gebaut: die Migration brach ab. Die Verbindung ließ
  sich nicht ändern, weil das Secret nicht lesbar ist.
- **Entscheidung:** `update.sh` stellt den Bestand in einem Einmal-Dienst mit Docker-Socket um (nur dort ist ein Secret
  lesbar); er gibt Host, Port, Name und Benutzer aus, das Passwort geht nur per Pipe in das neue Secret. Für den
  Rückweg auf das Abbild davor bleibt die alte Adresse ohne Zusätze eingebunden (`stack.database-url.yaml`).
- **Entscheidung:** Scheitert die Migration, stellt `update.sh` den alten Tag in `.env` wieder her; sonst meldete der
  nächste Lauf „läuft bereits“.

## 2026-12-08 – Adresse eines Empfängers ändern (Karte 4C5531D9)

- **Entscheidung:** Wie im technischen Konzept: Die neue Adresse braucht die Bestätigungs-Mail, bis dahin gilt die
  alte. Kein zweiter Bestätigungsweg: derselbe Link, dieselbe Seite, dazu die Spalte `contacts.request_email`.
- **Grund:** Mitarbeiter setzen nie ohne Bestätigung aktiv.
- **Entscheidung (nach Abnahme):** Der Wechsel schreibt Anmeldung und Einwilligung nicht um. Alte und neue Adresse
  stehen mit Zeit und IP der Bestätigung in `email_changes` und im Verlauf des Empfängers; das Protokoll bleibt
  ohne Adressen. Die Zeilen hängen am Kontakt und gehen beim Löschen mit.
- **Grund:** Sonst ginge verloren, woher die Person kommt und wohin frühere Newsletter gingen.
- **Entscheidung:** Nie bestätigte Adressen werden sofort ersetzt. Abgemeldete und Bereinigte bekommen keine neue
  Adresse; verworfen wird ein offener Wechsel durch Eintragen der bisherigen Adresse (Knopf in der Einzelansicht).
- **Grund:** Bei „unbestätigt“ gibt es nichts, was weiter gelten müsste, und ein Rückweg auf das vorige Abbild kann
  so keine unbestätigte Adresse aktivieren. Eine neue Adresse darf eine Abmeldung nicht aufheben.
- **Entscheidung:** Keine Mengengrenze je Empfänger für diese Mail.
- **Grund:** Nur angemeldete Personen mit eigenem Recht, jede Änderung steht im Protokoll; die 15-Minuten-Sperre
  der öffentlichen Anmeldung würde das Verbessern eines Tippfehlers blockieren.
- **Entscheidung:** „Unzustellbar“ zählt nur Sendungen seit der letzten Bestätigung.
- **Grund:** Sonst bliebe die neue Adresse als unzustellbar markiert, bis der nächste Newsletter rausgeht.

## 2026-12-08 – Einrichtung und Ausrollen: Nachbesserung zur Abnahme (Karte 6A89D576)

- **Entscheidung:** Der Datenbank-Teil von `setup.sh` ist der von Todolino (`origin/deploy`): Host, Port, Name,
  Benutzer, Secret-Name, `select 1` in `mariadb:12.3` vor dem Anlegen, „Trotzdem fortfahren?“, `--skip-checks`, ein
  vorhandenes Datenbank-Secret bleibt. Nicht übernommen ist `CHECK_NETWORK`: Der Newsletter-Stack hängt an keinem
  fremden Netz, die Angabe hätte keine Wirkung.
- **Grund:** Vorlagenregel (Lino, 8.12.); ein falsches Passwort fiel erst im Migrationsjob auf.
- **Entscheidung:** `update.sh` wiederholt `docker stack deploy` und die Aufrufe am Migrationsjob nur bei „update out
  of sequence“, höchstens fünfmal; jeder andere Fehler bricht sofort ab und nennt den nächsten Befehl.
- **Grund:** Swarm schreibt während eines Updates selbst am Dienst; ein neuer Versuch liest den Stand neu.

## 2026-12-09 – Konzept Mehrere Newsletter, `.env` und Login (Karten 5E69F4C5, 6F928B30, 601B1325)

- **Entscheidung (Lino hat am 10.12. alle fünf Fragen wie empfohlen beantwortet, Konzept am 10.12. 08:20 angenommen; `docs/konzept/mehrfach-newsletter.md`):** Der Newsletter ist eine
  Liste unterhalb des Kunden (`newsletters`, `abos`); aus dem Bestand wird „Newsletter 1“. In der Oberfläche heißt die
  Ausgabe „Versand“. Rechte je Newsletter über `gruppe_newsletter`. Kein dritter Baum, keine zweite Rechte-Lösung.
- **Grund:** Lino 9.12. „nicht nur für genau einen Newsletter, alles was Sinn macht per PWA anpassbar“; die Gruppen
  und Kunden aus Stufe 1/2 tragen die Rechte schon.
- **Entschieden (Lino 10.12., Antwort 1):** Der Login übernimmt Optik und Ablauf von thermoctl-fleet; Passkey bleibt der
  einzige Weg, Passwort und Authenticator-Code kommen nicht zurück (der Eintrag vom 4.12. „nur Passkey“ gilt weiter).
- **Entscheidung:** Texte, Logo, Akzentfarbe, Website-Schlüssel und Turnstile gelten je Newsletter (Vorgabe vom Kunden);
  sie stehen nicht mehr in der Umgebung (Übernahme einmalig wie bei Mailservern). Die `.env` hält nur 8 Start-Einträge plus 4
  Sonderfälle; Replikas, Grenzen, Abbild und Protokollstufe sind fest im Stack, der öffentliche Assistenten-Zugang ist ein Schalter
  der Verwaltung, das Proxy-Netz wird erkannt (Abschnitt 8 des Konzepts, zweite Fassung).

## 2026-12-10 – Mehrfach-Newsletter Stufe B: `contacts` bleibt vorerst die Quelle, `abos` folgt (Karte 213FDC95)

- **Entscheidung:** Migration `0021` fügt nur hinzu (`newsletters`, `abos`, `gruppe_newsletter`, `campaigns.newsletter_id`,
  `user_groups.alle_newsletter`). „Newsletter 1“ je Kunde und das Kopieren von `contacts` nach `abos` macht
  `newsletter::abgleichen` direkt nach den Migrationen unter derselben Sperre (`Store::migrate`); danach laufen
  Prüfzahlen (Kontakte = Abos je Kunde, Status, Token, jede Ausgabe mit Newsletter), bei Abweichung bricht der
  Migrationsjob ab. Jede Schreibstelle an Personen zieht das Abo in derselben Transaktion nach (`abo_abgleichen`).
- **Abweichung vom Konzept (Abschnitt 3, Schritt 6):** Dort wird `abos` die Quelle und `contacts` gespiegelt. In
  Stufe B liest noch kein Weg aus `abos`; die Quelle umzudrehen hätte alle Lese- und Schreibwege (Stufe C und D)
  vorweggenommen. Die Richtung kehrt sich mit Stufe C um. Grund: weniger Risiko an der laufenden Installation, der
  Rückweg bleibt trivial, weil das vorige Abbild weiter `contacts` schreibt und jedes Update (auch nach Rückweg)
  `abos` neu abgleicht (nur Kunden mit genau einem Newsletter).
- **Entscheidung:** Das Kopieren steht nur einmal im Programm (nicht zusätzlich in der SQL-Migration). Grund: zwei
  Fassungen derselben Logik laufen auseinander.
- **Entscheidung:** `cleaned` bleibt an der Person, im Abo steht „abgemeldet“; `abos` trägt auch IPs und die offene
  Anfrage (`request_*`), damit kein Einwilligungsnachweis verloren geht.


## 2026-12-11 – `.env` nur für das, was vor dem Start feststehen muss

Entscheidung: Texte, Farbe, Adressen und Schalter stehen in der Datenbank. Newsletter 1 und Kunde 1 übernehmen die
Werte der Umgebung einmalig (Marker `env_uebernommen` bzw. `angaben_uebernommen`); die Schalter der Installation
(Assistenten-Zugang, Foto-Quellen, zusätzliche Proxys) liegen in der Tabelle `einstellungen` (Migration 0022) und
werden im Speicher gehalten, daher gelten Änderungen ohne Neustart (ein Replikat).
- Private Netze gelten automatisch als Proxy; `NEWSLETTER_TRUSTED_PROXIES` ist nur Übernahmequelle.
- Die Übernahmevariablen bleiben in den Stacks durchgereicht (wie `SMTP_*`), damit das Update sie sieht; Entfernen
  in einer späteren Aufräumfassung.
- Der Browser-E2E-Lauf der Texte-Instanz hat eine eigene Datenbank `browser_texte`, weil zwei Instanzen mit
  verschiedenen Texten sonst dieselbe Übernahme widersprüchlich besetzen.
- Nachbesserung nach der Abnahme (11.12.): `.env.example` enthält nur Startwerte (15 statt 60 Zuweisungen); Inhalte,
  Adressen, Schalter, feste Werte und Altlast stehen nicht mehr in Vorlage und Menü von `settings.sh`. Die Stacks
  reichen sie mit Standardwerten weiter (Übernahme beim Update, Sonderfälle). Übernommene Proxy-Netze ohne die
  automatisch erkannten privaten Netze. Offen (Aufräum-Fassung): Altlast-Variablen und Setup-Optionen entfernen.
  Tabelle: `docs/abnahme/env-variablen-tabelle.md`.

## 2026-12-11 – Nachbesserung zur Abnahme Stufe B (Karte 213FDC95)

- **Sperre „zweiter Newsletter → Rückweg verweigert“ (Linos Antwort 5) gehört zu Stufe D** (Karte 326E3BDA, Seite
  „Newsletter“ mit Anlegen). Erst dort kann ein zweiter Newsletter entstehen; dann bekommt `update.sh --rollback`
  die Sperre, der Anlegen-Dialog die Warnung und `update-probe.sh` den Lauf „zweiten Newsletter anlegen → Rückweg
  verweigert“. In Stufe B gibt es keinen Weg zu einem zweiten Newsletter, also nichts zu sperren.
- **(Kommentar in `0021` sagt „unter derselben Sperre“; ihn nicht ändern, das änderte die Prüfsumme der Migration.)**
- **Prüfzahlen laufen unter der Migrationssperre und mit drei Versuchen.** Im Swarm schreiben beim Update noch alte
  Repliken `contacts` ohne `abos`; ein einzelner Abgleich könnte eine gleichzeitige Anmeldung verpassen. Der Job
  gleicht bis zu dreimal neu ab, bevor er abbricht; die Meldung nennt den nächsten Schritt (erneut ausführen, Rückweg,
  Sicherung).
- **Bericht vor der Migration:** `Store::migrate` schreibt „Kontakte je Status“ ins Protokoll, bevor Migrationen laufen.
- **Update-Probe:** Altdaten enthalten jetzt auch abgemeldet und bereinigt; ein alter Bestätigungslink wird nach Update und
  Rückweg aufgerufen (`/api/bestaetigen`).


## 2026-12-11 – Seite „Server“ mit mehreren Repliken, `settings.sh` nur mit wirksamen Werten (Karte 11D4B3AD)

- **Entscheidung:** Jede Replik liest die Schalter der Installation alle 2 Sekunden neu aus `einstellungen`. Ergänzt den
  Eintrag „`.env` nur für das, was vor dem Start feststehen muss“ (dort: ein Replikat).
- **Grund:** Kleinster Weg ohne neuen Dienst: eine Abfrage mit vier Zeilen, und die Schalter bleiben für jede Anfrage
  ohne Datenbankzugriff lesbar. Eine Replik bleibt der Standard (Drosselung zählt je Prozess).
- **Entscheidung:** Variablen, die das Programm nur beim ersten Start liest, tragen in `config-registry.tsv` bei
  `apply` den Wert `start`. `settings.sh` zeigt sie weder im Menü noch in `--list` und lehnt `--set` ab, auch den
  Ersatz von Website-Schlüssel und Turnstile-Geheimnis. `--check` und `--unset` kennen sie weiter, `setup.sh` darf sie
  beim Einrichten setzen.
- **Grund:** Ein Wert, den man ändern kann und der nichts bewirkt, führt in die Irre; dieselbe Tabelle bleibt die
  einzige Stelle.

## 2026-12-10 – Linos Antworten auf die fünf Fragen zum Mehrfach-Newsletter (Karten 5E69F4C5, F083C570)

Lino 10.12., 06:44–06:46, alle fünf wie empfohlen (Konzept Abschnitt 11):
1. **Login:** Optik und Ablauf von Fleet, **Passkey bleibt der einzige Weg**; kein Passwort, kein Authenticator-Code.
2. **Begriffe:** In der Oberfläche heißt die Liste „Newsletter“, die einzelne Ausgabe „Versand“ (im Code weiter `campaigns`).
3. **Bestätigung je Newsletter:** Jede Anmeldung bekommt ihre eigene Bestätigungs-Mail, auch bei bekannter Adresse.
4. **Abmelden:** Der Link meldet nur diesen Newsletter ab; die Seite bietet danach „Auch von allen anderen abmelden“.
5. **Rückweg:** Der einfache Rückweg gilt nur bis zum zweiten Newsletter (Warnung beim Anlegen), danach nur über die
   Sicherung. Die Sperre baut Stufe D (Eintrag vom 11.12.).

## 2026-12-12 – Interne Stellschrauben sind fest; Stacks reichen Inhalte leer durch

- **Entscheidung:** Abbild, Repliken, CPU/Speicher, `RUST_LOG`, `NEWSLETTER_SEND_MAX_ATTEMPTS`,
  `NEWSLETTER_SEND_POLL_MS` und `NEWSLETTER_TURNSTILE_VERIFY_URL` kommen nicht mehr aus der Umgebung. Die Tests
  setzen Protokoll, Takt und Prüfadresse nur im E2E-Bau (Feature `e2e`). Löst den Teilsatz „nur für Sonderfälle
  überschreibbar“ vom 11.12. ab (Konzept Mehrfach-Newsletter 8.2: **F**).
- **Entscheidung:** Übernahmewerte für Inhalte und Schalter reichen die Stacks ohne Standardwert durch; eine leere
  Variable gilt als nicht gesetzt (vorher brach ein leerer Text den Start ab).
- **Grund:** Mit Standardwerten warnte das Programm ab dem zweiten Start bei jeder Installation.

## 2026-12-10 – Anmeldung im Aussehen von thermoctl-fleet (Karte 601B1325)

- **Entscheidung (Lino, 10.12.):** Nur das Aussehen von Fleet, der Passkey bleibt der einzige Weg. Kein Passwort,
  kein TOTP.
- **Grund:** Ergänzt „Anmeldung nur per Passkey“ vom 4.12.; ein zweiter Weg wäre ein zweites Angriffsziel.
- **Entscheidung:** Sperre mit den Werten von Fleet: je Adresse 5 Fehlversuche in 15 Minuten → 15 Minuten, je Konto 50
  in 24 Stunden → 60 Minuten mit Mail an die Verwaltung. Gezählt wird im Speicher des Programms (eine Replik, ein
  Neustart hebt Sperren auf). Der Link per E-Mail geht auch während der Sperre.
- **Grund:** Gleiches Verhalten in beiden Systemen; niemand wird endgültig ausgesperrt.
- **Entscheidung:** Jeder gescheiterte Versuch zeigt denselben Satz („Anmeldung fehlgeschlagen. Bitte Passkey prüfen
  oder einen Link per E-Mail anfordern.“), auch ein Abbruch im Dialog des Geräts.
- **Grund:** Von außen nicht erkennbar, ob es ein Konto gibt; der nächste Schritt ist immer derselbe.
- **Entscheidung:** Die erneute Bestätigung gilt 5 Minuten, eine frische Anmeldung zählt dazu. Sie ist nötig für
  Personen, Gruppen, Rechte, Einstellungen, Mailserver, eigene Passkeys, die eigene Anmelde-Adresse und den Download
  der Empfängerliste; nicht für das Schreiben und Senden von Newslettern (dafür gibt es die Test-Mail mit Code).
- **Grund:** Das sind die Wege, auf denen eine offene Sitzung dauerhaft Zugang oder alle Adressen hergibt.
- **Entscheidung:** Die Geräteliste nennt nur die Art des Geräts (Mac, iPhone, Windows-PC …) und die letzte Nutzung,
  keine IP-Adresse und keine Browser-Kennung. Fleet (Karte DE463E28) hat noch keine solche Liste; dort ist der Stand
  als Kommentar hinterlegt.
- **Grund:** Reicht zum Wiedererkennen, speichert nichts Zusätzliches über die Person.
- **Entscheidung:** Eine neue Anmelde-Adresse gilt erst nach dem Klick in der Mail an die neue Adresse (60 Minuten),
  bis dahin gilt die alte.
- **Grund:** Wie beim Adresswechsel eines Empfängers; ein Tippfehler sperrt niemanden aus.
- **Entscheidung:** Beim Einrichten über den Link fragt die Seite keinen Gerätenamen mehr ab; der Passkey heißt nach
  der Art des Geräts und lässt sich unter „Mein Konto“ umbenennen.
- **Grund:** Ein Schritt weniger bis zur ersten Anmeldung.
- **Entscheidung:** Migration 0023 (0021 und 0022 hat main inzwischen belegt).
- **Grund:** Beide Zweige liefen gleichzeitig; beim Zusammenführen am 11.12. umnummeriert.

## 2026-12-11 – Anmeldeseite ohne Zeilen, Kunden-Umschalter mit Pfeilabstand (Karten 601B1325, 6C8D35D0)

- **Entscheidung (Lino, 11.12.):** Auf der Anmeldeseite entfallen „Ein guter Eindruck.“ und „Ein klarer Überblick.“;
  „Ihre Newsletter.“ bleibt.
- **Entscheidung:** Der Kunden-Umschalter in der Seitenleiste nutzt den eigenen Pfeil (`feld-auswahl`) wie die übrigen
  Auswahlfelder, der Systempfeil saß zu nah am Rand. Das Browser-E2E prüft beides.
- **Grund:** Eine Lösung für Auswahlfelder statt einer zweiten; mit dem Zusammenführen von PR #34 liegt die Migration
  der Anmeldung als 0023 vor (0021, 0022 belegt von main).

## 2026-12-11 – Stufe E: Rechte je Newsletter (Karte 439689C7)

- **Entscheidung:** Eine zentrale Prüfung (`src/rechte.rs`) liefert je Person und Kunde einen `Zugriff` und je Recht einen
  `Umfang` (alle Newsletter oder eine Auswahl). Kundenrechte gelten immer für alle, Superadmins haben alles, mehrere
  Gruppen ergeben die Vereinigung. Alle Abfragen auf Kontakte, Abos und Versände bekommen ihren Filter aus dem Umfang.
- **Grund:** Ein einziger Ort, an dem „darf Person P das für Newsletter N“ entschieden wird, lässt sich testen; der
  Quelltext-Scan im Matrixtest findet jede neue Abfrage ohne Filter.
- **Entscheidung:** Ein Objekt außerhalb des Umfangs gibt 404 („gibt es nicht“), nicht 403.
- **Grund:** Sonst verriete schon die Antwort, dass es den Versand oder die Person bei einem anderen Newsletter gibt.
- **Entscheidung:** Ungefilterte Abfragen sind nur mit `// nl-frei: <Grund>` erlaubt; der Scan scheitert sonst.
- **Grund:** Die Ausnahme ist sichtbar und prüfbar, statt unbemerkt zu entstehen.
- **Entscheidung:** `newsletter.bearbeiten` und `newsletter.verwalten` kommen erst mit Stufe D (Seite „Newsletter“).
- **Grund:** Vorher gäbe es kein Recht mit Verbraucher; tote Rechte würden nur verwirren.
- **Entscheidung:** Kontakt anlegen und Import prüfen das Recht für den Ziel-Newsletter; Abos in einem zweiten Newsletter
  anlegt erst Stufe C/D. „Heute gesendet“ und die Mailserver-Grenzen bleiben je Kunde.
- **Grund:** Die Grenzen des Mailservers gelten für alle Newsletter eines Kunden gemeinsam.
- **Entscheidung:** Empfänger einer Freigabe sind die Abos des Newsletters der Kampagne, sobald der Kunde mehr als einen
  Newsletter hat; bei einem Newsletter bleibt es bei `contacts`.
- **Grund:** Der Spiegel von Stufe B gilt nur bei genau einem Newsletter.
- **Entscheidung:** Update-Probe prüft jetzt gegen die höchste Migrationsnummer im Repo statt fest `21`.
- **Grund:** Seit Migration `0022` brach die Probe auf `main` im Rückweg-Schritt ab.

## 2026-12-11 – Stufe E, Nachbesserung nach der Abnahme (Karte 439689C7)

- **Entscheidung:** Rechte und Newsletter-Auswahl einer Gruppe speichert die Oberfläche mit **einer** Anfrage
  (`POST /verwaltung/api/gruppen/{id}/rechte` mit optionalem `newsletter`); der Server schreibt beides in einer Transaktion.
  Die Route `/newsletter` verlangt jetzt auch die erneute Bestätigung.
- **Grund:** Zwei Anfragen konnten halb gelingen: neue Rechte galten dann für alle Newsletter.
- **Entscheidung:** Die Gruppenansicht zeigt die Newsletter-Auswahl immer (sobald der Kunde mehrere Newsletter hat), trennt die
  Rechte in „nur für die gewählten Newsletter“ und „für den ganzen Kunden“ und nennt in einem Satz, was Mitglieder sehen
  (Entwurf 18/19).
- **Grund:** Sonst glaubt man, auch „Mailserver“ oder „Gruppen verwalten“ seien auf einen Newsletter beschränkt.
- **Entscheidung:** Der Quelltext-Scan prüft alle Dateien unter `src/` (ohne Testteil); die bisher ungeprüften Abfragen (58 Stellen)
  tragen jetzt `// nl-frei: Grund` (Versand-Ebene nach Prüfung, öffentliche Wege, Systemläufe, Kundenebene).
- **Grund:** Die MCP- und Importwege führen ihre Abfragen in `versand.rs`, `store.rs` und `import.rs` aus.
- **Entscheidung:** Nennt ein Werkzeug mit `id` zusätzlich `newsletter`, muss der Versand zu diesem Newsletter gehören,
  sonst wird abgelehnt („gehört zu einem anderen Newsletter“).
- **Grund:** Der Parameter wurde angeboten, aber still übergangen.
- **Zu `newsletter.bearbeiten` / `newsletter.verwalten`:** Weiter Stufe D; Entscheidung über eine Folgekarte liegt beim Brain.

## 2026-12-12 – Mailserver: Passwort gilt je Ziel, Ziele begrenzt (Karte D69E9A58)

- **Entscheidung:** Ein gespeichertes Mailserver-Passwort gilt nur für Server, Port und Benutzer, für die es eingegeben
  wurde (auch nicht beim Wechsel auf „ohne Verschlüsselung“). Ändert sich eines davon ohne neues Passwort, wird es
  gelöscht; die Oberfläche zeigt „fehlt“ und verlangt es neu.
- **Entscheidung:** Die Verwaltung nimmt keine Mailserver-Ziele im eigenen Rechner oder in privaten Netzen an (auch
  nicht über Namen, die dorthin auflösen), beim Anlegen, Ändern und vor der Test-Mail. Ausnahme nur mit dem
  Testhaken `NEWSLETTER_MAILSERVER_INTERN=an` (Tests mit Mailpit): Wie die anderen festen Werte (Eintrag vom 12.12.)
  liest ihn nur der E2E-Bau, das ausgelieferte Programm nie; er steht nicht in Stacks, Vorlage und Registry und
  nicht in der Verwaltung.
- **Grund:** Kein Schalter in der Verwaltung und keiner im Betrieb, damit ihn kein Kunden-Verwalter und kein
  versehentlich gesetzter Wert umlegen kann. Das Übernehmen aus `SMTP_*` beim ersten Start bleibt davon unberührt
  (Betreiber-Angabe, kein Kunden-Eingriff).

## 2026-12-12 – Mailserver im eigenen Netz: Freigabe durch den Betreiber, Ziel an die Verbindung gebunden (Karte D69E9A58, Nachbesserung)

- **Entscheidung (ersetzt „kein Schalter im Betrieb“ vom selben Tag):** Der Betreiber (Superadmin) gibt auf der Seite
  „Server“ den Schalter „Mailserver im eigenen Netz“ frei (`interne_mailserver` in `einstellungen`, gilt sofort, mit
  Rückfrage, wirkt auf alle Repliken nach höchstens 2 Sekunden). Er gilt für die ganze Installation. Ohne Freigabe nimmt
  das Programm nur öffentliche Ziele. Kunden-Verwalter ohne Superadmin-Recht sehen und ändern ihn nicht.
- **Grund:** Ein Relay im Haus (Postfix im selben Docker-Netz) ist ein üblicher Betrieb; ohne Weg dorthin wäre die
  Sperre für den Betreiber eine Sackgasse. Die Entscheidung liegt beim Betreiber, nicht bei einem Kunden.
- **Entscheidung:** Das Ziel wird bei jedem Versand geprüft, nicht nur beim Einrichten (Kampagnen-Versand, Test-Mail
  und alle Bestätigungs-Mails). Der Name wird einmal aufgelöst, die Prüfung gilt dieser Adresse, und die Verbindung
  geht an genau diese Adresse (das Zertifikat wird weiter für den Namen geprüft). Damit hilft „erst öffentlich, dann
  intern“ per DNS (Rebinding) nicht. Gesperrter Versand wartet (`SendError::Wartet`, siehe unten): nichts geht raus,
  der Newsletter bleibt stehen, nach der Freigabe läuft er weiter.
- **Entscheidung:** Ein schon gespeicherter Mailserver im eigenen Netz bleibt bearbeitbar, solange Server und Port
  gleich bleiben (Bezeichnung, Absender, Grenzen, Benutzer). Ein neues oder geändertes Ziel wird geprüft.
- **Entscheidung:** Weitere gesperrte Bereiche: IPv6 NAT64 `64:ff9b::/96`, 6to4 `2002::/16` und IPv4-kompatibel
  `::a.b.c.d` mit der eingebetteten IPv4-Adresse, Site-Local `fec0::/10`.
- **Entscheidung:** Die Maske „Mailserver“ verlangt das Passwort neu, sobald Server, Port, Benutzer oder
  Verschlüsselung („keine“) geändert werden: Hinweis „bitte neu eingeben“ statt „Leer lassen“, kein Platzhalter
  „gespeichert“, Speichern ohne Passwort bleibt aus. Fehlt es danach doch, meldet die Maske eine Warnung statt „ist
  gespeichert“ in Grün.
- **Folge beim Update:** Wer einen Mailserver im eigenen Netz benutzt (auch einen, der beim ersten Start aus
  `SMTP_*` übernommen wurde), muss den Schalter nach dem Update einmal einschalten; bis dahin geht über ihn nichts
  hinaus (Versand bleibt stehen, die Verwaltung sagt warum). Der Testhaken `NEWSLETTER_MAILSERVER_INTERN` bleibt
  nur im E2E-Bau und ändert daran nichts.

## 2026-12-13 – Wartender Versand: gesperrtes Ziel und fehlendes Passwort verbrauchen keine Versuche (Karte D69E9A58, Nachbesserung 2)

- **Entscheidung:** Ein gesperrtes Ziel (Mailserver im eigenen Netz ohne Freigabe) und ein fehlendes Passwort sind kein
  vorübergehender Fehler mehr, sondern ein eigener Zustand `SendError::Wartet`. Die Sendung bleibt `pending`, der
  Versuchszähler wird zurückgenommen, `max_attempts` greift nie, und alle offenen Sendungen des Newsletters warten mit
  (Pause 2 Minuten, ein Eintrag je Newsletter statt je Empfänger). Der Newsletter endet nicht im Fehler.
- **Grund:** Mit `Temporary` waren die vier Versuche nach etwa 36 Minuten aufgebraucht, danach stand jede Sendung
  endgültig auf `failed` ohne Weg zum erneuten Senden. Das widersprach der Zusage „bleibt stehen, läuft nach der
  Freigabe weiter“ und sperrte den Betreiber nach dem Update aus (K5).
- **Entscheidung:** Der Grund steht in `last_error` mit dem Vorsatz „Wartet: “ und kommt im Bericht als `wartet`. Die
  Verwaltung zeigt ihn auf der Versandseite und als Warnung in der Übersicht (mit dem Weg: „Server“ bzw.
  „Mailserver“). Schaltet der Betreiber das Ziel frei oder trägt jemand das Passwort ein, werden die wartenden
  Sendungen in wenigen Sekunden geweckt statt erst nach der Pause.
- **Grund:** „Die Verwaltung sagt warum“ muss auch ohne Blick ins Protokoll stimmen. Vorübergehend bleiben weiter
  Verbindungs- und 4xx-Fehler sowie ein nicht auffindbarer Name; sie verbrauchen Versuche wie bisher.
- **Entscheidung (Nachbesserung 3):** Der Wartetext in `SendError::Wartet` nennt nur Grund und Weg. Der Satz „Der Versand
  wartet … Danach läuft er von selbst weiter.“ steht nur dort, wo wirklich ein Versand wartet (Versandseite, Übersicht, für
  jeden wartenden Newsletter). Eine Test-Mail wartet auf nichts; ihre Meldung bittet, sie nach der Änderung erneut zu
  senden. Der Grund steht auf allen offenen Sendungen des Newsletters, nicht nur auf der, die an die Sperre lief.
- **Grund:** Derselbe Text erschien sonst in der Test-Mail-Meldung und versprach dort ein Weiterlaufen, das es nicht gibt.
- **Entscheidung (Nachbesserung 4):** Beim Wecken (Freigabe durch den Betreiber, Passwort eingetragen, Mailserver
  gewechselt) wird der Vermerk „Wartet: …“ an allen geweckten Sendungen geleert, auch wenn ihre Frist schon fällig war.
  Wartet eine Sendung erneut, setzt der nächste Versuch ihn wieder.
- **Grund:** Sonst meldeten Versandseite und Übersicht bis zur letzten Mail „Der Versand wartet …“, obwohl er längst lief.

## 2026-12-13 – Anmeldung in der Verwaltung hält länger (Karte A76DB4DA)

- **Entscheidung:** Eine Sitzung endet nach 8 Stunden ohne Nutzung (vorher 30 Minuten), spätestens nach 24 Stunden
  (vorher 12), auch bei ständiger Nutzung. Das Cookie bekommt `Max-Age` in Höhe der Höchstdauer (86400 s) statt eines
  reinen Sitzungs-Cookies; so übersteht die Anmeldung das Schließen des Browsers und der PWA auf dem iPhone.
  `HttpOnly`, `SameSite=Strict`, `Secure` (bei https) und der Pfad bleiben.
- **Grund:** Lino (13.12.): Sitzungen in der PWA sollen mindestens 8 Stunden halten. Die Höchstdauer verhindert, dass
  ein einmal gestohlenes Cookie dauerhaft gilt; das Cookie läuft nicht länger als die Sitzung auf dem Server.
- **Bleibt:** erneute Bestätigung per Passkey bei heiklen Änderungen (5 Minuten), Sitzungsliste mit „Abmelden“, Sperren
  und Einrichtungslink beenden alle Sitzungen sofort (die Sitzung wird bei jeder Anfrage gegen den Benutzer geprüft),
  OAuth-Zugänge für Assistenten unverändert.
- **Aufräumen:** Beim Anmelden werden auch Sitzungen gelöscht, die nur im Leerlauf abgelaufen sind (sonst blieben sie bis
  zu 24 Stunden in der Tabelle); die Sitzungsliste im Konto zeigt nur Sitzungen, die noch nicht im Leerlauf abgelaufen
  sind.
- **Sicherheitsrückblick:** Ein gestohlenes Cookie ist jetzt bis zu 24 Stunden brauchbar statt 12, nach 8 Stunden Pause
  nicht mehr. Dagegen stehen: Cookie nicht per Skript lesbar, nur über https gesendet, nie an andere Seiten
  (`SameSite=Strict`), Token mit 256 Bit Zufall und nur als Hash gespeichert, neues Token je Anmeldung (keine
  Sitzungsfixierung), Passkey-Bestätigung vor Änderungen an Zugängen und Adressen, Sperre wirkt sofort. Offene Grenze:
  Die Sitzung ist nicht an das Gerät oder die Adresse gebunden; wer das Cookie hat, ist angemeldet, bis die Person die
  Sitzung im Konto beendet.

## 2026-12-13 – Rückfrage vor jeder Mail aus der Verwaltung (Karte C7D02F07)

- **Entscheidung:** Jede Aktion der Verwaltung, die eine Mail auslöst, fragt zuerst. Der Server prüft nach der
  Validierung die Kopfzeile `X-Mail-Bestaetigt: ja`; fehlt sie, antwortet er `428` mit den Angaben zur Mail (an wen,
  Betreff, Absender, Gültigkeit des Links) und legt nichts an, sendet nichts. Die Oberfläche zeigt dafür einen
  gemeinsamen Dialog (`MailBestaetigung.svelte`, Server `src/mailfrage.rs`) und wiederholt dieselbe Anfrage nach „Ja“
  mit der Kopfzeile. „Zurück“ lässt alle Eingaben stehen.
- **Grund:** Die Frage muss auch für Aufrufe gelten, die nicht über die Oberfläche kommen; eine reine Frontend-Frage
  ließe sich umgehen und bräuchte je Aktion eigenen Zustand. Mit der Kopfzeile bleibt es eine Anfrage-Antwort-Schleife.
- **Entscheidung:** Sieben Aktionen: Benutzer einladen, Link schicken, Anmelde-Adresse ändern, Empfänger hinzufügen
  (auch Bestätigungs-Mail erneut), Empfänger-Adresse ändern, Test-Mail zu einem Newsletter und Test-Mail eines
  Mailservers. Die beiden Test-Mails standen nicht auf der Karte; sie schicken ebenfalls eine Mail aus einer Aktion.
- **Keine zweite Frage:** „Versand freigeben“ hat schon die Rückfrage mit dem Code aus der Test-Mail; dort nennt der
  Knopf jetzt die Empfängerzahl („An n Empfänger freigeben und versenden“). „Fortsetzen“ ist schon freigegeben,
  der Import schickt keine Mails. Nicht betroffen: Anmeldung auf der Website, Abmelde-Link, Kontosperre, Versandbericht
  und der selbst angeforderte Link auf der Anmeldeseite.
- **Entscheidung:** Ein Doppelklick schickt nur eine Mail: Die Oberfläche sperrt den Knopf, der Server hält dieselbe
  Aktion derselben Person für denselben Kunden und dasselbe Ziel 3 Sekunden lang als erledigt (Antwort 200
  `schon_gesendet`). Misslingt die Aktion, wird die Sperre sofort frei. Der Speicher liegt im Prozess; bei mehreren
  Instanzen fängt der Server einen Doppelklick auf verschiedene Instanzen nicht ab, die Sperre des Knopfs bleibt.
- **Entscheidung:** Hat die Adresse schon ein Konto bei einem anderen Kunden, steht das nur bei Superadmins in der
  Frage („nur ein Hinweis, kein neuer Link“). Alle anderen dürfen das Konto nicht verbinden; für sie geht keine Mail
  raus, also gibt es keine Frage (siehe Nachbesserung unten).
- **Grund der 3 Sekunden:** Lang genug für Doppelklick und Wiederholung durch den Browser, kurz genug, dass eine
  bewusst zweite Mail (z. B. nach geänderter Adresse) nicht hängen bleibt. Beim Mailserver-Test zählt ein geändertes
  Ziel (Host, Port) als neue Aktion.

### Nachbesserung zur Abnahme (Karte C7D02F07, 13.12.)

- **Entscheidung:** Die Rückfrage kommt nur, wenn wirklich eine Mail rausgeht. Der Server sagt den Ausgang vorher, ohne
  etwas zu ändern (`benutzer::einladung_fall`, `Store::adresse_fall`, Status des Kontakts), und fragt dann nicht:
  Einladung einer Person, die schon zu diesem Kunden gehört, gesperrt ist oder deren Konto bei einem anderen Kunden die
  Person nicht verbinden darf (Antwort gleich die Meldung); „Neue Adresse verwerfen“ (die bisherige Adresse bei offenem
  Wechsel, sie schickt keine Mail); Empfänger hinzufügen, wenn die Adresse schon bestätigt ist.
- **Grund:** Die Frage kündigte Mails an, die nie kamen („Jetzt geht eine E-Mail raus“, danach „schon einen Zugang“).
  Wer nicht alle Kunden verwaltet, erfährt dadurch nichts Neues: die Meldung kam vorher auch, nur erst nach dem „Ja“.
- **Entscheidung:** Der Hinweistext folgt dem Fall. Adresse eines angemeldeten Empfängers ändern: der Newsletter geht
  bis zur Bestätigung an die bisherige Adresse (mit Adresse genannt). Nie bestätigte Adresse: wird sofort ersetzt (so
  verhält sich `adresse_aendern`). Empfänger hinzufügen: neue Adresse oder schon eingetragen, aber nicht bestätigt.
- **Entscheidung:** Kleinigkeiten: Der Knopf zum Link heißt „Link schicken“; der Dialogtext sagt „Erst wenn Sie … wählen,
  geht die Mail raus; bis dahin ändert sich nichts“ (bei der Test-Mail wird nichts „angelegt“); wiederholte Test-Mail
  innerhalb der Sperrfrist meldet „schon unterwegs“ statt „an undefined“.

### Nachbesserung, zweite Runde (Karte C7D02F07, 13.12.)

- **Entscheidung:** „Empfänger hinzufügen“ nennt den wahren Status der Adresse. Abgemeldet: „Diese Adresse hat sich
  abgemeldet. Die Bestätigungs-Mail lädt sie ein, sich wieder anzumelden.“ Bereinigt: „… wurde bereinigt. Die
  Bestätigungs-Mail versucht es noch einmal.“ Nur wartend heißt „noch nicht bestätigt“.
- **Entscheidung:** Greift die Grenze je Empfänger (mindestens 15 Minuten zwischen zwei Bestätigungs-Mails, höchstens 5
  in 24 Stunden; `notify`), geht keine Mail raus, also fragt der Server nicht (`Store::bestaetigung_gesperrt` prüft
  dieselbe Regel wie `notify`, ohne etwas zu ändern). Die Antwort trägt `"grund": "sperrfrist"` (oder `"angemeldet"`),
  und die Oberfläche sagt es: „… steht schon in der Liste. Es geht keine weitere Bestätigungs-Mail raus: Zwischen zwei Mails liegen mindestens 15
  Minuten, und je Adresse gehen höchstens 5 in 24 Stunden“ statt „ist bereits eingetragen“ (der Text nennt beide
  Grenzen, weil die Antwort nicht verrät, welche greift; er behauptet nichts über die Zeit seit der letzten Mail). Der Satz „Die Rückfrage kommt nur, wenn wirklich eine Mail rausgeht“ gilt damit auch hier.
- **Entscheidung:** Die eigene bisherige Anmelde-Adresse im Konto (auch in anderer Schreibweise) wird vor der Rückfrage
  abgewiesen („Das ist schon Ihre Adresse.“).
- **Grund:** Die Frage darf nichts Falsches über den Empfänger sagen und keine Mail ankündigen, die nicht kommt. Die
  Rückfrage zu einer Adresse, die ein anderer Zugang besitzt, bleibt: dort soll die Antwort absichtlich nichts verraten.

## 2026-12-13 – HTML-Vorschau der Mail auf der Versandseite (Karte FF6A109B)

- **Entscheidung:** Der Server baut die Vorschau mit demselben Aufbau wie den Versand (`campaign_mail`, über
  `versand::vorschau_mail`), nur mit einem Platzhalter-Token im Abmelde-Link. Das HTML liegt kurz (60 Minuten) im
  Speicher des Programms (60 Minuten), gebunden an die anfordernde Person, und wird als eigenes Dokument unter
  `/verwaltung/vorschau/<zufall>` in einen `iframe` mit leerer `sandbox` geladen. Dieses Dokument trägt eine eigene
  Richtlinie (`default-src 'none'`, Stile im Dokument, Bilder nur `https:`, keine Formulare, `sandbox`). Die
  Richtlinie der Oberfläche bekommt dafür `frame-src 'self'`. Anfordern (`POST /verwaltung/api/versaende/vorschau`)
  braucht `versand.lesen`; ein Newsletter wird wie bei `versand_einzeln` auf Kunde und Umfang geprüft.
- **Grund:** `srcdoc` erbt die strenge Richtlinie der Oberfläche; dann fehlten eingebettete Stile und Bilder. Ein
  eigenes Dokument kann sie eigens setzen. Der Aufruf über den Browser kann den Kopf `X-Mandant` nicht senden, darum
  zwei Schritte (Anfordern mit Kunde und Recht, Abholen mit Sitzung und Person). Im Speicher statt in der Datenbank,
  weil eine ungespeicherte Vorschau nichts hinterlassen soll; bei mehreren Repliken (heute eine) müsste die Anfrage
  dieselbe Replik treffen.
- **Entscheidung:** `<base target="_blank">` wird ins Vorschau-HTML eingefügt, sonst bleibt es die verschickte Mail.
  Grund: Klicks auf Links laden so nicht im Rahmen; die Sandbox ohne Pop-ups lässt sie ins Leere laufen.
- **Entscheidung (Nachbesserung):** Derselbe Inhalt derselben Person bekommt dieselbe Adresse (Frist wird verlängert);
  je Person gelten höchstens 12 Vorschauen, insgesamt 2000, darüber verdrängt die jüngste die älteste. Es gibt keine
  Abweisung („Zu viele Vorschauen“) mehr. Die Oberfläche fragt nur neu an, wenn sich Nummer, Betreff, Text, HTML oder
  Mailserver ändern (`$derived`-Schlüssel), nicht bei jeder Fortschrittsabfrage des laufenden Versands.
- **Grund:** Bei laufendem Versand holt die Seite alle 5 Sekunden den Stand; jede dieser Abfragen belegte einen
  Platz, nach 200 Plätzen bekamen alle ein 429. Der Mailserver gehört zum Schlüssel, weil Absender und Fußzeile von
  ihm kommen. „Handy“ ist höchstens 390 Pixel breit und passt sich dem Fenster an, „Rechner“ bleibt 720 Pixel breit
  und lässt sich seitlich wischen, damit die Wahl auf dem Handy etwas ändert.

## 2026-12-14 – Übersicht vor dem Anlegen in `setup.sh` (Karte EF49591A)

- **Entscheidung:** Die whiptail-Oberfläche aus Karte 1EC18CA9 (`deploy/swarm/lib.sh`) bleibt. Ergänzt ist das, was
  gegenüber dem Setup-Menü des Formular-Backends fehlte: nach den zwei bzw. drei Fragen eine Übersicht, in der sich
  jede Angabe ändern lässt, bevor etwas angelegt wird. Keine neuen Fragen. Nur im Dialog; im Zeilenmodus und mit
  `--yes` bleibt der Ablauf gleich.
- **Entscheidung:** Ungültige E-Mail-Adresse und leeres Passwort werden im interaktiven Lauf neu erfragt; aus einer
  Option (`--admin-email`) brechen sie weiter ab.
- **Entscheidung:** Website-Schlüssel und Turnstile-Geheimnis werden nicht abgefragt: sie gehören in die Verwaltung
  (Einträge vom 6.12. und 11.12.); die Datei-Optionen bleiben für Läufe ohne Dialog.
- **Grund:** Die Zusammenfassung stand bisher nur als Text hinter dem Dialog „Anlegen?“, ein Tippfehler hieß: von vorn.
- **Nachbesserung zur Abnahme (14.12.):** Schlägt die Datenbankprüfung fehl, erklärt der Dialog die Ursache und führt
  zurück zur Übersicht („Ändern“), danach wird ohne neue Rückfrage geprüft; die Prüfung steht dafür direkt hinter der
  Übersicht. Die Felder heißen wie im Formular-Backend (DB-Host, DB-Port, DB-Benutzer). „Trockenlauf“ in der Übersicht
  ruft dasselbe Skript mit `--dry-run --no-deploy`: angezeigt wird, was angelegt wird, nicht der Trockenlauf von
  `update.sh` (er beschreibt ein vorhandenes System). Der Zeilenmodus bleibt wie bisher.

## 2026-12-14 – Auditberichte im öffentlichen Repo nur mit Stand (Karte 8A8DE0F1)

- **Entscheidung:** Der Auditbericht vom 03.12. kommt mit einem Nachtrag auf `main`, der F1 bis F6 als behoben nennt
  und die Tests als Beleg angibt. Ein Bericht mit offenen, bestätigten Lücken kommt nicht ins Repo.
- **Grund:** Das Repo ist öffentlich; ohne Stand liest sich der alte Bericht wie eine Liste offener Lücken.

## 2026-12-14 – Swarm: bevorzugter Node mit eigenem Dienst und eigenem Port, Rückfall als Ersatz (Karte 538EB068, Nachbesserung)

Löst die Lösung mit Vorliebe und Wächter aus PR 55 ab (der Eintrag zum Teil „Vorliebe, Wächter“ steht weiter unten als
überholt). Vorbild ist Todolino (`deploy/swarm/placement.sh`, `stack.pinned.yaml`).

- **Entscheidung (Lino, Kartenkommentar 14.12., 11:20 UTC):** Der eigene Port für den bevorzugten Node bleibt. Mit
  `NEWSLETTER_BEVORZUGTER_NODE` gibt es zwei Dienste: `app-bevorzugt` fest auf diesem Node (`node.hostname ==`) mit eigenem
  Port `NEWSLETTER_BEVORZUGT_PORT` (Standard 38091) und `app` auf den übrigen Nodes (`node.hostname !=`) als Ersatz auf dem
  allgemeinen Port `NEWSLETTER_SWARM_PORT` (Standard 38090). Die Zahl der Instanzen ist je Dienst einstellbar
  (`NEWSLETTER_BEVORZUGT_REPLICAS` und `NEWSLETTER_REPLICAS`, je 1 bis 10, Standard 1). Ohne Node ändert sich nichts: ein
  Dienst `app`, der Swarm verteilt frei.
- **Entscheidung:** Der Proxy ruft den bevorzugten Port zuerst und den allgemeinen nur als Ersatz (`backup` im nginx-`upstream`,
  `deploy/proxy/nginx.conf.example`); fällt der Node aus, antwortet der Ersatz ohne Eingriff, kehrt er zurück, nimmt der Proxy
  den bevorzugten Port wieder von selbst. Der Ersatz läuft dauerhaft, es gibt keinen Wächter und keinen Docker-Socket im Stack.
- **Entscheidung (Lino, Kartenkommentar 14.12., 11:20 UTC):** Kein gemeinsamer Zähler der Anmeldesperre in der Datenbank:
  Der Proxy hat selbst ein Ratelimit für die Anmeldung. Beim Wechsel auf den Ersatz beginnen die Zähler der Anmeldesperre
  neu (Drosselung, Sperre nach Fehlversuchen, Mails je Stunde der Anmeldeseite, Doppelklick-Schutz liegen je Instanz im
  Speicher). Das Ratelimit am Proxy bleibt davon unberührt. Mehr liegt nicht je Replik im Speicher: die Mail-Vorschau
  liegt seit PR 55 in der Tabelle `vorschauen` (Migration 0024).
- **Entscheidung:** `update.sh` prüft vor jedem Ausrollen, dass der Node im Swarm existiert, dass beide Ports verschieden
  sind und dass es einen weiteren Node für den Ersatz gibt, und meldet „fertig“ erst, wenn beide Dienste bereit sind. Fällt
  der Eintrag weg, rollt es erst ohne `--prune` aus (der Ersatz übernimmt) und entfernt danach `app-bevorzugt`; die Ausgabe
  nennt den Port, den der Proxy dann nicht mehr braucht. Reste der Wächter-Lösung (Dienst `node-waechter`, Kennzeichen
  `<STACK>.bevorzugt`) räumt der nächste Lauf einmal ab.
- **Entscheidung:** `setup.sh` und `settings.sh` bieten die vorhandenen Nodes zur Auswahl an (mit dem Hinweis zum Proxy);
  `admin.sh` legt den Verwalter von jedem Manager aus an, auch wenn die App auf einem anderen Node läuft (Einmal-Dienst mit
  Abbild, Umgebung und Secrets der App); `healthcheck.sh` prüft beide Ports und sagt, wenn der Ersatz arbeitet.
- **Abstimmung mit Karte 582D19AF (settings.sh deckt jede Option von setup.sh ab):** Die vier neuen Werte
  (`NEWSLETTER_BEVORZUGTER_NODE`, `…_REPLICAS`, `…_PORT`, `NEWSLETTER_REPLICAS`) stehen in `setup.sh` und `settings.sh` und
  widersprechen der Karte nicht. Der Konflikt (gleiche Dateien, Reihenfolge, Smoke-Schritt 8 als zweiter Lauf) ist an der
  Karte 582D19AF als Kommentar dargestellt, mit dem Vorschlag, diese Änderung zuerst zu mergen; das Brain entscheidet.
- **Verworfen:** Vorliebe über `placement.preferences` mit Wächter-Dienst (`docker:29-cli`, Docker-Socket eines Managers, volle
  Rechte über den Swarm, `service update --force`, Kennzeichen am Node): Die Abnahme der Karte verlangte den eigenen Port,
  und mit zwei Diensten ist der Wächter überflüssig (PR 55 lieferte ihn, gemergt 14.12.). Ebenfalls verworfen: feste Bindung
  mit Umschalten durch ein Skript (ein toter Wächter verhinderte den Rückfall), Cronjob auf dem Host (Handgriff am Server),
  gemeinsamer Sperrzähler in der Datenbank (der Proxy bremst bereits).

## 2026-12-14 – Laden mit Platzhaltern in Form des Inhalts (Karte 23B1B90B)

- **Entscheidung:** Eine Komponente (`Laden.svelte`) mit den Formen `liste`, `tabelle`, `formular`, `kacheln`,
  `vorschau` auf dem `Skeleton`-Baustein von shadcn-svelte. Sichtbar erst nach 200 ms, bei „Bewegung reduzieren“
  ohne Animation; der Text „Wird geladen …“ bleibt nur für Vorlesegeräte.
- **Grund:** Lino 14.12.: kein bloßer Ladetext. Wenige Formen an einer Stelle statt eines Nachbaus je Seite.
- **Entscheidung:** Bis die Sitzung da ist, zeigt die Verwaltung nur den Platzhalter, noch ohne Navigation und
  Überschrift. Grund: Vorher steht nicht fest, ob jemand angemeldet ist und welche Bereiche die Person sehen darf.
- **Offen:** Die öffentlichen Anmeldeseiten (`App.svelte`, „Einen Moment bitte …“) blieben auf Anweisung unberührt.
- **Entscheidung (Nachbesserung, Lino 14.12., Review 36DCB3B6):** Der Platzhalter fliegt in 0,3 s dezent ein
  (8 px von unten, `platz-ein`); die Balken pulsieren leise (2,4 s, `platz-puls`) und gegeneinander versetzt, damit
  nicht alles im Gleichtakt flackert. Das Pulsieren wechselt die Füllung zwischen 7 und 17 Prozent der Textfarbe, nicht
  die Deckkraft: Über die Deckkraft (1 auf 0,6) waren es auf hellem Grund nur etwa 10 von 255 Stufen, in den Bewegtbildern
  kaum zu sehen (Abnahme f-01362b63); so sind es etwa 24. Beides steht in `verwaltung.css`, die Regel für „Bewegung
  reduzieren“ schaltet beides ab. Der Test prüft Namen, Dauer, Weg und die Spanne der Füllung (6 bis 14 Prozentpunkte),
  damit „dezent“ weder unsichtbar noch unruhig wird.
- **Grund:** Wunsch nach lebendigeren Platzhaltern ohne Unruhe; ein eigener Name statt `animate-pulse` von Tailwind
  (Deckkraft bis 0,5, alle Balken im Gleichtakt).
- **Entscheidung (ersetzt die frühere „kein Übergang“-Regel, Lino 14.12., Review 83BDF3A9: „Wenn die Inhalte kommen
  springt es finde ich zu doll“):** Die Platzhalter sind in der gemessenen Größe des echten Inhalts gebaut: Jede Zeile
  hat die Höhe der echten Textzeile (Hilfsbaustein `zeile`), Tabellenzeilen und Karten die echte Höhe, die Kopfzeile
  der Mail-Vorschau reserviert den Platz der Umschalter Handy/Rechner, die Unterzeile der Einstellungen ist fest (der
  Kundenname steht als Zeile „Kunde“ in der ersten Karte statt in der Unterzeile). Der Inhalt blendet in 0,2 s von 30
  auf 100 Prozent Deckkraft ein (`inhalt-ein`, nur Deckkraft, keine Bewegung, bei „Bewegung reduzieren“ aus).
  Der Platzhalter verschwindet dabei sofort, die Überblendung betrifft nur den Inhalt.
- **Grund:** Der Sprung kam vom Layout (8 statt 25 Tabellenzeilen, 1 statt 2 Spalten, Umbrüche am Handy), nicht von
  der Animation; deshalb zuerst die Maße, das Einblenden mildert nur den harten Wechsel.
- **Entscheidung (Nachforderung der Abnahme f-c4b59d57, ersetzt die Zeilenzahlen):** Wo Texte je nach Breite und Schrift
  umbrechen (Übersicht, Einstellungen, Personen), besteht der Platzhalter aus demselben Aufbau wie der Inhalt: ein
  gemeinsamer Svelte-Baustein (`{#snippet}`) wird einmal mit den geladenen Daten und einmal mit Beispielwerten
  gerendert. Die festen Beschriftungen stehen schon da, die Werte erscheinen als pulsierende Balken (`.laden-wert`,
  Text durchsichtig), Knöpfe als graue Flächen; der Platzhalter ist `inert` und `aria-hidden`. Der Umbruch folgt so
  jeder Breite und Schrift von selbst, auch in der CI. Die Beispielwerte sind die einer frischen Einrichtung (nur Name
  als Absender, Bericht aus, Website nicht angebunden), bei Personen ist die erste Karte die eigene (mit „Du“ und
  gesperrtem Sperren-Knopf). Die Empfängerliste hat 20 Platzhalterzeilen statt 10 (die echte Seite hat 50 und reicht über
  jedes Fenster). Die Karte „Letzter Versand“ ist mit und ohne Versand gleich hoch.
- **Entscheidung (Nachforderung der Abnahme f-c4b59d57, Nachprüfung 1):** Warnungen der Übersicht stehen unter dem Inhalt
  statt darüber. Sie sind im laufenden Betrieb der Normalfall (schon ein unzustellbarer Empfänger löst eine aus), und ob
  eine kommt, weiß der Platzhalter vorher nicht; oben eingefügt schoben sie alles um 66 bis 86 px. Unten verschieben sie
  nichts, was schon da ist (gemessen 0 px mit einer und mit zwei Warnungen). Nachteil: Am Handy liegen sie unter dem
  Bildschirmrand; die Zahl der unzustellbaren Empfänger zeigt weiterhin die Kachel oben.
- **Entscheidung (dieselbe Nachforderung):** In den Einstellungen steht die Beschriftung über dem Wert, und Name, Absender
  und Adresse der Anmeldeseite stehen in einer Zeile (abgeschnitten, vollständig im Tooltip). Wie lang sie sind, weiß der
  Platzhalter nicht; mit Umbruch hing die Höhe der Karte davon ab (40 px am Rechner, 20 px am Handy). Das Gitter der Karten
  hat eine Spalte mit Mindestbreite 0, sonst macht die längste Adresse die Karte breiter als den Bildschirm. Die Zeile
  „Bericht per E-Mail“ nennt nur „aus“ oder die Zahl der Adressen; der Hinweis auf „Versände“ steht immer darunter. Die
  Karten der Personen werden nicht mehr auf Reihenhöhe gestreckt, damit die eigene Karte mit einer einzigen Person gleich
  hoch ist wie im Platzhalter.
- **Entscheidung:** Der Test misst jede Hauptansicht bei 390, 768, 1024, 1100, 1280, 1440 und 1920 px mit den Daten, wie
  der Server sie liefert (nicht an den Platzhalter angepasst), und mit abweichenden: Einstellungen mit sehr kurzen und
  sehr langen Werten, Übersicht ohne Versand, mit einer und mit zwei Warnungen, Personen mit einer und mit mehreren
  Personen. Gemessen werden auch die Zeilen innerhalb der Karten. Erlaubt sind höchstens 6 px Unterschied zwischen
  Platzhalter und Inhalt, überall gleich, auch in der CI. Gemessen sind es höchstens 0,6 px.
- **Grenze (bekannt):** Die Höhe der Gruppenkarten hängt von Rechten und Newslettern ab und ist nur geschätzt. Die Karte
  „Anmeldeseite ändern“ (nur mit dem Recht) hat keinen Platzhalter; sie liegt ganz unten und verschiebt nichts.
- **Entscheidung:** Personen und Gruppen zeigen den Platzhalter in zwei Spalten wie die echte Kartenliste (Benutzer ab 768 px,
  Gruppen ab 1024 px).

## 2026-12-14 – Swarm: bevorzugter Node mit Rückfall, Repliken einstellbar (Karte 538EB068; Teil „Vorliebe, Wächter“ überholt)

> **Überholt:** Vorliebe und Wächter gelten nicht mehr, siehe den Eintrag davor. Gültig bleiben `NEWSLETTER_REPLICAS`, der Verzicht auf einen gemeinsamen Sperrzähler und die Mail-Vorschau in der Datenbank.

- **Entscheidung (Lino, 14.12.):** `NEWSLETTER_REPLICAS` (Standard 1) und `NEWSLETTER_BEVORZUGTER_NODE`. Löst „eine
  Replik fest“ vom 4.12. und 12.12. ab; die übrigen Stellschrauben bleiben fest.
- **Entscheidung:** Vorliebe über `placement.preferences` (Kennzeichen `<STACK>.bevorzugt`, nur `stack.node.yaml`), nie
  über eine Bindung (`constraints`): Der Rückfall braucht so weder Skript noch Wächter.
- **Entscheidung:** Ein Wächter-Dienst (`docker:29-cli`, Manager, Docker-Socket) verteilt mit `service update --force` neu,
  wenn der Node bereit ist und keine Replik hat. Er läuft nur bei eingetragenem Node.
- **Grund:** Swarm holt nach der Rückkehr eines Nodes nichts von selbst zurück und verteilt eine einzelne Replik beim
  Ausrollen zufällig. Weil bei `start-first` die alte Aufgabe noch zählt, landet die neue beim erzwungenen Ausrollen auf
  dem leeren Node. Verworfen: feste Bindung mit Umschalten (ein toter Wächter verhinderte den Rückfall), Cronjob auf dem
  Host (Handgriff am Server).
- **Entscheidung:** Kein gemeinsamer Sperrzähler in der Datenbank. Drosselung, Sperre, Mails je Stunde der Anmeldeseite und
  Doppelklick-Schutz zählen je Replik; die Grenze für alle setzt der Proxy (`deploy/proxy/nginx.conf.example`).
- **Entscheidung:** Die Mail-Vorschau liegt in der Tabelle `vorschauen` statt im Speicher (60 Minuten, 12 je Person; die
  Gesamtgrenze von 2000 entfällt). Ändert den Teil „im Speicher“ des Vorschau-Eintrags.
- **Grund:** Der Rahmen holt das Dokument bei mehreren Repliken sonst oft bei der falschen (404).

## 2026-12-14 – Entwürfe und Versände getrennt, Vorschau neben dem Text (Karten 62A33B41, B272715C)

- **Entscheidung:** Zwei Bereiche statt einer Liste. „Entwürfe“ (`/drafts`) zeigt alles vor der Freigabe und ist der
  einzige Ort mit „Neuer Entwurf“. „Versände“ (`/campaigns`) zeigt nur Freigegebenes (läuft, angehalten, fertig), neueste
  zuerst, mit Betreff, Zeitpunkt, Zustand, Empfängern, zugestellt und gescheitert; ein Klick öffnet den Bericht.
  Begriffe: **Entwurf** = vor der Freigabe, **Versand** = ab der Freigabe.
- **Entscheidung:** Neue Frontend-Pfade englisch (passend zur geplanten Umstellung der übrigen Pfade). Der alte Pfad
  `/versaende[/<id>]` bleibt als Weiterleitung (Entwurf → `/drafts/<id>`, sonst `/campaigns/<id>`). Ein Entwurf unter
  `/campaigns/<id>` und ein Freigegebener unter `/drafts/<id>` leiten zum richtigen Bereich um. Die API-Pfade
  (`/verwaltung/api/versaende`) bleiben unverändert.
- **Entscheidung:** Nach der Freigabe landet die Person unter Versände (Bericht des Versands) mit einer einmaligen
  Rückmeldung. Rechte wie bisher: beide Bereiche `versand.lesen`, Bearbeiten `versand.bearbeiten`, Freigeben und
  Anhalten `versand.freigeben`.
- **Entscheidung:** Ab 1280 px steht die Vorschau rechts neben dem Text und bleibt beim Scrollen im Bild (`sticky`).
  Darunter (Handy, schmale Fenster) wechselt ein Umschalter oben zwischen „Schreiben“ bzw. „Bericht“ und „Vorschau“;
  das gilt auch beim neuen Entwurf und beim Ansehen eines fertigen Versands. Beide Teile bleiben eingehängt, nichts geht
  beim Umschalten verloren.
- **Grund:** Auf der Handyseite lag die Vorschau weit unten und war kaum zu finden; Entwurf und Versand in einer Liste
  vermischten Schreiben und Beobachten.
- **Nachtrag (Abnahme f-eb74a40a):** Nach der Freigabe ersetzt die Weiterleitung zum Versand den Verlaufseintrag des Entwurfs
  (`replace` statt `push`): Ein Schritt zurück führt zur Liste, nicht auf einen Entwurf, der sofort wieder zum Versand
  weiterleitet. Die Vorschau ist bei 1280×800 so hoch, dass sie neben dem Text komplett im Bild steht (Rahmen der Mail
  `100vh − 25rem`, mindestens 20rem), ohne eigenes Scrollen. Die Überschrift im Bericht nennt den Abschluss „beendet“
  statt zum zweiten Mal „fertig“.

## 2026-12-14 – Icon: vier Entwürfe, Einbau erst nach Linos Wahl (Karte 385C011C)

- **Entscheidung:** Unter `docs/bilder/icon-entwuerfe/` liegen vier Motive (Umschlag mit Punkt, Megafon, Ausgabe,
  Buchstabe N) als SVG und Ansichten. Im Programm ist nichts eingebaut.
- **Grund:** Auftrag: erst wählt Lino. Ein Papierflieger wurde verworfen, weil er Weiß auf Blau wie das Zeichen
  eines Messengers aussieht (keine fremden Marken).

## 2026-12-14 – Icon: Nachbau nach Linos Vorlage (Karte 385C011C)

- **Entscheidung:** Linos Vorlage (offener orangefarbener Umschlag mit Brief, Tempo-Streifen) ist als saubere SVG
  nachgebaut: `docs/bilder/icon-nachbau/icon-gross.svg` (gleicher Bildausschnitt wie die Vorlage, Farben an 55 Stellen
  gegen die Vorlage gemessen, mittlere Abweichung 7 von 255), `icon-gross-eng.svg` (enger Ausschnitt für den Tab),
  `icon-kachel.svg` (mit Rand für eine App-Kachel) und `icon-16.svg` (vereinfacht für 16 px: offener Umschlag mit
  V-Öffnung und Brief, flache Farben, zwei Streifen neben dem Umschlag). Empfehlung für den Tab: 16-px-Fassung bei
  16 px, große Fassung ab 32 px und auf dem Handy. Die vier früheren Entwürfe bleiben als Verlauf liegen; ein neuer Ideenfächer
  entsteht nicht. Im Programm ist weiterhin nichts eingebaut, das folgt erst nach Linos Ja.
- **Grund:** Auftrag nach Linos Entscheidung (HITL 14.12.). Das Vorlagen-PNG liegt bewusst nicht im Repo (Herkunft
  unbekannt); es hängt nur an der Karte. Bei 16 px verschwimmen Verläufe und Tempo-Streifen, darum eine eigene
  vereinfachte Fassung.
- **Nachtrag (Lino 14.12. 18:52, Änderungswunsch zum Review):** (1) Das Handy-Symbol bekommt eine eigene Hintergrundfläche mit Rand
  ringsum (Symbol etwa 68 % der Breite): `icon-kachel.svg` (hell) und `icon-kachel-dunkel.svg` sind jetzt volle Quadrate mit
  Hintergrund, die Ecken rundet das Betriebssystem. (2) Als Apple-Fassung liegt `icon-composer/Newsletter.icon` (Icon Composer,
  vier SVG-Ebenen: Umschlag hinten, Brief, Umschlag vorn, Tempo-Streifen; Hintergrundverlauf hell/dunkel; Schatten vom
  Werkzeug statt ins Bild gebacken). Geprüft mit `ictool` (Standard, Dunkel, Eingefärbt, Klar; Vorschauen `vorschau-*.png`) und
  `actool` (übersetzt ohne Warnung). Ebenen ohne Filter, damit Icon Composer sie sauber liest. Eingebaut ist nichts.

## 2026-12-14 – Icon eingebaut (Karte 385C011C, Auftrag f-94335c87)

- **Entscheidung (Lino, 14.12. 19:00, Review 2D115D45 angenommen):** Das Icon ist eingebaut: Tab 16 px mit der vereinfachten
  Fassung (`frontend/icon/klein-16.svg`), ab 32 px die große (`gross.svg`), Handy-Symbol als Kachel mit Rand
  (`kachel.svg`, 180 px), Manifest mit 192/512 px und einem „maskable“-Bild, dazu `favicon.ico` (16 und 32 px). Die
  SVG-Quellen und das Icon-Composer-Paket (`Newsletter.icon`) liegen jetzt unter `frontend/icon/` (vorher
  `docs/bilder/icon-nachbau/`, dort bleiben die Ansichten). `make icons` erzeugt die Bilder nach `frontend/public/icon/`
  (eingecheckt, damit der Bau ohne Browser auskommt).
- **Entscheidung:** Alles liegt unter `/verwaltung/icon/…`, nicht an der Wurzel (`/favicon.ico`, `/manifest.webmanifest`).
  Eingebunden ist es nur in der Verwaltung (Tab, Anmeldeseite, Kopfzeile) und auf den Anmeldeseiten des Assistenten
  (`src/oauth.rs`). Die Seiten für Leserinnen und Leser (`/anmelden`, `/k/<Kennung>/…`) zeigen es nicht.
- **Grund:** Diese Seiten gehören dem Kunden (Kundenlogo, Karte 326E3BDA); ein Icon an der Wurzel würde ihm auch ohne
  `link`-Element im Tab erscheinen, weil Browser `/favicon.ico` von selbst abrufen. Das Manifest startet bei
  `/verwaltung/` (Handy-Verknüpfung der Verwaltung). Die Inhaltsrichtlinie bekommt `manifest-src 'self'`; ohne
  sie blockiert der Browser das Manifest. Ein Dunkel-Bild für die Handy-Kachel gibt es nicht: Web-Verknüpfungen kennen keine
  dunkle Fassung, nur App-Symbole (dafür steht `Newsletter.icon`, bereit für eine spätere App).
- **Nachtrag (Abnahme f-94335c87):** Das „maskable“-Bild ist eine eigene Fassung (`frontend/icon/kachel-maskable.svg`, Motiv auf
  90 %), nicht mehr dieselbe Datei wie das normale 512-px-Icon. Grund: Das Motiv reichte 41,1 % der Bildkante vom Mittelpunkt, die
  Sicherzone für Formmasken (Kreis) liegt bei 40 %; jetzt etwa 37 %. Der Test `maskable_icon_liegt_in_der_sicherzone` misst das.

## 2026-12-14 – Anmeldung auch mit Passwort, zweite Stufe freiwillig, neue Geräte per Mail-Code (Karte CE6D8F74)

Ersetzt „Anmeldung nur per Passkey“ (4.12.) und „kein Passwort, kein Authenticator-Code“ (Login-Punkt 1 vom 10.12.).

- **Entscheidung (Lino, 14.12.):** Passwort neben dem Passkey, 2FA freiwillig. **Grund:** Praxismitarbeiter kommen
  mit Passkeys noch nicht zurecht und sollen nicht an 2FA hängen bleiben.
- **Vertraute Geräte statt vertrauter IP-Adressen.** Praxisanschlüsse wechseln ihre Adresse oft, und jeder im
  Praxis-WLAN gälte als vertraut. Ein gemerktes Gerät ist ein Zufallswert im Cookie (in der Datenbank nur der
  Hash), 90 Tage fest, unter „Mein Konto“ entfernbar.
- **Zweite Stufe wird bei jeder Passwort-Anmeldung gefragt,** auch auf bekannten Geräten; dort bleibt nur die
  Hinweis-Mail aus. Die Hinweis-Mail gibt es nur bei Passwort-Anmeldungen, nicht beim Passkey.
- **Rechte über alle Kunden:** Passwort nur zusammen mit der zweiten Stufe, sonst Passkey.
- **Ein Link per Mail ersetzt die zweite Stufe nicht;** ist sie aktiv, verlangt auch der Link ihren Code. Ein neues
  Passwort über den Link beendet Sitzungen und Assistenten-Anmeldungen und vergisst alle Geräte.
- **Sperre:** Fehlversuche beim Passwort zählen je eingegebener Adresse (auch ohne Konto, damit nichts verrät, ob
  es eines gibt) und je Absender-Adresse; Die Zählung je eingegebener Adresse trifft Passkey und Link
  nicht; die Sperre der Absender-Adresse (gemeinsamer Internetanschluss) trifft auch den Passkey und beim Link mit
  zweiter Stufe die Prüfung des App-Codes. Codes zählen auf das Konto.
- **Häufige Passwörter:** kleine lokale Wortliste samt Namen und Kundennamen, kein externer Dienst.
- **Geheimnis der Authenticator-App** liegt verschlüsselt (`NEWSLETTER_ENCRYPTION_KEY`), Wiederherstellungscodes
  nur als Hash. Der Code per Mail wird sofort verschickt, nicht über die Warteschlange: Nur so kann die Seite sagen,
  dass der Mailserver gestört ist.
- **Notweg ohne Mailserver:** `newsletter benutzer link` und `zweistufig-aus` am Server.
- **Nachtrag Security-Review:** Laufende Prüfungen zählen für die Sperre mit (gleichzeitige Anfragen kämen sonst
  vorbei). Wer beim Sperren der letzten Betreiberperson deren Rechte erbt und nur ein Passwort ohne zweite Stufe
  hat, wird abgemeldet. Ein neues Passwort oder ein neuer Passkey per Link verwirft vorgemerkte Adresswechsel und
  ältere Links; beide trennen verbundene Assistenten. Ein Passwort bleibt beim neuen Passkey bestehen.


## 2026-12-15 – Codeeingabe im Design der Fleet-Anmeldung (Karte CE6D8F74, Rückgabe von Lino)

Lino: „Codeeingabe passt nicht. Da soll das Design von Fleet.“ Vorlage: `templates/ui/login.html` und `static/ui/auth.css|js` in thermoctl-fleet.

- **Entscheidung:** Jede Codeeingabe der Anmeldung (Code aus der E-Mail bei neuem Gerät, Code aus der App beim Anmelden, beim
  Einschalten der zweiten Stufe, bei der erneuten Bestätigung und beim neuen Passwort per Link, dazu die Assistenten-Anmeldeseite)
  ist ein echtes Eingabefeld unter sechs Kästchen (`Codefeld.svelte`, auf der Assistentenseite `/oauth/code.js`). Auf den
  Anmeldeseiten steht darüber die Schrittanzeige „✓ Anmelden – 2 Bestätigen“, daneben das Symbol und der Rückweg mit Pfeil.
- **Selbstprüfung nur beim App-Code** (Anmeldung, Assistentenseite): Nach der sechsten Ziffer geht er von selbst ab, ein Knopf
  bleibt als Ausweg. Der **Mail-Code** wird nicht von selbst geprüft; „Dieses Gerät 90 Tage merken“ steht unter dem Code und der
  Knopf schickt ab. Grund: Wer zuerst den Code eintippte, war sonst schon angemeldet, ohne den Haken zu sehen. Auch beim Einschalten
  der zweiten Stufe und im Formular „Neues Passwort“ gibt es keine Selbstprüfung, weil dort der Knopf eine zweite Handlung auslöst.
- **Knopf und Rückweg wie Fleet:** Primärknopf mit Text links und Pfeil rechts, Rückweg linksbündig ohne Unterstreichung (Anmeldeseite;
  die Assistentenseite behält ihre Kartenknöpfe).
- **Wiederherstellungscodes** (Buchstaben und Ziffern) haben ein eigenes Feld hinter „Wiederherstellungscode verwenden“; die
  Kästchen nehmen nur Ziffern. So bleibt der Weg ohne App erhalten, ohne die Kästchen zu verbiegen.
- **Überschriften bleiben** („Neues Gerät bestätigen“, „Code aus der App“) statt Fleets „Noch ein sicherer Schritt.“: Sie sagen,
  was gefragt wird. Fleet-Farben (Grün) werden nicht übernommen; Akzent ist die Farbe des Kunden, hell und dunkel.
- **Kein zweiter Weg:** Das alte einzeilige Feld (`Input` mit `tracking-widest`) ist überall ersetzt, nicht daneben geblieben.

## 2026-12-14 – Icon oben links überall (Nacharbeit zu Karte 385C011C)

- **Entscheidung:** Die Seitenleiste zeigt oben links das Newsletter-Icon (`/verwaltung/icon/kachel.svg`) statt der
  Buchstaben-Kachel; der Kundenname daneben bleibt. In der Kopfleiste steht das Icon auch auf dem Handy (vorher erst ab
  `sm`).
- **Grund:** Beim Anschauen der Handy-Verknüpfung fehlte das Icon oben links; die Buchstaben-Kachel passte nicht zum Icon im
  Tab und auf dem Startbildschirm. Eine helle Fassung genügt: Die Kachel hat einen eigenen Rand und steht auf hellem wie
  dunklem Grund.

## 2026-12-15 – Abgemeldet bleibt abgemeldet bis zur neuen Bestätigung (Karte A15787B6)

- **Entscheidung:** Eine Neuanmeldung ändert Status und Abmelde-Zeitpunkt nicht; erst der Klick auf den
  Bestätigungs-Link meldet wieder an. Sperrzeitraum je Adresse ist die bestehende Grenze (`notify_gap`: 15 Minuten,
  höchstens 5 Mails in 24 Stunden); innerhalb davon geht keine weitere Bestätigungs-Mail raus. So seit Audit F2/F3
  (3.12.), jetzt zusammen per E2E `sec_abgemeldet_bleibt_bis_zur_bestaetigung` abgesichert.
- **Grund:** Wer nur die Adresse kennt, darf weder eine Abmeldung aufheben noch das Postfach fluten.

## 2026-12-15 – Doppelklick: auch die nachträglich gelesene zweite Anfrage ist kein Fehler (Karte C7D02F07)

- **Entscheidung:** Ändert eine bestätigte Aktion selbst die Lage, die über „Mail oder keine“ entscheidet (Einladen,
  nie bestätigte Empfänger-Adresse ersetzen), prüft der Zweig ohne Mail zuerst den Klick der letzten drei Sekunden
  (`Klicks::doppelt`) und antwortet „schon gesendet“.
- **Grund:** Kam die zweite Anfrage erst nach dem Speichern der ersten an, meldete sie „hat schon einen Zugang“ bzw.
  „ist schon die Adresse“, obwohl alles geklappt hatte. Der E2E-Lauf traf das einmal; die Tests schicken die zweite
  Anfrage jetzt zusätzlich nacheinander.
- **Frist ab Ende statt ab Klick:** Eine laufende Aktion bleibt gesperrt, die drei Sekunden zählen ab ihrem Ende.
  Grund: Dauerte sie länger (langsamer Mailserver, im E2E-Lauf 3,4 s Datenbank), ging die Test-Mail zweimal raus.

## 2026-12-16 – Kundentrennung: Tests mit Gegenprobe statt leerer Prüfungen (Karte 123A58D4)

- **Entscheidung:** Jede Prüfung „kommt beim anderen Kunden nicht an“ steht neben einem Positivfall mit
  bestätigtem Kontakt bzw. Rückmeldungsadresse des anderen Kunden (E2E `z_zwei_kunden…`, `mandanten.rs`). Zu jedem
  neuen Fall wurde die Trennung im Code kurz entfernt und der Test rot gesehen; nur Tests geändert.
- **Grund:** Der E2E-Test bestätigte `patient` nie, die Rückmeldungsadresse des ersten Kunden war nie gesetzt: beide
  Prüfungen wären auch bei kaputter Trennung grün geblieben.

## 2026-12-16 – Absendername ohne Adresse, Seitenleiste nennt den Kunden (Karte 046F640A)

Lino: „Warum steht da oben die Mail Adresse?“

- **Eine Prüfung** (`mailserver.rs`) für Speichern, einmalige Übernahme und Hinweise: `<`, `>` oder eine
  E-Mail-Adresse (Wort der Form `a@b.de`) im Absendernamen wird abgelehnt. „Praxis @ Muster“ bleibt erlaubt.
  Grund: Postfächer zeigen sonst „Name <Adresse>“ vor der Adresse, das wirkt wie eine Fälschung.
- **Bestand wird nicht geändert,** nur benannt (Karte in „Mailserver“, Warnung auf der Übersicht).
- **Übernahme mit so einem Namen:** Das Programm startet beim ersten Mal nicht und nennt die Variable, wie bei anderen
  ungültigen Werten. Bestehende Installationen (Übernahme erledigt) sind davon nicht betroffen.
- **Kopf der Seitenleiste:** Name des aktiven Kunden. Der erste heißt ab Werk „Standard“; ist er der einzige und nicht
  umbenannt, steht nur „Newsletter“. `absender` in der Sitzungs-Antwort ist damit entfallen.

## 2026-12-16 – Deploy-Sperre: update.sh und settings.sh nie gleichzeitig (Karte 75B24F4F)

- **Entscheidung:** `deploy/swarm/lock.sh` (Vorbild Todolino, `scripts/swarm-deploy.sh`) nimmt die Swarm-Config
  `<STACK>_deployment-lock`; `docker config create` ist atomar und gilt auf allen Managern. Der Halter (Skript, Benutzer,
  Rechner, PID, Zeit) steht als Label `holder` an der Config und kommt in die Meldung des zweiten Laufs.
  `update.sh` hält die Sperre den ganzen Lauf (außer `--dry-run`), `settings.sh` nur beim Schreiben der `.env`
  (liest sie unter der Sperre neu, damit ein inzwischen gesetzter Tag nicht überschrieben wird). Das Ausrollen aus
  dem Menü ruft `update.sh --redeploy`, das die Sperre selbst nimmt: kein Leerlauf und kein Selbstblockieren.
- **Grund:** Beide Skripte schreiben die `.env`; ein Update während einer Einstellungsänderung konnte Tag oder Werte verlieren.
- **Bleibt liegen:** Nach hartem Abbruch (kill -9, Rechner aus) nennt die Meldung `docker config rm <STACK>_deployment-lock`;
  bewusst keine automatische Freigabe (wie Todolino). Ohne Swarm-Manager (Compose, Entwicklung) gibt es keine Sperre.

## 2026-12-16 – Geschärfte Tests: Rechte-Matrix, Quelltextregel, Deploy-Abgleich (Karte D54C007B)

- **Entscheidung:** Ein `// nl-frei:` zählt nur mit benannter Prüfung: eine der Prüffunktionen, ein Recht in
  Backticks oder der Anfang „Systemlauf“ bzw. „Öffentlicher Weg“. Die Regel liest alle Dateien unter `src/` ohne
  Testmodule (auch den Code dahinter).
- **Entscheidung:** Jede Route in `verwaltung.rs` steht im Test mit ihrem Recht und dem genauen Erfolgsstatus; eine
  nicht eingeordnete Route lässt ihn scheitern.
- **Entscheidung:** Der Deploy-Abgleich zählt als „durchgereicht“ nur die Umgebung des Programm-Dienstes (samt der
  Zusätze, die `update.sh` einbindet), Kommentare zählen nirgends, er prüft auch die Gegenrichtung, und jede Ausnahme
  steht mit Grund da; eine unnötig gewordene Ausnahme ist ein Fehler.
- **Grund:** Vorher blieben eingebaute Fehler grün (falsches Recht beim Testversand und im Assistenten,
  auskommentierte Variable in Compose, Variable beim falschen Dienst, Code hinter einem Testmodul).

## 2026-12-16 – Deploy-Sperre nachgebessert: eine Dateiliste, Abbruch ohne Docker (Karte 75B24F4F, Abnahme f-a9172650)

- **Dateisatz des Branches `deploy`** steht nur noch in `deploy/branch/export.sh`; Workflow, `test-deploy-skripte.sh`
  und `bilder-setup.sh` nutzen ihn. Grund: Der Workflow hatte eine eigene Liste ohne `lock.sh`, der Test kopierte
  seine eigene mit: alles grün, auf dem Server startete kein Skript.
- **Docker nicht erreichbar** (`docker version` scheitert; `docker info --format` endet bis CLI 28 auch dann mit 0,
  so fiel es erst im Image-Lauf der CI auf) ist nicht „kein Swarm“: `update.sh` und `settings.sh` brechen
  mit Meldung ab, wie bei Todolino. Ohne Sperre läuft nur noch Compose, ein Rechner ohne `docker`-Befehl oder mit
  Docker ohne Swarm-Manager (Entwicklung). Ändert den vorigen Eintrag in diesem Punkt nur für den Fehlerfall.
- **„Gespeichert“ nur nach wirklichem Schreiben:** gehaltene Sperre, unerreichbarer Docker oder Schreibfehler melden
  „Nicht gespeichert“, die Änderungen bleiben im Menü vorgemerkt, ausgerollt wird nichts.

## 2026-12-16 – Sitzungen löschen an einer Stelle (Karte 02AD964D)

- **Entscheidung:** Jede Sitzung endet über `benutzer::sitzungen_loeschen` (alle einer Person außer höchstens einer,
  eine eigene, die zum Cookie, die abgelaufenen). Ein Quelltext-Test lässt kein zweites `DELETE` unter `src/` zu.
- **Grund:** Zehn Stellen in zwei Dateien mit eigenem SQL.

## 2026-12-16 – `setup.sh` setzt Versandbericht, Prüfadressen und Proxy-Netze nicht mehr (Karte 582D19AF, Abweichung D1)

- **Entscheidung:** `--report-to`, `--test-addresses` und `--trusted-proxies` entfallen in beiden `setup.sh`. Alte Aufrufe
  brechen nicht ab: Die Option wird mit Hinweis auf die Verwaltung ignoriert, nichts landet in `.env`.
- **Grund:** Die Werte gelten nach dem ersten Start nur noch in der Verwaltung (Einträge vom 11.12.), `settings.sh`
  lehnt sie ab. Linos Vorgabe vom 8.12.: was `setup.sh` setzt, muss `settings.sh` ändern können. Löst die dort offene
  Aufräumfassung „Setup-Optionen entfernen“ für diese drei.
- **Bestand:** `config-registry.tsv` und die Stacks reichen die drei Variablen unverändert weiter (Übernahme beim
  Update); eine vorhandene `.env` wird nicht angefasst.
- **Abgleich als Test:** `scripts/test-deploy-skripte.sh` verlangt für jede Option beider `setup.sh`, dass
  `settings.sh --list` die Variable führt, oder eine benannte Ausnahme (Lauf-Schalter, `--tag`, erste Person).
  Ausnahme ohne Abdeckung: `--website-key-file` und `--turnstile-secret-file` (Werte liegen nach der Einrichtung je
  Newsletter in der Verwaltung; nicht Teil dieser Karte).

## 2026-12-16 – Swarm-Smoke: Standardlauf nur mit Pflichtangaben, Sonderwerte in einem zweiten Lauf (Karte 6FCA7229, Abweichung D2)

- **Entscheidung:** `scripts/swarm-smoke.sh` richtet zuerst nur mit `--public-url`, `--db-host` und `--db-password-file`
  ein (dazu `--tag`, weil sonst statt des Abbilds unter Test der veröffentlichte Stand liefe); die erste Person entsteht
  wie von `setup.sh` genannt mit `admin.sh`. Ein zweiter Lauf im selben Skript (Schritt 6b) richtet neu ein, mit
  abweichendem Port, zwei Replikas, Website-Anbindung, Sicherungsbefehl und `--admin-email`.
- **Grund:** Mit gesetzten Sonderwerten wurde der Standardweg nie als Ganzes durchlaufen (Linos Vorgabe vom 8.12.).
  Ein Skript statt zweier: Aufbau, Wegwerf-Swarm und CI-Schritt bleiben einmal vorhanden.

## 2026-12-16 – Testhilfen nur mit Feature `testhilfen` (Karte 5FEFC819)

- **Entscheidung:** `testdb`, `testgeraet`, `test_schluessel` und die Freigabe ohne Code (`approve_campaign`) werden
  nur mit `cfg(test)` oder dem Feature `testhilfen` gebaut. Die Tests schalten es über die eigene dev-dependency ein;
  Abbild und `cargo build` bleiben ohne. `tests/auslieferung.rs` prüft das. Ungenutztes (`valid_email`,
  `subscribed_by_email`) ist gelöscht.
- **Grund:** Das ausgelieferte Programm soll keine Wege enthalten, die nur Tests nutzen. Verschieben nach `tests/`
  ginge nicht, weil auch die Einheitentests in `src/` die Hilfen brauchen.

## 2026-12-16 – Gewählter Kunde nach neuer Anmeldung; „Erneut versuchen“ bei Ladefehlern (Karte 6665C074)

- **Gewählter Kunde:** Nach Anmeldung oder Einrichtung im selben Reiter gilt die gemerkte Wahl weiter, wenn die Person
  zu diesem Kunden gehört; dann holt die Oberfläche Stand und Rechte für ihn neu (`angemeldet` in `api.svelte.ts`,
  einziger Weg für alle Anmeldungen). Abmelden vergisst die Wahl. Grund: Die Antwort auf die Anmeldung nennt immer den
  ersten Kunden; nach einer abgelaufenen Sitzung soll man beim selben Kunden weiterarbeiten.
- **Ladefehler:** Eine Anzeige (`Ladefehler.svelte`) mit „Erneut versuchen“ für alle Seiten; der Knopf lädt nur den
  betroffenen Teil, Filter und Eingaben bleiben. Was es nicht gibt (404), bekommt keinen Knopf. Scheitert nur das
  Nachladen des laufenden Versands oder eine Aktion, bleibt die Seite stehen. Lässt sich die Sitzung nicht abfragen,
  steht dort „Gerade nicht erreichbar“ statt der Anmeldeseite. Kein automatisches Wiederholen (nur beim Versand, der
  ohnehin alle 5 Sekunden nachlädt).

## 2026-12-16 – Rückweg vor die Kundentrennung gesperrt (Karte C7A6E12A)

- **Entscheidung:** `update.sh --rollback` (Compose und Swarm) bricht ab, wenn das Zielabbild Kunden nicht trennt, das
  laufende es tut und die Datenbank mehr als einen Kunden hat oder die Zahl nicht feststellbar ist. Kein Schalter zum
  Übergehen. Setzt „zurück darauf nur, solange es genau einen Kunden gibt“ (Mandanten Stufe 2) technisch durch.
- **Trennt das Abbild?** Steht `mandant_mitglieder` im Programm (`docker create` und `docker cp`). Grund: gilt auch für
  schon veröffentlichte Abbilder; ein neues Label hätte sie alle als „trennt nicht“ gewertet, Tags haben keine Reihenfolge.
- **Kundenzahl:** die Zeile „Vor der Migration: N Kunden“ von `newsletter migrate` mit dem laufenden Abbild (Compose
  `run --rm`, Swarm der vorhandene Migrationsjob). Grund: kein neues Kommando (ältere Abbilder starten bei unbekannten
  Befehlen den Server), kein zweiter Datenbankzugang. Die Update-Probe hält die Zeile gegen das echte Programm fest.
  Nach dem Zurückspielen einer älteren Sicherung bringt diese Abfrage die Datenbank wieder auf das laufende Schema;
  das alte Abbild läuft damit wie beim normalen Rückweg.
- **Mitgliedschaften:** Jedes `migrate` gibt Personen ohne Kunden die Mitgliedschaft beim ersten Kunden. Grund: Die
  Verwaltung entfernt nie die letzte Mitgliedschaft, ohne Zeile ist also nur, wer aus einem Rückweg stammt.
- **Nicht dabei:** Die Sperre ab dem zweiten Newsletter (Eintrag vom 11.12.) gibt es weiterhin nicht.

## 2026-12-16 – Gemeinsamer Rahmen der Bild-Skripte (Karte 87B30BD9)

Entscheidung: Start, Dienste, Aufräumen und Bild-Prüfliste stehen in `scripts/dienste.sh`; Mailpit, Passkey,
Darstellung und Bildschirmfoto in `scripts/browser-hilfen.mjs` (bisher `mail-ja.mjs`, auch von den E2E-Tests
genutzt). `make bilder-icon` und seine Skripte sind entfernt (Karte 385C011C erledigt).
Grund: Eine Stelle statt Kopien je Skript; keine zweite Hilfsdatei.

## 2026-12-16 – Test-Aufbau an einer Stelle (Karte 9E9598C9)

- **Entscheidung:** Den Aufbau der Anwendung für die HTTP-Tests gibt es nur in `tests/gemeinsam/aufbau.rs` (`options`,
  `datenbank`, `rp`, Mails im Speicher); Abweichungen per `Options { feld, ..options(…) }`. Die Turnstile-Attrappe steht
  in `tests/gemeinsam/turnstile.rs` (auch für E2E). Eigenes bleibt nur, was sich wirklich anders verhält (Mandanten:
  merkt sich den Absender, Turnstile besteht immer). `test_eingabe`, `fuer_test` und `mit_aufloeser` gehören zu den
  Testhilfen, `gruppe_rechte_setzen` ist gelöscht (`gruppe_setzen`).
- **Grund:** Jedes neue Feld in `Options` hieß fünf Stellen ändern.

## 2026-12-16 – Links zu Datenschutz und Impressum je Kunde (Karte 92CD8770)

- **Entscheidung:** Zwei optionale Adressen je Kunde (`mandanten.datenschutz_url`, `impressum_url`, Migration
  `0026`), gepflegt unter „Einstellungen“ bei der Anmeldeseite, ausgeliefert über `/api/einstellungen`. Nur ganze
  Adressen mit `https://` oder `http://`. Die Links stehen unter jeder öffentlichen Seite des Kunden (Anmeldung,
  Bestätigung, Abmeldung, Fehlerseiten) und öffnen in einem neuen Tab. Ohne Eintrag steht dort nichts, auch beim
  ersten Kunden gibt es keine Vorgabe aus der Umgebung.
- **Grund:** Die Anmeldeseite sammelt Adressen; das Impressum muss von jeder Seite erreichbar sein. Je Kunde, weil
  Verantwortlicher der Kunde ist, nicht der einzelne Newsletter. Die Mail-Fußzeile bleibt unverändert.

## 2026-12-16 – Anmeldefehler und Cookies an einer Stelle (Karte 6187D96D)

- **Entscheidung:** `Anmeldefehler::antwort` in `src/verwaltung.rs` ist die einzige Zuordnung zu Status und Text,
  für die Verwaltung und die Anmeldeseite des Assistenten. Eine Sperre heißt dort „… bis HH:MM Uhr gesperrt.“
  (deutsche Zeit, auf die volle Minute aufgerundet), auch beim Passkey des Assistenten, der bisher nur „hat nicht
  geklappt“ sagte. Die Oberfläche der Verwaltung baut ihre ausführlichere Meldung (Konto oder Anschluss) weiter
  selbst aus `gesperrt_bis` und `konto`.
- **Entscheidung:** Cookies liest nur `cookie_werte`, gesetzt und gelöscht wird nur über `cookie`; das Löschen der
  Sitzung trägt damit unter https ebenfalls `Secure`.
- **Grund:** Text und Cookie-Merkmale standen doppelt und liefen auseinander.

## 2026-12-16 – Ein Sicherungsweg und Betriebsskripte wie die Vorlage (Karte 1EC18CA9)

- **Entscheidung:** Sichern und Zurückspielen gibt es nur in `scripts/backup-db.sh` und `restore-db.sh` (Zugang in
  `db-common.sh`: Swarm per Einmal-Dienst auf die externe MariaDB, Compose im `db`-Container); `deploy/compose/backup.sh`
  und `restore.sh` rufen sie nur auf. `update.sh` sichert damit vor jedem Update, außer bei der Erstinstallation;
  `NEWSLETTER_BACKUP_COMMAND` ersetzt das. Das Ausrollen steht in `scripts/swarm-deploy.sh` (nur eingebunden, kein
  zweiter Einstieg), Platzierung, Geheimnisse und Änderungsliste in `placement.sh`, `secrets.sh`, `changes.sh`,
  Einstellungen des Ausrollens in `config-extra.tsv`.
- **Grund:** Lino (8.12.): Todolino ist die Vorgabe, alles daraus muss drin sein. Ohne eingebaute Sicherung hing der
  Schutz vor einem Update an einem Befehl, den jeder Betreiber selbst schreiben musste.
- **Bewusst anders als die Vorlage:** kein `bootstrap_token` (erste Person per `admin.sh`), keine Config mit
  Prüfskript (`newsletter healthcheck`), `database_url` nur noch für den Rückweg.

## 2026-12-16 – Empfängerliste am Handy, „Eingetragen am“ statt „Angemeldet“ (Karte 6D29DD73)

- **Entscheidung:** In der schmalen Ansicht steht die Adresse allein in der ersten Zeile und bricht bei Bedarf um;
  Status, Herkunft und Datum stehen darunter. Suchfeld und Status-Auswahl sind beide 40 px hoch.
- **Entscheidung:** Das Datum aus `signup_at` heißt in Liste und Einzelansicht „Eingetragen am“, der erste Eintrag im
  Verlauf „Eingetragen (Herkunft: …)“. Die Spaltennamen der heruntergeladenen Tabelle (`angemeldet_am`) bleiben.
- **Grund:** Die Adresse ist die wichtigste Angabe und wurde abgeschnitten. Bei unbestätigten Empfängern ist das Datum
  der Tag der Eintragung; niemand Unbestätigtes soll als „angemeldet“ erscheinen.

## 2026-12-17 – `.env` nennt nur ausgerollte Stände (Karte E2AC4AAC)

- **Entscheidung:** `update.sh` gibt docker den neuen Tag über die Umgebung und schreibt `NEWSLETTER_IMAGE_TAG` samt
  `…_PREVIOUS` erst nach Erfolg. Swarm: wenn alle Dienste bereit sind. Compose: wenn `up -d` gelungen ist, auch falls
  der Container danach nicht bereit wird (er läuft ja; so führt `--rollback` zum Vorgänger).
- **Grund:** Vorher stand nach einem Abbruch schon der neue Tag in `.env`, das nächste Update meldete „schon aktuell“
  und `--rollback` zeigte auf den falschen Stand. Wird `update.sh` während des Wartens im Swarm abgebrochen, bleibt der
  alte Tag stehen; derselbe Befehl bringt `.env` und Swarm wieder zusammen.

## 2026-12-17 – `.env`-Werte nur über `env_wert`, `admin.sh` braucht die `.env` (Karte 74615383)

- **Entscheidung:** Skripte lesen einzelne Werte mit `env_wert` aus `deploy/swarm/lib.sh`; der letzte Eintrag gilt.
  Die MariaDB-Fassung des Clients steht dort als `DB_CLIENT_IMAGE`. `deploy/swarm/admin.sh` bricht ohne `.env` mit
  Meldung ab, statt den Stack-Namen `newsletter` anzunehmen.
- **Grund:** Jedes Skript las die Datei anders (`admin.sh` nahm den ersten Eintrag und endete ohne Datei still). Ein
  geratener Stack-Name könnte auf einem Manager mit mehreren Stacks den falschen treffen.

## 2026-12-17 – `newsletter.bearbeiten` und `newsletter.verwalten` vor Stufe D (Karte 90E4E155)

- **Entscheidung:** Die beiden Rechte sind gebaut (ersetzt „kommen erst mit Stufe D“ vom 11.12.; Folgekarte vom Brain).
  Damit keines ins Leere geht, sichern sie ab, was heute schon wirkt: `newsletter.bearbeiten` den Namen (je
  Newsletter), `newsletter.verwalten` die Kennung (ganzer Kunde). Beides über die Verwaltungs-Schnittstelle und das
  Werkzeug `newsletter_aendern` (`newsletter::aendern`); Stufe D baut ihre Seite darauf auf.
- **Grund:** Anlegen und Archivieren brauchen die Rückweg-Sperre der Stufe D, Texte und Prüfadressen liest das Programm
  noch beim Kunden. Dafür jetzt Wege zu bauen, wäre eine zweite Lösung.
- **Entscheidung:** Der Assistent braucht zusätzlich `assistent.versenden` (beim Namen für denselben Newsletter).
  Name und Kennung sind beim Kunden eindeutig, auch gegeneinander.
- **Grund:** Er findet Newsletter über Name oder Kennung.
- **Entscheidung:** „Verwaltung“ bekommt beide Rechte, „Adresspflege“ `newsletter.bearbeiten` (Konzept Abschnitt 5),
  auch bei neu angelegten Kunden.

## 2026-12-17 – Tags und Vormerk-Formular (Karte 1214D1B3, Konzept `docs/konzept-interessentenliste.md`)

Entscheidung (Autor des Konzepts, Prüfung durch einen dritten Agenten steht aus): Vormerken setzt nur einen Tag,
nie ein Newsletter-Abo. Neue Adressen bekommen den Status `ohne` und entstehen erst beim Bestätigen; offene Anfragen
und Einwilligungsnachweis stehen in `tag_anmeldungen`. Tags gelten je Kunde, Website und MCP nennen die
unveränderliche Kennung. Keine neuen Rechte. Versand an einen Tag: siehe nächster Eintrag.
Grund: eigene Einwilligung je Zweck; bestehende Anmeldungen bleiben unberührt; Rückweg aufs vorige Abbild bleibt möglich.

## 2026-12-17 – Vorgemerkte bekommen eine eigene Mail, nicht den Haupt-Newsletter (Lino 21:10, Karte 1214D1B3)

Entscheidung (Lino): Wenn der Shop eröffnet, geht eine zweite, eigene Mail an die Interessenten. Umsetzung als
Versand an einen Tag (Konzept Abschnitt 11); gebaut bis 18.12. 09:00 nur, wenn Zeit bleibt, sonst Folgekarte.
Grund: Die meisten Interessenten bekommen den Haupt-Newsletter ohnehin; wer nur vorgemerkt ist, hat nur dafür
eingewilligt.

## 2026-12-17 – Vormerken nur über das PHP-SDK, Texte vom Aufrufer (Lino 21:12, Karte 1214D1B3)

Entscheidung (Lino): Keine eigene Formularseite im Newslettersystem, nur Schnittstelle und SDK-Methode. Die
Formulierungen kommen später von der Website; Version (Pflicht) und Wortlaut (optional) werden protokolliert. Die
Bestätigungs-Mail hat nur neutrale, je Tag anpassbare Platzhalter. Gilt vor den früheren Einträgen dieses Tages.
Die Ziele der Mail-Links (bestätigen, austragen) bleiben im Newslettersystem.

## 2026-12-17 – Nachbesserung zur Abnahme des Konzepts (Karte 1214D1B3)

- Ein von Hand gesetzter Tag verhindert die Bestätigungs-Mail nicht; erst der eigene Klick schafft den Nachweis.
- MCP kann Tags auch anlegen, umbenennen und löschen (`tag_speichern`, `tag_loeschen`). Grund: Assistent und
  Verwaltung können dasselbe. Ersetzt „nur lesen und setzen“.
- Eigene Seite „Tags“ statt Fenster in „Empfänger“. Grund: sichtbarer Einstieg, Platz für Mail-Text und Zustände.

## 2026-12-17 – Konzept-Mockups an die echte App angeglichen (Karte 1214D1B3, Abnahme f-4d757765)

- **Entscheidung:** Die Skizzen bilden Leiste (Symbole, Kunden-Logo, Entwürfe, Person und Abmelden) und die
  Empfänger-Tabelle (Spalte Herkunft, „Eingetragen am“) nach `Shell.svelte`, `navigation.ts` und `Empfaenger.svelte`
  nach. „Tags“ steht in der Gruppe Newsletter unter „Empfänger“ mit dem Symbol „Tag“, nur eine neue Spalte „Tags“.
- **Entscheidung:** Das Status-Etikett heißt kleingeschrieben „kein newsletter“ wie „angemeldet“; der ungültige
  Austragen-Link hat einen eigenen Satz. Grund: Konsistenz mit `Status.svelte`, der Satz „auf der Website noch einmal
  eintragen“ passt dort nicht.

## 2026-12-17 – Umsetzung Interessentenliste, Server (Karte 1214D1B3)

Entscheidungen beim Bauen, wo das Konzept nichts festlegte:

- `/api/website/anmelden` lehnt eine Anfrage mit `tag` ab (400). Grund: Eine verwechselte Adresse soll niemanden
  zum Newsletter anmelden, der sich nur vormerken wollte.
- „Abmelden“ durch die Verwaltung gibt es bei „kein newsletter“ nicht (409). Grund: Es ist nichts abzumelden, und
  „abgemeldet“ wäre ein falscher Nachweis.
- Die Werkzeuge des Assistenten brauchen sein Recht **und** das Recht der Verwaltung (Schnittmenge). Grund: Über den
  Chat geht nie mehr als in der Oberfläche.
- Austragen vor dem Bestätigen verwirft die offene Anfrage. Grund: Der zweite Link derselben Mail muss immer wirken.

## 2026-12-17 – Oberfläche zu Tags: nur Anzeige und Bedienung, keine eigenen Texte für Leser (Karte C9CA7EA2)

- **Entscheidung:** Die Seiten `/vormerkung/…` sind ein Knopf ohne Formular in `frontend/src/App.svelte` (wie beim
  Newsletter). Empfänger mit Status `ohne` haben in der Verwaltung weder „Adresse ändern“ noch „Empfänger abmelden“,
  und statt der leeren Newsletter-Nachweise steht der Verweis auf „Vormerkungen“.
- **Grund:** Beide Knöpfe könnten bei `ohne` nur scheitern (kein Abo; der Server lehnt das Ändern ab). Einwilligungs-
  und Formulartexte gehören der Website (Lino 17.12.).
- **Ergänzung:** `GET /api/interesse/bestaetigen` und `…/abmelden` nennen dazu den Tag-Namen (`tag`). Grund: Das
  abgenommene Mockup zeigt ihn; ohne ihn weiß die Person nicht, was sie bestätigt oder wovon sie sich austrägt.

## 2026-12-18 – Secrets im Deploy: Schlüsselwechsel, erzeugte Schlüssel, Release-Kanal (Karten 661F1EA8, 76AD2CF7)

- **Entscheidung:** `settings.sh --rotate NEWSLETTER_ENCRYPTION_KEY` legt ein neues Secret an, merkt das bisherige in
  `ENCRYPTION_KEY_OLD_SECRET` und überlässt das Neuverschlüsseln dem vorhandenen Start des Programms; `update.sh` leert
  den Eintrag, sobald die App bereit ist. Website-Schlüssel, Turnstile und SMTP ändert man weiter nur in der Verwaltung.
- **Grund:** Vorher machte ein neuer Schlüssel alle Mailserver-Passwörter unlesbar, der richtige Weg war Handarbeit mit
  `docker secret create` und `stack rm`. Ein zweiter Weg für Werte der Verwaltung wäre eine doppelte Lösung.
- **Entscheidung:** Selbst erzeugte Schlüssel stehen einmal in `schluessel-sichern.txt` (0600) neben der `.env`.
- **Grund:** Ein Swarm-Secret lässt sich nicht lesen; ohne Kopie gibt es keine Sicherung und keine Website-Anbindung.
- **Entscheidung:** `NEWSLETTER_RELEASE_KANAL` steht als `stable` in der Vorlage (neue Installationen), ohne Zeile gilt
  `rolling` (Bestand). Skripte zum Release über Tags `deploy-<Version>` aus `deploy-branch.yml`; `image.yml` bewegt
  `latest` bei Release-Tags nicht mehr.
- **Grund:** Lino (14.12.): Kanal wählbar; der Branch `deploy` folgt main, die Skripte müssen aber zum Release passen.
- **Abgleich mit 6F928B30:** Die Änderung an denselben Startdateien (`.env.example`, `config-registry.tsv`,
  `settings.sh`, `setup.sh`) baut auf dem abgeschlossenen .env-Umbau auf. Die Vorlage enthält weiterhin die zwölf
  Start- und Sonderwerte. Darunter sind Adresse, Datenbankverbindung und Secret-Namen. Inhalte, Absender,
  Website-Zugang, Turnstile und Assistenten-Freigabe bleiben in der Verwaltung. Ältere Werte bleiben für die einmalige
  Übernahme und den Rückweg lesbar. Die Test- und Probelaufvorgaben ändern die Vorlage für neue Installationen nicht.
- **Abgleich mit der Todolino-Vorlage 7F49288E:** Newsletter übernimmt den Ablauf mit maskierter Eingabe,
  Secret-Inventur, Sperre, Prüfung und kontrolliertem Ausrollen. Die Dateien sind an Newsletter angepasst:
  `setup.sh` vergibt den Namen des Datenbank-Secrets automatisch und überlässt SMTP der Verwaltung.
  `settings.sh` unterstützt auch die Rotation des Verschlüsselungsschlüssels für gespeicherte Mailserver-Passwörter.
  `update.sh`, `lib.sh`, `lock.sh`, `placement.sh`, `changes.sh` und `healthcheck.sh` verwenden den
  Newsletter-Stack mit eigenem Migrationsjob, Release-Kanal, Rückweg und optionalem bevorzugten Node.
  Stack-Dateien und Startvariablen folgen der Newsletter-Konfiguration.
- **Entscheidung:** Ein Wechsel des Datenbank-Ziels prüft und migriert das neue Ziel. Bei gleichem Ziel prüft ein
  Wechsel der Zugangsdaten nur die Anmeldung aus dem Swarm-Netz. So lässt sich das Passwort auch nach einem
  Rückweg ändern, wenn die Datenbank bereits neuere Migrationen kennt. Der laufende Dienst wird erst nach
  erfolgreicher Prüfung ausgerollt.
- **Entscheidung:** Der Name des neuen Datenbank-Secrets enthält einen Zeitstempel. Die Ausgabe nennt das alte
  Secret zum Aufräumen, sobald kein Dienst und kein Rückweg es mehr braucht. Anders als in
  der Todolino-Vorlage löscht Newsletter es nicht automatisch. Ein abgebrochener Wechsel, ein Swarm-Rückweg oder
  ein mitbenutzender Dienst kann es weiterhin benötigen.

## 2026-12-18 – Import und „Empfänger hinzufügen“ wirken nur auf den gewählten Newsletter (Karte BF7B5858)

- **Entscheidung:** `importieren` bekommt den gewählten Newsletter (`Optionen.ziel`). Personen ohne Abo darin zählen als „fremd“
  und bleiben unberührt, auch für Personen mit Recht auf alle Newsletter; neue Adressen bekommen ihr Abo nur im gewählten
  Newsletter (`newsletter::abo_anlegen`). „Empfänger hinzufügen“ macht es genauso und nennt für Personen anderer Newsletter
  keine ID. Die Kommandozeile (`ziel: None`) bleibt kundenweit.
- **Entscheidung:** `schluessel_wechseln` nimmt `newsletters.website_schluessel` und `newsletters.turnstile_secret` mit; die
  Spalten existieren seit Migration 0021, also entstehen sie nicht erst später.
- **Grund:** Vor Stufe D genügte der Umfang der Person; mit „alle Newsletter“ hätte ein Import für Newsletter 1 Personen von
  Newsletter 2 an- oder abgemeldet. Ein Schlüsselwechsel mit anschließendem Entfernen des alten Schlüssels hätte die Spalten
  unlesbar gemacht.
- **Offen (Stufe C/D):** Statusänderungen bestehender Personen stehen weiter an `contacts`; je Newsletter getrennte Abo-Stände
  pflegt erst die Stufe, die Abos in einem zweiten Newsletter anlegt.

## 2026-12-18 – Zustell-Analyse: Rückläufer lesen, eine Seite „Zustellung“ (Karte FBE7AD78)

- **Entscheidung:** Die Zustell-Analyse liest Rückläufer (Zustellberichte) aus dem Absender-Postfach, nur lesend
  (Weg: siehe 20.12. „IMAP zuerst“).
  Ersetzt „Rückläufer nicht Teil“ aus `konzept/mandanten.md` und `konzept/mehrfach-newsletter.md`. Sie teilt sich die Seite
  „Zustellung“ mit dem Zustellbarkeits-Check (B4361309). Kein Öffnungs- oder Klick-Tracking. Konzept:
  `konzept/zustellung.md`.
- **Grund:** `sent` heißt nur „vom Postausgang angenommen“; warum Mails nicht ankamen, steht vermutlich meist erst im Rückläufer (Annahme, wird vor Paket 2a geklärt).

## 2026-12-18 – Einrichtungsübersicht und Absender-Hinweise (Karte 498B4CF0)

- **Entscheidung:** `healthcheck.sh` führt durch die Prüfungen am Server. In der Verwaltung zeigt „Noch offen“ die
  Aufgaben, die die angemeldete Person erledigen kann. Eine Test-Mail zählt, sobald der Standard-Mailserver sie angenommen hat.
- **Entscheidung:** „Mailserver“ nennt SPF, DKIM und DMARC und erklärt die Prüfung in der Test-Mail. Die automatische
  Prüfung kommt mit B4361309 auf die Seite „Zustellung“ (Abstimmung mit dem Brain am 18.12.).
- **Grund:** Die Einrichtungsübersicht kann nur die Annahme durch den Mailserver erkennen. Für die automatischen
  Prüfergebnisse gibt es einen gemeinsamen Ort.

## 2026-12-16 – Härtung: je Regel eine Stelle (Karte D3B24607)

- **Entscheidung:** Eingaben aus öffentlichen Formularen werden an einer Stelle bereinigt (`clean_source`), die CSV-Quotierung
  an einer (`csv_feld`), die Drossel-Schlüssel an einer (`limit_key`, auch für die Assistent-Anmeldung), das Trennen verbundener
  Assistenten an einer (`anmeldung::assistenten_trennen`, auch beim Sperren). Eine unverständliche Antwort des Postausgangs gilt
  als endgültig und wird nicht wiederholt, wie es der Bericht sagt.
- **Grund:** Doppelte Regeln liefen auseinander; jede Regel hat jetzt einen Test.

## 2026-12-18 – Angenommene Vorschläge aus den Pflege-Reviews (Karte 94EE8AE8)

- **Entscheidung (Lino, Reviews 066B072B, D2B3C896, AF6DDD74):** Der Zustand `cleaned` heißt für Menschen „dauerhaft
  ausgeschlossen“ (Übersicht, Empfängerliste, Import-Bericht, Meldungen, Assistent); in Datenbank, Filter-Parameter,
  CLI und Mailchimp-Import bleibt `cleaned` bzw. `bereinigt`. „Versände“ zeigt „gescheitert“ erst ab 1 und ersetzt
  damit die Regel vom 14.12.; bei angehaltenem Versand steht „noch N offen“ (wartend oder gerade im Versand).
- **Entscheidung:** „Noch kein Newsletter verschickt“ mit „Ersten Entwurf schreiben“ steht nur, solange es weder
  Versand noch Entwurf gibt (sonst wie bisher der Hinweis auf „Entwürfe“). Die Nullen sind nur grau, solange es gar
  keine Empfänger gibt. **Grund:** „Ersten Entwurf“ wäre neben einem vorhandenen Entwurf falsch.
- **Entscheidung:** Die Vorschau zeigt ohne eigene Wahl „Text“, solange es keine HTML-Fassung gibt, sonst „HTML“.
  „Erneut senden“ steht als Link in der abgehakten Zeile von Schritt 1.

## 2026-12-18 – Bestätigungs-Mail je Anmeldeformular abschaltbar (Lino, HITL 18.12., Karte 07198739)

- **Entscheidung (Lino):** Je Formular (Newsletter-Anmeldung, Vormerken je Tag) abschaltbar, Vorgabe an. Ändert für
  abgeschaltete Formulare „jede Anmeldung bekommt ihre eigene Bestätigungs-Mail“ (10.12.) und das Double-Opt-in beim
  Vormerken (17.12.).
- **Umsetzung:** Schalter am Standard-Newsletter (= Anmeldeseite und Website-Formular) und je Tag, in „Einstellungen“
  bzw. im Tag-Dialog; im Chat über die vorhandenen Werkzeuge `newsletter_aendern` und `tag_speichern`. Keine neuen
  Rechte. Migration `0029` ergänzt nur Spalten mit Vorgabe.
- **Nachweis:** Zeit, IP, Quelle, Fassung und Wortlaut wie bisher; `confirmed_at` bleibt leer und
  `ohne_bestaetigung` markiert den Eintrag. Wird die Mail wieder angeschaltet, gelten solche Einträge nicht als
  bestätigt. Keine Willkommens-Mail. Import und „Empfänger hinzufügen“ unverändert.
- **Ausnahme:** Wer sich früher abgemeldet (Newsletter) oder ausgetragen (Tag) hat, bekommt weiterhin die
  Bestätigungs-Mail; Grund: Sonst könnte jeder mit einer fremden Adresse deren Abmeldung aufheben. `sofort` in der
  Antwort hängt nur vom Formular ab, nie von der Adresse.

## 2026-12-18 – Zweiter Opt-in-Weg je Kunde: „Formulare“ auf der Interessentenliste (Karte B21060E7)

- **Entscheidung:** Ein Opt-in-Weg (Oberfläche: „Formular“) gehört zu einem Kunden und hat Name, Tag und optional
  Turnstile (mit Websiteschlüssel; das Geheimnis bleibt das des Kunden). Der Eintrag läuft durch dieselbe Vormerkung
  wie die PHP-Bibliothek (`store_interest`, `tag_anmeldungen`, Double-Opt-in, Mail-Links): kein zweiter Weg zum Tag.
  Quelle ist der Name des Formulars, Fassung `weg-<kennung>`, Wortlaut der Text neben dem Häkchen.
- **Entscheidung nach der Abnahme:** Jedes Formular entscheidet selbst, ob es die Bestätigungs-Mail verschickt.
  Zwei Formulare dürfen denselben Tag setzen und sich beim Versand unterscheiden. Alte Formulare erben einmalig die
  bisherige Wahl ihres Tags und bleiben freigeschaltet. Betreff und Text werden weiterhin beim Tag des Kunden gepflegt.
  Der Formular-Dialog öffnet genau diesen Editor. **Grund:** Die Freigabe und der Mail-Schalter betreffen den
  Anmeldeweg, der Text betrifft den gemeinsamen Zweck des Tags.
- **Entscheidung:** Der Codeausschnitt schickt direkt aus dem Browser (`text/plain`, keine CORS-Vorabfrage,
  `Access-Control-Allow-Origin: *`, keine Cookies) an `POST /api/ways/<kennung>`. Leser-IP aus der Verbindung,
  Drossel und verstecktes Feld wie bei der Anmeldeseite. Ergänzt den Eintrag vom 17.12. „Vormerken nur über das
  PHP-SDK“: Websites ohne PHP brauchen den Code (Lino, Karte B21060E7); das SDK bleibt für Server-Anbindungen.
- **Entscheidung:** Rechte wie bei Tags (`kontakte.lesen` ansehen, `newsletter.verwalten` ändern); MCP-Namen englisch
  (`optin_ways`, `optin_way_save`, `optin_way_delete`), Tabelle `optin_ways` (Migration 0030, nur Hinzufügen).

- **Entscheidung nach der Abnahme:** Beim Anlegen wird die Anbindung gewählt. „Eigene Domain“ liefert einen
  HTML-Ausschnitt für den Seiteninhalt. „PHP-SDK“ liefert eine PHP-Datei, die über den vorhandenen Website-Schlüssel
  signiert. Beide Anbindungen setzen über dieselbe Vormerkung nur den Tag. Der PHP-Weg bindet die Formular-ID in die
  Signatur ein und ist auf den Kunden des Schlüssels beschränkt.
- **Entscheidung nach der Abnahme:** Neue Formulare nehmen im Test nur eine festgelegte eigene Adresse an. Der
  erfolgreiche Test ist ein echter Tag-Eintrag, bei eingeschalteter Mail erst nach dem Klick auf den Bestätigungslink.
  Danach lässt sich das Formular für alle freischalten. Der eingebundene Code bleibt dabei gleich. **Grund:** So kann
  der Kunde die Website und die tatsächliche Bestätigung prüfen, bevor Besucher sich eintragen können.

## 2026-12-18 – Adresse in E-Mails: Standard je Kunde, Überschreibung je Formular, Weg B zuerst (Karte 9BE7E000)

- **Entscheidung (Lino):** Je Kunde eine Standard-Adresse mit Wahl DNS (Weg B, eigene Unteradresse) oder SDK (Weg A,
  folgt); die Adresse des Newsletter-Systems bleibt ohne Warnung wählbar und ist die Vorgabe. Bestehende Kunden
  verschicken nach dem Update wie bisher. Jedes Formular kann für seinen Bestätigungslink eine eigene Adresse haben;
  Abmeldelinks (Fuß, `List-Unsubscribe`, Willkommens-Mail, Austragen) laufen immer über den Kunden-Standard. Der
  änderbare Pfad `/k/…` kommt später; die Hosts liegen in einer eigenen Tabelle und verbauen ihn nicht.
- **Umsetzung:** `Mandant::basis` ist die eine Stelle für alle Leser-Links, `Mandant::confirm_basis` nimmt die Adresse
  des Formulars dazu. Eine Middleware vor dem Routing ordnet Hosts zu (`src/host_routing.rs`); auf einer Kunden-Adresse
  nur dessen öffentliche Seiten, Tokens anderer Kunden gelten dort als ungültig, unbekannte Hosts 404, sobald eine
  Adresse eingetragen ist. Fotos im Newsletter werden beim Versand auf die Kunden-Adresse umgeschrieben (Frage 3),
  Mails an Verwalter behalten die System-Adresse (Frage 4, Passkeys).
- **Entscheidung:** Ändern (Standard und Formular) nur in der Verwaltung mit Recht `kunde.verwalten` und
  Passkey-Bestätigung, wie Website-Schlüssel und Mailserver. Der Assistent nennt die Adressen (`kunden`) und prüft sie
  (`customer_link_check`). Das Werkzeug nennt den Kunden über `customer` und akzeptiert bei bestehenden Aufrufen
  weiterhin `kunde`. **Grund:** Eine neue Adresse bindet einen fremden Host an den Kunden.
- **Entscheidung:** Die Prüfung ruft die Unteradresse per https ohne Weiterleitung auf (Ziel nicht im privaten Netz,
  wie beim Mailserver) und erwartet eine HMAC-Antwort mit dem Installationsschlüssel. Die Superadmin-Übernahme ohne
  bestandene Prüfung aus dem Konzept ist nicht gebaut.
- **Ersetzt:** „Die Ziele der Mail-Links bleiben im Newslettersystem“ (17.12.) und „Pfad statt eigener Adresse“ (7.12.).
- **Weg A (Nachtrag, gleicher Tag):** Seite auf der Website über das PHP-SDK (`Newsletter\LinkPage`, Beispiel
  `sdk/php/examples/newsletter.php`). Links in Mails dann `…/newsletter.php?action=…&token=…` (eine Stelle:
  `links.rs`). Die Seite fragt signiert `POST /api/website/link` (nur prüfen beim Öffnen, ausführen erst per Knopf
  oder Ein-Klick-POST); der Token muss zum Kunden des Schlüssels gehören. „Prüfen und speichern“ ruft
  `?action=check&c=…` und erwartet eine HMAC-Antwort mit dem Website-Schlüssel. „Schlüsseldatei erzeugen“ speichert
  den Schlüssel verschlüsselt und gibt ihn einmal als Datei aus; ersetzen nur nach ausdrücklichem Ja. **Noch offen:**
  Fotos über die Seite (bleiben bei Weg A auf der System-Adresse), Paket-Download aus der Verwaltung.

## 2026-12-19 – Formular-Dialog: Adresse und Einbau getrennt, je Formular beides wählbar (Karten 9BE7E000, 77339CAF)

- **Entscheidung (Lino zu E9A596BD):** Je Formular lässt sich beides wählen, eigene Domain (DNS) und Seite auf der
  Website (SDK). Das Feld „Adresse für Bestätigungen“ steht beim Anlegen und beim Bearbeiten gleich im Dialog; die
  Vorauswahl ist „Standard des Kunden (Adresse, Weg)“, ohne gesetzten Standard die Adresse des Newsletter-Systems (ohne
  Warnung). Der Einbau (HTML-Code oder PHP-Bibliothek, Wert `domain` bzw. `php` in API und MCP) heißt im Dialog getrennt
  „Einbau auf Ihrer Website“. Es gibt keine zweite Adresswahl beim Bearbeiten.
- **Umsetzung:** `optin_ways.link_page` (Migration 0034) neben `link_host`, beide schließen sich aus;
  `POST /verwaltung/api/ways/{id}/link-address` nimmt `mode` (`default`, `subdomain`, `website`). Beim Anlegen wird das
  Formular zuerst gespeichert und danach die Adresse gesetzt; scheitert sie, bleibt das Formular und der Dialog springt
  ins Bearbeiten mit der Meldung. `GET /verwaltung/api/link-address` liefert den Standard des Kunden (Recht
  `kontakte.lesen`) für die erste Wahl.
- **Weg A, Nachtrag zum 18.12.:** Fotos laufen über die Seite (`?action=photo&id=<Token>` →
  `POST /api/website/photo`, nur Fotos des Kunden des Schlüssels); `rewrite_photo_links` ist die eine Stelle für das
  Umschreiben. Die Dateien für die Website kommen als ZIP aus der Verwaltung (`GET /verwaltung/api/website-files`,
  aus `sdk/php` im Abbild). Die Schnittstelle `/api/website/link` und das PHP-SDK von Weg A haben englische Namen
  (`reader_ip`, `result` mit `valid|confirmed|unsubscribed|removed|invalid|expired`, `ConfigurationException`,
  `RejectedException`); Links in schon verschickten Mails bleiben gültig, eine schon eingebaute `newsletter.php` muss neu
  heruntergeladen werden. **Grund:** „Code nur Englisch“ (18.12.); v0.11.0 ist erst einen Tag alt.
- **Damals noch deutsch:** der Rest des PHP-SDK, die Felder von `/api/website/anmelden|interesse` und `fehler` der
  Adress-API; umgestellt mit dem Nachtrag unten („Website-Weg vollständig englisch“).

## 2026-12-18 – Versand an einen Tag (Karte 03B32A13)

- **Entscheidung:** Kein zweiter Newsletter mit eigenen Abos, sondern derselbe Versand mit Empfängerkreis „Tag“
  (`campaigns.tag_id`, Migration 0033, nur Hinzufügen). Entwurf, Test-Mail, Freigabe, Drosselung und Bericht bleiben.
- **Empfänger:** Tag an der Adresse **und** eigene, nicht zurückgenommene Eintragung, nicht dauerhaft ausgeschlossen;
  das Newsletter-Abo spielt keine Rolle (eigene Einwilligung). Von Hand gesetzte Tags bekommen nichts; die Zahl wird
  genannt. Eintragungen ohne Bestätigungs-Mail zählen: Der Schalter „ohne Mail“ heißt „gilt sofort“.
- **Sicherheit:** Austragen (Link, One-Click) wirkt auch zwischen Freigabe und Versand. Ein gelöschter Tag lässt den
  Entwurf ohne Empfänger (kein Fremdschlüssel), er fällt nie auf alle Abonnenten zurück. Ein anderer Empfängerkreis
  braucht eine neue Test-Mail.
- **Rechte:** Tags gehören dem ganzen Kunden, darum nur mit dem jeweiligen Recht für alle Newsletter.
- **Gruppen** (BD23868F) sind nicht Teil davon.

## 2026-12-19 – Website-Weg vollständig englisch, Adresse je Formular auch per MCP (Karte 77339CAF, Abnahme zu v0.11.1)

- **Namen (Auftrag: ohne Ausnahme):** PHP-SDK `Client::subscribe|preregister`, `Key`, `ReaderIp`, `Signature`, `Result`,
  `Transport::send`; Wege `/api/website/subscribe|preregister`; Kopfzeilen `X-Newsletter-Time|Signature`; Antworten
  `result`, `error`, `field`, `immediate` mit englischen Kürzeln; die Adress-API (`link-address`, `website-files`)
  antwortet mit `error`/`field`. Texte für Leser bleiben deutsch.
- **Alte Namen nur dort, wo ein eingebauter Weg sie noch schickt:** eine schon kopierte Bibliothek (0.11.1 und älter)
  nutzt `anmelden`/`interesse`, die alten Feldnamen und `X-Newsletter-Zeit`. An dieser Kopfzeile erkannt, bekommt sie
  die alten Antworten. Übersetzt wird an einer Stelle (`english_wire_names`). PHP-Aliasse für die alten Klassennamen
  gibt es nicht: Seite und Bibliothek werden zusammen heruntergeladen. Übrige Verwaltungs-API bleibt bei `fehler`.
- **Adresse je Formular per MCP:** lesen mit `optin_ways`, setzen mit `optin_way_link_address`; dieselbe Prüfung wie in
  der Verwaltung (`link_address::Checker`). Recht wie dort (`kunde.verwalten`) und `assistent.versenden`. Die
  Passkey-Rückfrage der Verwaltung gibt es im MCP nicht; geschützt ist der Schritt durch die Prüfung der Adresse.
- **Benennung:** Beide Wege heißen überall „Eigene Domain (DNS)“ und „Über Ihre Website (SDK)“; Fehler stehen am Feld.

## 2026-12-19 – Pflichtangaben beim Start (Karte 3797971C)

- **Entscheidung:** Zum Start nötig sind nur die Datenbank, `NEWSLETTER_ENCRYPTION_KEY` und `NEWSLETTER_PUBLIC_URL`
  (kein Ersatzwert `localhost` mehr). `SMTP_*` ist keine Pflicht: Mailserver werden in der Verwaltung gepflegt.
- **Grund:** Ohne öffentliche Adresse sah das Programm gesund aus, die Links in den Mails zeigten aber auf den Server
  selbst. Den Start des gebauten Abbilds je Architektur prüft weiter `scripts/smoke.sh` in `image.yml`.

## 2026-12-19 – Ein Bestätigungsweg für sensible Änderungen (Karte 043A3814)

- **Entscheidung:** Installations-Schalter („Server“) sowie Kunden anlegen und umbenennen verlangen wie alle sensiblen
  Änderungen `bestaetigt!` (Passkey oder Passwort, 5 Minuten). Das Körperfeld `bestaetigt` und die `confirm()`-Rückfrage
  sind entfallen. Die Route `gruppen/{id}/newsletter` ist gestrichen: Rechte und Newsletter-Auswahl speichert nur
  `gruppen/{id}/rechte`, auch beim Anlegen in einer Transaktion (`create_group_with_scope`).
- **Grund:** Eine übernommene Superadmin-Sitzung reichte für sicherheitsrelevante Schalter; zwei Wege bzw. zwei
  Anfragen ließen Zwischenstände mit breiteren Rechten zu.

## 2026-12-19 – Eine Regel, eine Stelle: Abmelden, Ursprung, Import-Zeitzone, Bilder (Karte B30C77D5)

- **Entscheidung:** Abgemeldet wird nur im Store (`mark_unsubscribed`), die Prüfung „JSON und eigener Ursprung“ steht in
  `web::check_json_from_origin`, die Import-Zeitzone ist überall `import::DEFAULT_TIMEZONE` (Europe/Berlin), die
  Bild-Regel ist `fotos::images_allowed` und gilt beim Speichern über Assistent, Verwaltung und Kommandozeile. Hex nur aus
  `hilfe.rs`.
- **Grund:** Die Kopien waren auseinandergelaufen (offene Anfrage blieb nach Abmelden per Link stehen, 1–2 Stunden
  andere Einwilligungszeiten, Bilder ohne `https://` gingen durch). Umgebungsvariablen an `config.rs` vorbei bleiben
  wie in der Befundliste „später“.

## 2026-12-19 – Zustellbarkeit: Domain-Prüfung auf „Zustellung“, Spam-Einschätzung am Entwurf (Karte B4361309, Konzept)

- **Entscheidung (angenommen am 19.12. ohne Anmerkung, gebaut wird wie empfohlen):** Je Mailserver SPF, DKIM, DMARC, Rückwärtsauflösung,
  Sperrlisten und MX auf der Seite „Zustellung“ (Versand-Adresse aus der Prüf-Mail; Sperrlisten mit Gegenprobe, Fehler-Antworten
  gelten als „nicht geprüft“; vorgeschlagen nur SpamCop, Spamhaus frei nur nicht-gewerblich); der
  Erklärkasten auf „Mailserver“ zieht dorthin um. DKIM über eine Prüf-Mail an die eigene Absenderadresse, abgeholt mit
  dem Abruf der Zustell-Analyse. Spam-Einschätzung aus eigenen Regeln am Entwurf, warnt nur. Kein fremder
  Prüfdienst, kein `rspamd` (fragt in der Grundeinstellung fremde Listen ab). Konzept: `konzept/zustellbarkeit.md`.
- **Grund:** Inhalte bleiben im Haus, und jede Prüfung gibt es an genau einer Stelle.

## 2026-12-19 – Spam-Einschätzung gebaut (Karte B4361309, Paket B)

- **Eine Stelle:** Die Regeln stehen nur in `src/spam_check.rs`; Verwaltung (`…/spam-check`) und Assistent
  (`check_draft`, `test_mail_senden`) zeigen dasselbe Ergebnis. Nichts wird gespeichert oder nachgeschlagen.
- **Eigener Abruf statt Teil der Entwurfsdaten:** So kann der Kasten „wird geprüft“ und „hat nicht geklappt“ zeigen,
  ohne Test-Mail und Freigabe zu blockieren.
- **HTML selbst gelesen:** Ein kleiner Leser für Links, Bilder und sichtbaren Text, keine weitere Bibliothek.
- **Schwellen:** Betreff über 90 Zeichen; Großbuchstaben ab 8 Buchstaben; „fast nur Bilder“ unter 200 Zeichen Text.
- **Nicht dabei:** Der Hinweis auf offene Punkte der Domain-Prüfung kommt erst mit Paket A; vorher gäbe es nichts,
  worauf er verweisen könnte.

## 2026-12-19 – Versand an mehrere Tags, „und“ oder „oder“ (Karte 03B32A13, Anmerkung Lino 19.12.)

Ergänzt „Versand an einen Tag“; es bleibt ein Weg.

- **Auswahl:** Entwurf, Vorschau, Assistent und MCP nennen eine Liste von Tags (`tags`, leer = alle Abonnenten) und bei
  mehreren `tag_match` `any` (oder) bzw. `all` (und). Ohne das Wort wird nicht gespeichert, es wird nichts geraten; in
  der Oberfläche ist „oder“ vorgewählt und sofort mit Zahl sichtbar. Das frühere MCP-Feld `tag` wird mit Hinweis
  abgelehnt, damit ein Assistent nicht unbemerkt an alle schickt. Gemischte Ausdrücke (und + oder) gibt es nicht.
- **Speicherung:** `campaigns.tag_id` bleibt der Schalter (leer = Abonnenten, Zahl = dieser Tag, 0 = Liste in
  `campaign_tags`), Migration 0035 nur hinzufügend. Bestehende Entwürfe und ihre Test-Mails bleiben gültig; ein älteres
  Abbild nach einem Rückweg liest 0 als gelöschten Tag und schickt niemandem.
- **Empfänger:** „oder“ = mindestens ein gewählter Tag mit eigener Eintragung, „und“ = jeder. Jede Person bekommt eine
  Mail. Ein gelöschter Tag zählt nie; bei „und“ erreicht der Entwurf dann niemanden.
- **Abmeldelink-Regel bei mehreren Tags:** Ein Klick auf „Austragen“ (Fuß und One-Click) entfernt **die Tags dieser
  Mail, für die sich die Person selbst eingetragen hat**, und zieht die Eintragungen dazu zurück. Von Hand gesetzte
  Tags, das Newsletter-Abo und andere Tags bleiben. Der Link nennt dafür Eintragung und Versand (`token.Versand`); die
  Seite nennt genau die Tags, die der Klick entfernt (eine Funktion für beides). Ist der Tag der Eintragung gelöscht,
  wird der Widerruf trotzdem vermerkt. Randfall: Hat die Person
  einen Tag der Mail früher selbst eingetragen und widerrufen und setzt die Verwaltung ihn von Hand neu, nennt die Seite
  ihn mit und der Klick entfernt ihn (Seite und Klick bleiben gleich). Die Fußzeile nennt nur die Tags,
  für die sich die Person selbst eingetragen hat. **Grund:** Sonst käme nach „Austragen“ über den zweiten Tag dieselbe
  Art Mail wieder; ein Tag ohne eigene Eintragung löst nie eine Mail aus, ihn still zu löschen nähme nur der
  Verwaltung Daten weg (Abnahme 19.12.); eine Auswahlseite je Tag wäre ein zweiter Abmeldeweg.

## 2026-12-19 – Der Assistent prüft die Adresse wie die Verwaltung (Karte C036A452)

- **Entscheidung:** `customer_link_check` prüft die gespeicherte Adresse über `Checker::saved` (`src/link_address.rs`),
  das nach `link_mode` dieselben Prüfungen aufruft wie das Speichern in der Verwaltung. Keine eigene Prüfung im MCP.
  **Grund:** Die zweite Prüfung behandelte die Website-Seite als Domain und meldete einen DNS-Fehler, den es nicht gab.

## 2026-12-16 – Mehrere Newsletter, Stufe C: öffentliche Wege je Newsletter (Karte CD5DB3F6)

- **Quelle:** Anmeldung, Bestätigung und Abmeldung arbeiten auf `abos` (`src/abos.rs`); `contacts` spiegelt die Person
  in derselben Transaktion: angemeldet, sobald ein Abo angemeldet ist, sonst bereinigt, sonst abgemeldet vor wartend.
  Bei genau einem Newsletter ist der Spiegel eins zu eins; Import und Verwaltung schreiben dort weiter `contacts`, und
  `newsletter migrate` gleicht nur diese Kunden ab. Grund: keine zweite Fassung der Anmeldung, der Rückweg bleibt bis zum
  zweiten Newsletter möglich, und eine Abmeldung bei einem von mehreren Newslettern übersteht jedes Update.
- **Namen und Texte:** Bei nur einem Newsletter bleiben Mails, Seiten und Texte wie bisher (Texte des Kunden; „Newsletter 1“
  taucht nirgends auf), bis auf das Wort für den Abmeldeweg (nächster Punkt). Ab zwei nennen Mails und Seiten den
  Newsletter; seine eigenen Texte und sein Absender gelten, leere Felder kommen vom Kunden.
- **Ein Wort für den Abmeldeweg:** überall „abmelden“ (Mail-Fuß, Betreff, Seite, Knopf, Ergebnis), nicht daneben
  „abbestellen“; so steht es in Konzept und Entwurf 15. Gilt auch bei nur einem Newsletter.
- **Einwilligung:** In der Auswahl ist der Haken je Newsletter die Einwilligung, nichts ist vorab angekreuzt (außer dem
  Newsletter, dessen Seite `/anmelden/<kennung>` man öffnet). Grenze für Bestätigungs-Mails je Person und Newsletter.
- **Ohne Angabe** (ältere Aufrufer, Website ohne `newsletter`): der einzige öffentliche, sonst der Standard.
- **Verwaltung „Abmelden“:** nur die Abos der erlaubten Newsletter; wer alle darf, meldet die Person ganz ab (Karte 339BEF4F).
- **Noch nicht (Stufe D):** Farbe und Logo je Newsletter, Website-Schlüssel und Turnstile je Newsletter, eigener
  Mailserver je Newsletter. Import und „Empfänger hinzufügen“ legen für neue Personen das Abo im
  gewählten Newsletter an (Karte BF7B5858); ändert der Import den Stand einer bekannten Person, steht das bei mehreren
  Newslettern noch an `contacts`. Stufe D muss das vor dem Anlegen eines zweiten Newsletters in die Abos ziehen.
- **Zusammen mit der Vormerkung (Status `ohne`):** Ein `ohne`-Abo ist kein Abo: Abmelden ändert es nicht, und beim
  Spiegeln zählt jedes andere Abo mehr. Die Anmeldung gibt einer vorgemerkten Person ihren Abmelde-Link.
- **Tags (Karten BD23868F, 1214D1B3):** Tags hängen an der Person und ändern kein Abo; die Zuordnung Person ↔ Newsletter
  bleibt in `src/abos.rs` gekapselt.

## 2026-12-19 – Stufe C mit dem Stand von main zusammengeführt (Karte CD5DB3F6)

- **Ohne Bestätigungs-Mail** (Formular-Einstellung aus `main`) läuft über denselben Anmeldeweg je Abo (`signup_abos`),
  nicht über einen zweiten. Grund: eine Regel an einer Stelle; wer bei einem Newsletter abgemeldet ist, kommt auch dort
  nur per Klick zurück.
- **Abmelden** hat eine Stelle: `unsubscribe_abos` (`src/abos.rs`), für öffentliche Wege und Verwaltung. Ersetzt die
  Regel aus B30C77D5 an `contacts`, die nur noch der Spiegel ist.
- **Kunden-Adressen:** `/anmelden/<kennung>` und die Links jedes Abos gelten auch dort.
- **Noch offen für Stufe D** (vor dem Anlegen eines zweiten Newsletters): Auf der Seite auf der Website des Kunden
  (Adresse in Mails, Weg A) fehlt nach dem Abmelden das Angebot „von allen abmelden“, und sie nennt den Newsletter
  nicht; „Bestätigungs-Mail aus“ gilt je Kunde (Einstellung des Standard-Newsletters).
- **Namen:** Die vor der Regel „Code nur Englisch“ geschriebenen deutschen Namen aus Stufe C sind unverändert übernommen;
  Neues ist englisch. Umbenennen gehört zur laufenden Umstellung des Altcodes.

## 2026-12-18 – Personen über alle Kunden zuordnen (Karte 8466046A)

**Entscheidung:** Eine Seite je Person (nur Superadmins, unabhängig vom gewählten Kunden) zeigt alle Kunden mit
Gruppen. Den letzten Kunden zu entfernen sperrt den Zugang; Zugehörigkeit und Gruppen bleiben stehen. Wer neu
Zugang bekommt, erhält den Hinweis wie beim Verbinden eines Kontos (ADR vom 7.12.), ohne Mailserver dort oder bei
Sperre keinen. Weitere Angaben je Person gehören auf dieselbe Seite.

**Grund:** Jede Person braucht mindestens einen Kunden; ohne ihn würde sie beim nächsten Start wieder dem ersten
zugeordnet. Mit der Sperre stellt „Entsperren“ den alten Stand her, ein eigener Zustand „ohne Kunde“ entfällt.

## 2026-12-19 – Anderem Kunden zuweisen: Bau ohne Review (Karte 8466046A)

Lino 19.12. 22:14: das Feature ohne Konzept-Review, mit automatischer Abnahme. Bau-Konzept:
`docs/konzept/assign.md`. Ersetzt die offenen Zuweisen-Fragen 1–7 aus dem Eintrag zum Lebenszyklus.

- **Ein Weg:** „Anderem Kunden zuweisen“ am Objekt, ein Dialog mit Vorschau; per MCP `customer_assign`. **Grund:**
  keine zweite Seite und kein zweiter Knopf für dasselbe.
- **Recht:** nur wer alle Kunden verwaltet. **Grund:** die Aktion reicht über die Grenze zweier Kunden.
- **Empfänger und Tags** nur mit Haken „Einwilligung gilt beim neuen Kunden“. **Grund:** das System kann es nicht prüfen.
- **Gleiche Adresse** wird zusammengeführt, abgemeldet bleibt abgemeldet, beide Nachweise bleiben.
- **Newsletter zuweisen** führt in den vorhandenen Newsletter des Ziels zusammen. **Grund:** heute je Kunde einer.
- **Alte Versände:** beim alten Kunden bleiben Zahlen ohne Adresse.
- **Formular zuweisen:** die Website wird mit dem alten Schlüssel noch 30 Tage angenommen. **Grund:** keine
  Anmeldung geht verloren.

## 2026-12-19 – Zuweisen: Nachträge nach der Abnahme f-4a9d15a3 (Karte 8466046A)

- **Seite der Person** gehört zum Bau (nicht mehr offene Frage 8); nur dort steht der Knopf, je Kunde ein Block.
- **Letzten Kunden entfernen** sperrt; die gesperrte Seite zeigt nur Grund, „Entsperren“ und die gespeicherte Zuordnung.
- **Kein „Rückgängig“-Knopf;** was Zurückweisen nicht herstellt, steht fett im Dialog.
- **Alte Links** über eine Link-Gruppe je Kunde (`mandanten.link_group`) und `former_link_tokens` für beim
  Zusammenführen aufgelöste Einträge. **Grund:** Paare zweier Kunden brechen, sobald etwas über drei Kunden wandert.
- **Wer alle Kunden verwaltet** wird beim Entfernen des letzten Kunden nicht gesperrt (braucht keine Zuordnung).
- **Tag, den ein Entwurf wählt,** ist nicht zuweisbar; Entwurf mit beim Ziel fehlendem Tag ebenso. **Grund:** ohne
  Auswahl ginge der Entwurf an alle.
- **Wörter:** Person, „gehört zu“, Anmeldung (Passwort, Passkeys), Vorschau.

## 2026-12-21 – Entwurfsansicht nach der Abnahme: Kopf, ungültige Test-Mail, Bilder (Karte 75584588)

- **Entscheidung:** Der Kopf der Entwurfsansicht nennt den Speicherstand einmal. Wer zuletzt gespeichert hat, steht in
  „Gespeichert … von …“; daneben bleibt nur der Link „Im Protokoll ansehen“ (`ObjectHistory` mit `linkOnly`). Ohne
  Recht zum Bearbeiten (kein Speicherstand) bleibt „Zuletzt geändert von …“ stehen.
- **Entscheidung:** Ändert jemand den Entwurf nach einer Test-Mail, springt die Leiste zurück auf „Test-Mail“ und ein
  Satz sagt warum: „Sie haben den Entwurf nach der Test-Mail geändert. Der bisherige Code gilt nicht mehr: Schicken
  Sie sich eine neue Test-Mail.“ Der Satz gilt nur in der Sitzung, in der geändert wurde, nicht nach dem Neuladen.
- **Entscheidung:** Die Fußnote der Vorschau („Die Test-Mail vor der Freigabe bleibt Pflicht“) steht nicht bei
  Personen, die weder testen noch freigeben dürfen.
- **Entscheidung:** Das Vollbild gibt es auf dem Handy nicht (dort ist der Reiter „Vorschau“ die große Ansicht), also
  gibt es dazu auch kein Handy-Bild.
- **Grund:** Befunde M1, M2, N1 und N3 der Abnahme von Bau 2.

## 2026-12-20 – Zuweisen: Entscheidungen beim Bau (Karte 8466046A)

- **Bestätigung:** Jedes Zuweisen verlangt Passkey oder Passwort wie andere sensible Änderungen; die Vorschau nicht.
  **Grund:** die Aktion lässt sich nicht einfach zurücknehmen.
- **Hinweis-Mail** beim Zuweisen einer Person ohne eigene Mail-Rückfrage. **Grund:** die Vorschau sagt es schon.
- **MCP:** `customer_assign` nimmt Gruppen als Namen (`groups` statt `group_ids`) und Objekte wahlweise als `names`
  mit `source_customer`. **Grund:** ein Assistent kennt Namen, keine Nummern.
- **Empfänger:** Die Auswahlkästchen erscheinen erst nach „Empfänger auswählen“. **Grund:** eine feste zusätzliche
  Spalte bricht bei mittlerer Breite die Zeilen um, und die Liste springt beim Laden.

Nachtrag nach der Abnahme (20.12.2026):

- Gruppen einer Person ändert die Verwaltung aller Kunden nur auf der Seite der Person („Kunden und Gruppen“).
  „Gruppen ändern“ in der Liste bleibt für alle anderen.
- Der Sperrgrund kommt aus dem letzten Protokoll-Eintrag der Sperre; ohne Grund: „In der Benutzerliste gesperrt“.
- Protokoll zum Zuweisen: „Art „Name“; neuer bzw. bisheriger Kunde; Nr.“. Bei Adresse und Website-Anbindung
  ohne Nummer (sie gehören zum Kunden selbst). Ältere Einträge bleiben, wie sie sind.

## 2026-12-19 – Release-Kanal aus der Vorlage, neuer Name (Karte 7DB10F41)

- **Entscheidung:** `NEWSLETTER_RELEASE_CHANNEL` (vorher `…_KANAL`) steht nicht mehr in `.env.example`. Ohne Zeile gilt
  `stable`, solange noch kein Stand gemerkt ist, und `update.sh` trägt das dann ein; Bestand ohne Zeile bleibt
  `rolling`. Ersetzt den Vorlagen-Eintrag vom 18.12. Ändern weiter mit `settings.sh`, nicht in der Verwaltung.
  **Grund:** Der Wert muss vor dem Start nicht feststehen; die Verwaltung kann ihn nicht liefern, `update.sh` liest ihn
  ohne laufendes Programm.
- **Alter Name:** wird gelesen, die `.env` wird nicht umgeschrieben. Checkt `stable` Skripte eines älteren Releases
  aus, die nur den alten Namen kennen, schreibt das Update ihn dazu. **Grund:** sonst fiele die Installation dort auf
  `rolling`.


## 2026-12-19 – Website-Schlüssel nur noch aus der Schlüsseldatei (Karte FB752439)

- **Entscheidung:** In der Verwaltung entsteht der Website-Schlüssel nur über „Schlüsseldatei erzeugen“ (Karte „Adresse
  in E-Mails“). Das Tippfeld auf „Einstellungen“ entfällt, `POST /verwaltung/api/einstellungen` nimmt keinen Schlüssel
  mehr an (leer heißt weiter „Anbindung entfernen“). Turnstile ist kein Pflichtpartner des Schlüssels; ohne Geheimnis
  lehnt die Sicherheitsprüfung ab, ohne Cloudflare zu fragen. Schreibstelle ist auch für den erzeugten Schlüssel
  `angaben_setzen` (setzt `website_uebernommen`, steht im Protokoll). Vorhandene Schlüssel und die einmalige Übernahme
  aus der Server-Konfiguration bleiben.
- **Grund:** Zwei Wege zum selben Wert; nach der erzeugten Datei ohne Turnstile scheiterte jedes Speichern der Seite
  (422). Ein erzeugter Schlüssel ist lang genug und nie doppelt, die Prüfungen für getippte Werte entfallen.

## 2026-12-20 – E2E: eine Umgebung für jeden Programmstart (Karte 8634AD31)

- **Entscheidung:** Server, Unterkommandos und MCP-Prozess der E2E-Tests starten über `program()` in `tests/e2e.rs`;
  nur Tests, die bewusst eine abweichende Umgebung prüfen, bauen ihren Start selbst.
- **Grund:** Rest aus „Doppeltes zusammenführen“: dieselbe Umgebung stand viermal da und war schon auseinandergelaufen.

## 2026-12-19 – Grenzen beim Vergeben und Entfernen von Rechten (Karte 4D51570F, Teil 1)

- **Entscheidung:** Eine zentrale Prüfung (`rechte::Zugriff::covers`): Niemand vergibt, ändert oder entfernt mehr, als
  er selbst darf; beim Ändern einer Gruppe zählt der Stand davor und danach. Superadmins ändert nur ein Superadmin,
  auch bei nur einem Kunden (die automatische Beförderung beim Sperren entfällt). Jede Person braucht mindestens eine
  Gruppe; „Entfernen“ nimmt die Mitgliedschaft beim Kunden, ohne weiteren Kunden wird der Zugang gesperrt (nicht
  gelöscht). Jedes Chat-Werkzeug verlangt das Chat-Recht und dasselbe Recht wie in der Verwaltung; der Bereich ist die
  Schnittmenge. MCP-Werkzeuge zur Personenverwaltung kommen in diesem Teil nicht dazu.
- **Grund:** Konzept `docs/konzept/rights.md` (Karte 7425E3BB, angenommen). Vorher ließ sich die eigene Berechtigung
  überschreiten, und der Chat durfte mehr als die Oberfläche.
- **Folge:** Eigene Gruppen mit Chat-Recht ohne Verwaltungsrecht (etwa ohne „Versände freigeben“) verlieren das
  jeweilige Werkzeug, bis das Häkchen gesetzt ist.
Damit entfällt auch der Nachtrag „Wer beim Sperren der letzten Betreiberperson deren Rechte erbt“ zur Anmeldung.

## 2026-12-20 – Abmelden: eine Funktion auch für den Eintrag der Person (Karte 344A1204)

- **Entscheidung:** Neben `unsubscribe_abos` setzt nur `unsubscribe_contact` (`src/abos.rs`) die Person selbst auf
  „abgemeldet“; Abmelde-Link und Verwaltung rufen beide, offene Anfragen samt Adresswechsel werden gleich geräumt.
  Ersetzt für das Abmelden die Nennung von `mark_unsubscribed` (19.12.), das mit Stufe C entfallen ist.
- **Grund:** Die zwei Abfragen waren auseinandergelaufen: Über den Link blieb eine offene Anfrage stehen.

## 2026-12-19 – Nachtrag aus der Abnahme: Umgebung nur in `config.rs`, Bild-Regel liest `src`, eine Meldung (Karte B30C77D5)

- **Entscheidung:** Berichtsadresse, Testadressen, Foto-Quellen und Import-Ordner liest nur `config.rs` (auch die Liste der
  veralteten Variablen). `fotos::images_allowed` liest die Attribute eines `<img>` einzeln und wertet das erste `src` aus.
  Alle drei Eingänge melden `fotos::IMAGE_RULE_MESSAGE`; der Assistent hängt nur seinen nächsten Schritt an.
- **Grund:** K11 gehört zu dieser Karte (ersetzt „später“ im Eintrag „Eine Regel, eine Stelle“ vom 19.12.). Die Textsuche nach „src“ lehnte gültige
  Bilder ab (`srcset` vor `src`) und ließ `data:`-Bilder mit `data-src` durch. Ein HTML-Parser als neue Abhängigkeit lohnt
  für diese eine Prüfung nicht.

## 2026-12-20 – ZIP nur noch mit dem Crate `zip` (Karte FBC64D4F)

- **`import::zip_lesen` liest mit `zip::ZipArchive`**; der eigene Leser und die direkte Abhängigkeit `flate2`
  sind entfernt. Ersetzt den Punkt „Kleiner eigener ZIP-Leser“ vom 4.12.
- **Grund:** `zip` ist seit `54e8120` ohnehin im Programm (`src/website_files.rs`); zwei Lösungen für ZIP
  sind eine zu viel.
- **Unverändert:** 50 MB je Datei, Prüfsumme, deutsche Meldungen, unbekanntes CSV bricht ab, ein
  Kennwort irgendwo im Archiv lehnt alles ab.
- **Bekannte Abweichung:** Stehen zwei Dateien mit exakt demselben Pfad im Archiv, liest `zip` nur die
  letzte (vorher beide). Ein Export aus Mailchimp enthält das nicht.
  Außerdem liest `zip` ein Archiv mit fremden Bytes davor oder dahinter, statt es mit „kein ZIP oder
  unvollständig“ abzulehnen; die gelesenen Zeilen stimmen.

## 2026-12-19 – Tags zuordnen mit oder ohne Bestätigung, Gruppen (Karte BD23868F, Teil 1)

- **Entscheidung:** Der Newsletter-Tag ist keine Zeile in `tags`, sondern das Abo selbst (`contacts.status`, in
  `abos` gespiegelt). Er wird nur angeboten, solange der Kunde genau einen Newsletter hat. **Grund:** keine zweite
  Zuordnung neben der vorhandenen; mehrere Newsletter verlegt erst Stufe D in die Abos.
- **Entscheidung:** „Ohne Bestätigung“ schreibt den Tag und dazu einen Eintrag mit `ohne_bestaetigung`
  (Fassung `staff`, Quelle Verwaltung oder Assistent). Versand, Austragen-Link und Nachweis bleiben damit dieselben.
  Nie bestätigte Adressen werden dabei übersprungen.
- **Entscheidung:** Wer den Newsletter abgemeldet hat, wird bei **jedem** Tag übersprungen, mit und ohne Mail.
  **Grund:** im Zweifel keine Mail; aufheben kann eine Abmeldung nur die Person selbst.
- **Entscheidung:** Bestätigungs-Mails beim Zuordnen gehen über die Warteschlange `confirmation_queue` im
  Versandlauf und zählen in die Grenzen des Mailservers. Endgültig abgelehnte bleiben stehen („erneut senden“),
  die offene Anfrage wird zurückgenommen.
- **Entscheidung:** Das stille „Tag von Hand setzen“ ist entfallen. Früher so gesetzte Tags bleiben sichtbar und
  lösen weiterhin keine Mail aus. **Grund:** genau ein Weg zum Zuordnen.
- **Entscheidung:** Tags setzen und Gruppen ändern braucht `kontakte.aendern` für alle Newsletter, der Newsletter-Tag
  nur für seinen Newsletter; die Gruppen-Werkzeuge verlangen wie alle (Karte 4D51570F) Chat- und Verwaltungsrecht. Gruppen ändern nie, wer eine Mail bekommt.
- **Offen für spätere Teile:** Gruppen und „Tag entfernen“ für mehrere Adressen in der Oberfläche (heute
  Assistent bzw. einzeln an der Adresse), Filter, Umbenennung zu „Rollen“, Ersatz des Knopfs „Empfänger
  abmelden“ durch das Entfernen mit Grund.
- **Entscheidung:** Trägt der einzige Newsletter noch den Vorgabenamen „Newsletter 1“, heißt sein Tag „Newsletter“.
  **Grund:** der Vorgabename ist intern und erscheint nirgends.
- **Entscheidung:** Die Empfängerliste hat genau eine Auswahl. „Tag setzen“ und (nur für Superadmins) „Anderem
  Kunden zuweisen“ (Karte 8466046A) wirken auf dieselben Haken; der Knopf „Empfänger auswählen“ ist entfallen.
  Beim Umzug verlässt eine Adresse die Kontakt-Gruppen des alten Kunden, eine wartende Bestätigungs-Mail geht mit.

## 2026-12-20 – Rechte je Kunde: Grund je gesperrter Gruppe, „entfernt“ neben „gesperrt“ (Karte 4D51570F)

- **Entscheidung:** Der Server nennt je gesperrter Gruppe den Grund (`Zugriff::beyond`, dieselbe Prüfung wie
  `covers`). Gesperrte Kästchen sind in der ganzen Verwaltung gestrichelt und gefüllt.
- **Entscheidung:** Entfernen beim einzigen Kunden sperrt weiter nur den Zugang, merkt sich aber `users.removed_at`
  (Migration 0038, nur Hinzufügen). Die Liste zeigt „entfernt“ statt „gesperrt“; Sperren und Entsperren löschen die
  Marke. Eine nur gesperrte Person lässt sich noch entfernen.
- **Grund:** Abnahme 20.12.: Nach dem Entfernen war der Zustand nicht von einer Sperre zu unterscheiden.
- **Offen (Lino):** Ob „Sperren“ neben „Entfernen“ bleibt. Bis dahin bleiben beide, mit Erklärung über der Liste.

## 2026-12-20 – Tägliche Sicherung bei der Einrichtung (Karte 498B4CF0)

- **Entscheidung:** `setup.sh` (Swarm und Compose) fragt einmal nach der täglichen Sicherung; `scripts/daily-backup.sh`
  schreibt `/etc/cron.d/newsletter-daily-backup` (03:15 Uhr, als Besitzer der `.env`) und führt nachts denselben Weg aus
  wie `update.sh` (`NEWSLETTER_BACKUP_COMMAND`, sonst `backup-db.sh` bzw. `backup.sh`). `healthcheck.sh --setup` zählt nur
  eine cron-Datei, die auf die eigene `.env` zeigt; eine fremde wird nie überschrieben. Ändern lässt sich daran nichts per
  `settings.sh`: Abschalten heißt Datei löschen, die Werte liest jeder Lauf frisch aus `.env`.
- **Grund:** `healthcheck.sh` meldete die Sicherung als offen, ohne dass ein Skript sie einrichten konnte. Kein zweiter
  Sicherungsweg (Eintrag vom 16.12.).

## 2026-12-20 – Gemeinsame Mailserver für mehrere Kunden (Karte E452AA2C)

- **Entscheidung:** Gebaut nach den Empfehlungen des Konzepts „Globale Mailserver“ (Branch
  `docs/global-mail-servers`). Die auf der Karte verlangte Abnahme dieses Konzepts durch Lino lag nicht vor; der
  Auftrag verlangte Bauen und Zusammenführen. Kein Deploy. Der Code ist per Revert umkehrbar; in der Datenbank
  nur, solange kein gemeinsamer Server angelegt ist (die Vorversion kommt mit einem Server ohne Kunde nicht zurecht).
- **Entscheidung:** Ein gemeinsamer Mailserver ist eine Zeile in `mailserver` ohne Kunde. Freigabe und eigener Absender
  stehen je Kunde daneben; „alle Kunden“ gilt auch für später angelegte. Die Sicht `customer_mailservers` ist die
  einzige Quelle dafür, wer welchen Server mit welchem Absender und Standard sieht. **Grund:** Versand, Anmeldung und
  Verwaltung können nicht auseinanderlaufen.
- **Entscheidung:** Nur wer alle Kunden verwaltet, legt an, ändert, gibt frei und löscht. Kunden sehen Name, Absender
  und Grenzen, keine Zugangsdaten. Standard wird nie von selbst gewählt.
- **Entscheidung:** Entziehen und Löschen sind gesperrt, solange ein Kunde den Server als Standard nutzt oder ein
  Versand offen ist; die Meldung nennt die Kunden. Die Grenzen je Server gelten für alle Kunden zusammen.
- **Entscheidung:** Der Assistent setzt nie Passwörter und ändert das Ziel eines benutzten Servers nicht.
- **Entscheidung:** Alles auf der Seite „Mailserver“, keine zweite Seite.
- **Offen gegenüber dem Konzept:** Freigegebene Versände frieren die geprüfte Server-Konfiguration nicht ein, und
  fertige Berichte behalten den Servernamen nicht; beides verhält sich wie bisher bei eigenen Servern.

## 2026-12-20: Änderungen an einem genutzten gemeinsamen Mailserver (Karte E452AA2C, nach der Abnahme)

- Entscheidung: Nutzt ein Kunde den Server (Standard oder offener Versand), wird ein neues Ziel, Passwort oder ein
  neuer Absender erst gespeichert, wenn eine Test-Mail mit genau diesen Angaben an die ändernde Person rausging.
  Freigegebene Versände behalten Absender und Server; ändert sich Server, Port, Verschlüsselung oder Benutzer, werden
  sie angehalten und bewusst fortgesetzt. Berichte behalten den Servernamen.
- Grund: Konzept „Globale Mailserver“, Seite 2. Eine automatische Test-Mail beim Speichern braucht keinen zweiten
  Bedienschritt und prüft Passwort, Ziel und Absender zusammen.
- Gilt nur für gemeinsame Server; eigene Server eines Kunden verhalten sich wie bisher.
- Damit erledigt: die beiden Punkte „Offen gegenüber dem Konzept“ oben. Weiter offen: der „Betriebsstatus“ auf der
  Kundenkarte; ein Ausfall erscheint am betroffenen Versand und in der Übersicht.

## 2026-12-20 – Jede Person in jedem Zustand bearbeitbar (Karte 325F6B9C)

Erweitert „Personen über alle Kunden zuordnen“ (18.12., Karte 8466046A).

- **Eine Seite je Person für alle mit „Benutzer verwalten“:** `#/personen/person/{id}`. Wer alle Kunden verwaltet, sieht
  alle Kunden der Person, die Verwaltung eines Kunden nur ihren eigenen und nur dessen Mitglieder. **Grund:** ein Weg für
  alle statt Liste mit Knöpfen für die einen und Seite für die anderen.
- **Die Liste hat je Person nur „Bearbeiten“.** Gruppen, Sperren, Entsperren, Einrichtungslink und Entfernen stehen auf
  der Seite; das Fenster „Gruppen ändern“ entfällt. Das Einladen bleibt an der Liste.
- **Die Anmelde-Adresse ändert die Verwaltung direkt**, ohne Bestätigungs-Klick der Person. Wer schon eingerichtet und
  nicht gesperrt ist, bekommt nach Rückfrage einen Hinweis an die alte Adresse; offene Links dorthin verfallen.
  **Grund:** Der häufigste Anlass ist ein Tippfehler oder ein verlorenes Postfach; ein Klick an der alten oder neuen
  Adresse wäre dann nicht möglich.
- **Gesperrte Personen lassen sich wie alle anderen ändern.** Nur „einem anderen Kunden zuweisen“ verlangt weiter erst
  das Entsperren; hinzufügen und entfernen geht.
- **Die eigene Seite ist am Zugang nur lesbar** (ändern unter „Mein Konto“).
- **„Verwaltet alle Kunden“ vergibt nur, wer es selbst hat,** nicht für sich selbst, und nur an jemanden mit Passkey oder
  zweiter Stufe zum Passwort.

## 2026-12-20 – Server-Ordner nur mit Branch `deploy`, ohne Geschichte (Karte 9CF3423A)

- **Klonen und Holen:** `git clone --depth 1 --single-branch -b deploy`; neue Betriebsdateien mit
  `scripts/pull-deploy.sh` (dieselbe Funktion nutzt `update.sh`), nicht mit `git pull`. Grund: Ohne das holt der
  Server jeden Branch samt Bildern und PDFs (rund 800 MB statt unter 1 MB).
- **Bestand:** an Ort und Stelle (seit 22.12. macht das `update.sh` selbst, siehe unten). Grund: `.env`,
  `backups/` und eigene Branches müssen nicht umziehen.
- **Prüfung auf eigene Commits:** vorher wird die ganze Geschichte nur von `deploy` geholt (klein). Grund: Nach einem
  flachen Fetch von Hand sah ein unveränderter Ordner aus wie einer mit eigenen Commits. Die Versions-Tags `v*`
  hielten dabei allein rund 370 MB fest.
- **Sicherungen** bleiben in `backups/` im Projektordner; Anzahl über `NEWSLETTER_BACKUP_KEEP` (Standard 14). Grund:
  Begrenzt war schon, nur nicht einstellbar; `update.sh`, `healthcheck.sh` und `restore-db.sh` arbeiten dort.
- **Keine großen PDFs/Bilder** mehr committen (ab 200 KB an die Karte); Historie wird nicht umgeschrieben. Gemergte
  Branches werden gelöscht. Grund: Jeder volle Klon lädt sie mit.

## 2026-12-20 – Eigener Mailserver wird nachträglich gemeinsam (535C313E)

- **Entscheidung:** Wer alle Kunden verwaltet, macht beim Bearbeiten aus dem eigenen Mailserver eines Kunden einen
  gemeinsamen. Es bleibt dieselbe Zeile: Passwort, Grenzen und offene Versände hängen weiter daran; war er beim
  Kunden Standard, bleibt er das. Der umgekehrte Weg ist nicht vorgesehen. **Grund:** Sonst müsste man den Server
  neu anlegen und das Passwort neu eintragen; zurück wäre offen, welchem Kunden die Zugangsdaten gehören.
- **Entscheidung:** Beim Freigeben bleiben Zugangsdaten und Absender unverändert, und schon freigegebene Versände des
  bisherigen Kunden behalten den geprüften Stand. **Grund:** Änderungen an einem benutzten gemeinsamen Server brauchen
  eine Test-Mail (E452AA2C); das Freigeben darf daran nicht vorbeiführen.

## 2026-12-20 – Verbindung und DNS prüfen: auf „Mailserver“, ohne Mail (535C313E)

- **Entscheidung (Auftrag Lino 20.12.):** „Verbindung testen“ je Mailserver prüft Verbindung, Anmeldung, Absender und
  die Domain-Einträge SPF, DKIM, DMARC und MX. Ersetzt für diese vier Einträge „Die automatische Prüfung kommt auf die
  Seite ‚Zustellung‘“ (18.12., Paket A aus `konzept/zustellbarkeit.md`). Prüf-Mail, Rückwärtsauflösung und Sperrlisten
  bleiben bei Paket C; eine spätere Seite „Zustellung“ zeigt höchstens den Stand und verweist hierher.
  **Grund:** Die Prüfung gehört zum Einrichten des Servers, und sie steht an genau einer Stelle.
- **Entscheidung:** Beim Absender meldet das Programm nur `MAIL FROM` an und nimmt es zurück; geprüft wird der
  gespeicherte Stand. **Grund:** Keine Mail, und das gespeicherte Passwort geht nie an ein ungespeichertes Ziel.

## 2026-12-20 – Überblicksseiten ohne senkrechtes Scrollen (Karte CF59EC27)

- **Entscheidung:** Ab 1024 × 640 ist eine Seite mit langem Teil (`.page-scroll`) genau so hoch wie das Fenster;
  nur dieser Teil (Liste, Karten) scrollt, Kopf, Filter und Knöpfe bleiben stehen. Ein gemeinsamer Weg in
  `verwaltung.css`, keine Höhenrechnung je Seite. Entwurf und Versand stehen ab 1280 px nebeneinander
  (`.page-columns`); beim Entwurf: Schreiben, Vorschau, „Test und Freigabe“. Kleinere Fenster und Handys
  scrollen wie bisher.
- **Grund:** Lino 20.12.: „entweder oben oder unten ein Stück verdeckt und man scrollt immer hin und her“.
- **Einstellungen und Mein Konto** sind lange Formulare, keine Überblicksseiten; sie scrollen weiter. Ohne
  Scrollen ginge dort nur mit Reitern (Umbau, nicht Teil dieser Karte).
- **Beim Entwurf gehört die Höhe dem Textfeld** (Abnahme 20.12.): Die Tag-Auswahl ist nebeneinander zugeklappt
  („Tags wählen“), der Satz, wer die Mail bekommt, steht immer da. Das Textfeld ist bei 1280 × 800 mindestens
  260 px hoch (rund 12 Zeilen, vorher 6) und lässt sich größer ziehen; dann scrollt die Spalte, nicht die Seite.
- **Beleg:** `e2e/layout.mjs` misst jede Seite bei 1440 × 900 und 1280 × 800.

## 2026-12-20 – Tests warten auf Zustand, nicht auf Zeit (Karte A1355D21)

Entscheidung: Tests schlafen keine feste Zeit, um etwas abzuwarten. „Es passiert nichts“ wird geprüft, nachdem
eine danach angestoßene Kontrollaktion durch denselben Weg angekommen ist (`wait_for_outbox`,
`wait_for_delivery_pass` in `tests/e2e.rs`); sonst wird der Zustand abgefragt (mit Obergrenze).
Grund: Feste Wartezeiten sind auf lahmen Läufern zu kurz und auf schnellen verschenkt.

## 2026-12-20 – Empfänger filtern (57365F12, Konzept 8)

- Die Liste und MCP `contacts` nutzen dieselbe Seitenabfrage und denselben Satz. Export und Auswahl aller Treffer
  verwenden ebenfalls `ContactFilter`, damit kein Weg die drei Tag-Fächer anders auswertet. Alte Links mit einem Tag
  oder einem Status bleiben lesbar. In der Adresse stehen Listen als kommagetrennte Werte, im MCP als Felder von Werten.
- Ein Tag gehört jeweils in ein Fach. Erst „Treffer anzeigen“ übernimmt die Vorschau, damit ein Abbruch die Liste
  und den Zurück-Verlauf unverändert lässt. Gruppen und Herkunft sind auf Leserechte für alle Newsletter beschränkt.
- Der Zeitraum umfasst beide Kalendertage in Europe/Berlin. Die Obergrenze ist der nächste Tagesbeginn, damit
  am Tag der Zeitumstellung auch bei 23 oder 25 Stunden die richtigen Eintragungen zählen.

## 2026-12-20 – Alles später bearbeitbar (Karte D3F4F627)

- **Entscheidung (Auftrag Lino 20.12.):** Ein angehaltener Versand lässt sich in Betreff, Text und HTML ändern, nicht
  in Empfängern und Mailserver. Nach einer Änderung läuft er erst weiter, wenn eine Test-Mail dieser Fassung raus ist
  und ihr Freigabe-Code eingegeben wurde. Der Bericht nennt, wann geändert wurde und wie viele die frühere Fassung
  haben. **Grund:** Die Freigabe gilt weiter nur für genau die geprüfte Fassung; bereits Zugestelltes ändert niemand.
- **Entscheidung:** Ein fertig verschickter Newsletter bleibt unverändert; „Als neuen Entwurf übernehmen“ kopiert
  Inhalt und Empfängerauswahl. **Grund:** Er und sein Bericht sind der Nachweis, was wer bekommen hat.
- **Entscheidung:** Über den Assistenten brauchen Änderungen an Gruppenrechten, an Rückmelde- und Prüfadressen und an
  der Adresse in E-Mails das Ja der Person (`confirmation_code`). Turnstile-Geheimnis und Website-Schlüssel gibt es
  dort nicht. **Grund:** Diese Werte bestimmen, wer was darf und wohin Mails und Links gehen.
- **Entscheidung:** Feste Kennungen (Kunde, Tag) und die Adresse abgemeldeter, bereinigter oder vorgemerkter
  Empfänger bleiben unveränderlich. **Grund:** Kennungen stehen in Links; die Einwilligung gehört zur Adresse.
- **Ausgenommen:** Adressgruppen haben noch keine Seite in der Verwaltung (zurückgestellter zweiter Teil von
  BD23868F); die Kennung eines Newsletters bleibt dem Assistenten.
- **Folge beim Zurückrollen:** Eine ältere Fassung des Programms kennt die Sperre nach einer Textänderung nicht und
  würde einen so geänderten, angehaltenen Versand ohne neue Test-Mail fortsetzen.

## 2026-12-20 – Mailchimp-Import übernimmt Tags, sonst nur Spalten mit Ziel (Karte BCFD0D25)

Konzept `docs/konzept/mailchimp-import-tags.md`, von einem Abnahme-Agenten angenommen.

- **Spalten:** `TAGS` und wie bisher der Einwilligungsnachweis. Namen, Notizen, Bewertung, Sprache, Interessengruppen
  und Zusatzfelder nicht: Das Datenmodell hat kein Ziel dafür. Der Probelauf nennt sie.
- **Herkunft `import`, keine Zeile in `tag_anmeldungen`:** Die Person hat sich den Tag nicht selbst eingetragen; Versand
  an Tags und Austragen-Regel bleiben unverändert.
- **Kein Tag**, wenn es zu Person und Tag schon eine Eintragung gibt (auch zurückgenommen) oder die Person abgemeldet
  bzw. dauerhaft ausgeschlossen ist. Grund: Der Import schaltet nichts wieder ein.
- **Rechte wie beim Zuordnen von Hand** (`kontakte.aendern`, zum Anlegen `newsletter.verwalten`, für alle Newsletter);
  ohne sie werden nur die Adressen importiert.
- **Erneuter Import** füllt leere Nachweisfelder nur bei Personen mit Herkunft `mailchimp-import`.

## 2026-12-20 – SPF ist nur grün, wenn der Eintrag den Mailserver nennt (Karte 535C313E)

- **„In Ordnung“** heißt: Der Eintrag erlaubt eine Adresse, zu der der Name des Postausgangs auflöst (`ip4`, `ip6`,
  `a`, `mx`, `include`, `redirect`, höchstens zehn Nachfragen).
- **„Falsch“:** Der Eintrag sperrt jeden (z. B. nur `-all`). **„Offen“:** alles andere. Viele Anbieter verschicken über
  andere Adressen als den Postausgang; „falsch“ wäre dort geraten.
- **Nicht ausgewertet:** Makros, `exists`, `ptr`. Steht so etwas vor dem Treffer und lehnt ab, bleibt es bei „offen“.
- **DKIM ohne Selector:** kein Eintrag zum Kopieren, nur die Erklärung, wo Name und Wert herkommen.

## 2026-12-20 – Seite je Person: ein Wort je Sache, ruhende Zuordnung sichtbar (Nachforderung Karte 325F6B9C)

- **Die Oberfläche sagt „Person“,** nicht mehr „Benutzer“ (Reiter, Einladen, Protokoll, Meldungen). Das Feld heißt
  wie in Meldungen und Verlauf „Anmelde-Adresse“; ausgegraute Gruppen sind „Nicht änderbar“, damit „gesperrt“ nur den
  Zustand einer Person meint.
- **„Entfernen“ beim letzten Kunden behält die Mitgliedschaft** (unverändert). Die Seite sagt das: Hinweis „Ruht: …“
  einmal über den Kundenkarten, Sperrgrund in Worten statt „Letzter Kunde entfernt“, keine Erfolgsmeldung „kein Zugang mehr
  zu X“ daneben. **Verworfen:** die Mitgliedschaft löschen, denn „Entsperren“ soll den Zugang wie vorher zurückgeben.
- **Der Verlauf nennt Kunde und Inhalt** und zeigt vier Einträge, auf Knopfdruck alle (höchstens 200).


## 2026-12-20 – Entwurfs-Ansicht: ein Entwurf speichert von selbst (Karte 75584588)

- **Ein Entwurf speichert von selbst,** eine Sekunde nach der letzten Eingabe, eine Anfrage nach der anderen. Der Kopf
  sagt „Gespeichert vor 2 Minuten von Anna“ bzw. „Nicht gespeichert“; schlägt es fehl, wird alle zehn Sekunden erneut
  versucht, und Test-Mail und Freigabe bleiben gesperrt, bis gespeichert ist. Grund: Wer eine Änderung nicht gespeichert
  hat, gibt sonst eine andere Fassung frei, als er sieht.
- **„Entwurf anlegen“ bleibt ein Klick** (sonst entstehen halbe Entwürfe aus jedem Antippen). **Ein angehaltener Versand**
  behält „Speichern“: jede gespeicherte Fassung sperrt die Freigabe bis zur nächsten Test-Mail, das soll eine
  Entscheidung bleiben.
- **Veraltetes Speichern wird abgelehnt (409):** Jeder Speichervorgang nennt die Fassung, auf der er beruht (`base`,
  der Fingerabdruck des Entwurfs). Hat inzwischen jemand anders oder der Assistent geändert, steht da, wer, und die Person
  wählt „Neu laden“ oder „Meine Fassung speichern“. Es wird nie still überschrieben.
- **Wer zuletzt gespeichert hat,** steht am Entwurf (`edited_at`, `edited_by`). Das Protokoll fasst die Änderungen
  einer Person am selben Entwurf innerhalb von 30 Minuten zu einem Eintrag zusammen, sonst stünde dort jeder
  Tastendruck.
- **Die Empfänger gehen nur mit, wenn sie geändert wurden:** Ein gelöschter Tag im Entwurf darf das Speichern des Textes
  nicht blockieren.
- **Test-Mail-Schutz gegen Doppelklick** gilt je Fassung (Fingerabdruck), nicht je Entwurf: Dieselbe Fassung zweimal
  innerhalb von drei Sekunden schickt eine Mail, eine geänderte Fassung sofort wieder.
- **Aufbau:** Inhalt | Vorschau | Versand (Empfänger, Absender, Spam-Einschätzung, darunter immer sichtbar Test-Mail,
  Code und Freigabe) bei mindestens 1280 px. Darunter steht „Versand“ oben, dann der Umschalter Inhalt/Vorschau; ein
  Tipp darauf bringt die gewählte Ansicht nach oben. Vollbild gibt es nur ab 1280 px; auf dem Handy ersetzt es der
  Reiter „Vorschau“. **Der Schrittbalken steht in der Spalte „Versand“,** wie auf der Karte beschrieben, nicht im Kopf
  wie auf dem Konzeptbild: Der Kartentext gilt.

## 2026-12-20 – Mail-Baukasten und Bild-Baustein (Karten 7B5355B7, 9BBD31B3)

- **Das Programm baut die Mail, nie die Oberfläche:** Bausteine gehen als JSON an den Server; HTML und Textfassung
  entstehen in `mail_blocks` (Speichern über HTTP und MCP, Vorschau im Editor über `/mail-blocks/render`). So geben
  dieselben Bausteine aus Verwaltung und Assistent dieselbe Mail, Byte für Byte. Die Oberfläche schickt mit Bausteinen
  kein HTML mit.
- **Textfassung folgt der Mail,** bis jemand „Selbst schreiben“ ankreuzt; ein neuer Entwurf und die ersten Bausteine
  einer Mail ohne Text starten so. Ein reiner Text-Entwurf, der Bausteine bekommt, behält seinen Text als eigenen.
- **Eingefügtes HTML ersetzt die Bausteine nur nach Rückfrage** („In HTML umwandeln?“); „Rückgängig“ holt sie zurück.
  Mit Bausteinen ist das HTML nur lesbar.
- **Bild-Baustein nur aus „Medien“:** über Link (empfohlen) oder eingebettet (`cid:media-<token>@newsletter`, Teil der
  Mail). Der Token im cid lässt „Verwendet in“ der Medien weiter greifen. Die Beschreibung gehört zum Bild in „Medien“,
  nicht zum Baustein: einmal geschrieben, gilt sie überall.
- **Ohne Beschreibung keine Test-Mail** (also keine Freigabe), die Meldung nennt den Baustein; die Spam-Einschätzung
  nennt es auch. **Ab 300 KB eingebetteter Bilder** warnt die Spam-Einschätzung, sperrt aber nichts.
- **Vor der Test-Mail baut der Server die Mail aus den Bausteinen neu:** Eine unter „Medien“ geänderte Beschreibung oder
  ein ersetztes Bild steht so in der Test-Mail, und der Freigabe-Code gehört zu genau dieser Mail. Die Entwurfsseite
  übernimmt die neu gebaute Fassung, ohne „inzwischen geändert“ zu melden, wenn sonst nichts abweicht.
- **Im Editor und in der Vorschau erscheinen eingebettete Bilder über ihren Link:** Eine Seite hat keine Mail-Teile.
- **Stile der Mail gelten auch im Editor:** Die Sicherheitsrichtlinie der Verwaltung verbietet `style`-Attribute; der
  Editor setzt die Stile der Bausteine deshalb über das Stil-Objekt des Browsers, statt die Richtlinie zu lockern.
- **Ein Editor überall:** Orte geben nur an, welche Arten sie zulassen (`allowHtml`); Seiten für Leser bekommen kein
  HTML (Nachtrag `docs/konzept/mail-editor-everywhere.md`).
- **Der Fingerabdruck eines Entwurfs bleibt ohne Bausteine:** Die Bausteine bestimmen HTML und Text, die schon darin
  stehen. Ein weiteres Feld hätte nur alte Freigabe-Codes ungültig gemacht.
- **Frühere Fassungen:** Vor dem Speichern bleibt der bisherige Stand erhalten, wenn er älter als zwei Minuten ist,
  jemand anders (oder der Assistent) zuletzt gespeichert hat oder die Bausteine wegfallen; vor dem Zurückholen immer.
  Je Entwurf die letzten 30, gleicher Inhalt nicht doppelt. **Grund:** Selbstspeichern ohne Rückweg verliert sonst bei
  einem Fehlgriff den ganzen Text; „Rückgängig“ im Editor hilft nur bis zum Neuladen. Zurückholen sperrt wie jede
  Änderung die Freigabe bis zur nächsten Test-Mail.

## 2026-12-20 – Medien ersetzen die Foto-Ablage (Karte C239C2E6)

- **Tabelle `media`, `fotos` bleibt stehen.** Die Migration fügt nur hinzu; beim Start und stündlich werden Fotos
  übernommen, die in `media` fehlen (auch solche, die ein altes Abbild nach einem Rückweg angelegt hat). Löschen
  entfernt beide Zeilen. Grenze: Was im neuen Stand hochgeladen wird, kennt ein altes Abbild nicht.
- **Speicherschicht: Schnittstelle und eine Umsetzung „Datenbank“ (21.12.).** Die Bytes eines Bildes (aktuelle und
  frühere Fassung) laufen nur noch durch `media::storage::MediaStorage` (`read`, `write`, `remove`, je Platz
  `Current`/`Previous`). Gebaut ist die Umsetzung `DatabaseStorage` (Spalten `data`/`previous_data`, jetzt NULL-bar);
  die Größen stehen in den Spalten `bytes`/`previous_bytes` (Migration 0056), damit Listen und Summen ohne Lesen der
  Bytes auskommen. Ausliefern, Hochladen, Ersetzen, Zurückholen, Löschen und das tägliche Aufräumen der früheren
  Fassungen gehen über die Schnittstelle. Zwei Stellen kopieren oder löschen noch direkt in der Datenbank
  (Übergabe an einen anderen Kunden, Kundenlöschung); sie sind im Code markiert. Eine zweite Umsetzung (Datei-Ablage
  oder S3) ist **nicht** gebaut: Sie wartet auf Linos Antwort an Frage 3AEC84FC auf der Karte. Die Links hängen nicht
  vom Speicherort ab.
- **Website-Seite (PHP-Bibliothek): Links behalten `?action=photo`,** damit ältere Kopien der Bibliothek Bilder weiter
  zeigen. `action=media` kann die neue Bibliothek zusätzlich.
- **Ersetzen und Zurückholen verwerfen die Test-Mail** der Entwürfe mit diesem Bild: Freigegeben wird nur, was man
  gesehen hat.
- **Hochladen als Base64 in JSON** (höchstens 21 MiB je Anfrage): dieselben CSRF-Regeln wie alle Änderungen.
- **`Cache-Control: max-age=86400`** statt ein Jahr unveränderlich, sonst käme „Ersetzen“ nicht an.
- **Rechtegrenze:** Ein Bild, das in einem Newsletter steckt, den die Person nicht bearbeiten darf, kann sie weder
  ersetzen noch zurückholen noch löschen (Verwaltung und Assistent; sonst änderte sie fremde Mails mit). Ansehen,
  Link kopieren und Beschreibung ändern bleiben möglich.


## 2026-12-20 – Seitenleiste einklappbar, Entwurf ohne Breitendeckel (Karte 9C68877E)

- **Entscheidung:** Ab 1024 px klappt die Seitenleiste auf einen Streifen mit Symbolen ein (64 px): Knopf oben
  links oder ⌘B bzw. Strg+B, gemerkt je Browser. Vorbild ist die Sidebar von shadcn-svelte (Zustand, Symbolleiste,
  Tooltip, Tastenkürzel), gebaut in der vorhandenen Hülle. Die erzeugten Bausteine wurden nicht übernommen: Sie
  brächten eine zweite Handy-Schublade mit und rund 25 Dateien. Die Kundenauswahl gibt es nur ausgeklappt; der
  Symbolknopf klappt auf und setzt den Fokus darauf. Der aktive Kunde steht dann in der Kopfleiste.
- **Entwurf und Versand** (`.page-columns`, ab 1280 px) haben keinen Breitendeckel mehr; Listen und Formulare
  behalten ihn, damit Zeilen lesbar bleiben.
- **Grund:** Lino 20.12.: „Seitenleiste soll einklappbar sein“, „Breite wird zu wenig genutzt“.

## 2026-12-20 – Ein Tag ist ein Empfängerfilter, gleich welcher Herkunft (Karte 5D74036B)

Lino 20.12.: „Natürlich sollen die Zählen. Tags = Filterung für die Empfänger“. Ersetzt die Empfänger-Regel aus
„Versand an einen Tag“ (18.12.) und die Folge in „Mailchimp-Import übernimmt Tags“ (20.12.).

- **Empfänger je Tag:** Tag an der Person **und** (Newsletter des Versands abonniert **oder** eigene, nicht
  zurückgenommene Eintragung); nie dauerhaft Ausgeschlossene. **Grund:** Abonnenten haben in den Newsletter
  eingewilligt, der Tag grenzt nur ein. Ohne Abo gilt unverändert allein die Vormerk-Einwilligung.
- **Fußzeile:** Nur über das Abo erreicht → Newsletter-Fußzeile mit „Abmelden“, Tag ungenannt. Mit eigener Eintragung →
  „Austragen“ wie bisher. **Grund:** Importierte haben sich nicht „eingetragen“, und nach „Abmelden“ darf nichts mehr
  kommen.
- **Austragen** entfernt jetzt alle Tags der Mail, über die sie die Person erreichen würde (bei Abonnenten auch
  importierte und von Hand gesetzte). **Grund:** Sonst käme dieselbe Mail über den zweiten Tag wieder.
- **Vorschau und Test-Mail** zeigen die Newsletter-Fußzeile, sobald jemand nur über das Abo erreicht wird.
- **Keine Migration:** nur die Auswahl ändert sich, Bestandsdaten zählen sofort; ein älteres Abbild liest dasselbe.
- **Offen (Nachtrag 20.12. 19:12, eigener Schritt nach dem Release):** „ohne Tag“, Vormerk-Liste als eigener,
  benannter Empfängerkreis.


## 2026-12-20 – Aus Kunden werden Newsletter (Konzept, wartet auf Linos Ja)

Vorgabe (Lino, 19:24 und 19:27): getrennt wird nach Newsletter, Newsletter lassen sich gruppieren, Rechte laufen über
Gruppen; jeder Newsletter hat seine eigene Adressliste, keine globale. Konzept: `docs/konzept/newsletter-list.md`.

- **Vorschlag:** Der Kunden-Datensatz wird eins zu eins der Newsletter (keine Adresse wird kopiert, Links und
  Schlüssel bleiben). Grund: Die Trennung nach Kunde ist bereits genau die Trennung, die ein Newsletter braucht.
- **Vorschlag:** Gruppen in einer Ebene nur für Ordnung und Zugriff; Rechte als einmal definierte Rollen je Newsletter
  oder Gruppe. Verworfen: verschachtelte Gruppen (nicht mehr durchschaubar), gemeinsame Adressliste (Vorgabe).
- **Löst nach dem Ja ab:** die eigene Mail für Vorgemerkte und die Bestätigung je Liste samt „von allen abmelden“
  (Einträge vom 10.12. und 17.12.). Bis dahin gelten diese weiter.
- **Bis zum Ja nicht gebaut:** neue Funktionen rund um „Kunde“; Tags als Empfänger-Filter laufen weiter.

## 2026-12-20 – Formulare und Adressen: Nachtrag zum Newsletter-Konzept (Karte 0192E472)

Vorgabe (Lino, 20:10): Formular auch ohne Tag; je Eintragung sichtbar, über welches Formular sie kam; je Newsletter nur
eine Bestätigung, nie eine für einen Tag; Notizen je Adresse. Gebaut wird auf Karte 2C527233.

- **Vorschlag:** Keine zweite Mail, solange der Bestätigungslink gilt (7 Tage); nach Ablauf schickt eine neue Anmeldung
  wieder eine. **Verworfen:** nie wieder eine Mail, weil eine verlorene Mail die Adresse dauerhaft aussperren würde.
- **Vorschlag:** Anmeldeverlauf behält den Formularnamen, auch wenn das Formular gelöscht wird; Notizen gehören zum
  Eintrag im Newsletter, nicht zur Adresse über alle Newsletter.
- **Lino (Review 0FA3476B, 20.12. 20:23):** Das „Vormerken“ war nie in Verwendung. Es entfällt mit dem Umbau, ohne
  Übergang; `preregister` entfällt. Die Umstellung bricht ab, falls doch jemand nur vorgemerkt ist. Fragen 1–4 und 6–9
  sind offen.
- **Lino (Review 6193FF62, 20.12. 20:28):** Mail-Vorlagen angenommen; Bau getrennt, je Newsletter und Tag, ohne
  Kunden-Ebene und ohne Vormerk-Mail. Frage 8 des Newsletter-Konzepts gilt damit nicht als beantwortet.

## 2026-12-20 – Konzept Newsletter angenommen (Review 3971B71F, Lino 20:36)

Angenommen ohne Kommentar, also alle Empfehlungen (Fragen 1–4 und 6–9; Frage 5: Vormerken war nie in Verwendung).
Der Umbau wird in Schritten gebaut; Schritt 1 und 2 auf Karte 3BAF0BDA. Die Einträge oben zum Konzept gelten damit.

## 2026-12-20 – Zustell-Analyse: IMAP zuerst, POP3 nur als Rückfall (Karte FBE7AD78)

- **Entscheidung:** Der Abruf der Rückläufer läuft über IMAP (vorgewählt, Posteingang und Spam-Ordner). POP3 ist die
  zweite Wahl für Anbieter ohne IMAP; das Programm wechselt nie von selbst. Ersetzt „POP3“ aus dem Eintrag vom 18.12.
  Vorgabe Lino 3.12.: „bevorzugt IMAP, POP3 als Rückfall“.
- **Grund:** IMAP sieht auch Rückläufer im Spam-Ordner. Mailpit kann kein IMAP; die Tests bekommen dafür eine
  Server-Attrappe (kein weiterer Testserver, Leitplanke „nur Mocks und Mailpit“).
- **Entscheidung:** „Spam“ nennt die Seite nur, wenn die Antwort des Mailservers es ausdrücklich sagt. Jede andere
  unbekannte Ablehnung heißt „Abgelehnt, Grund nicht erkannt“. **Grund:** Ein geratener Grund beantwortet das „warum“
  falsch.
- **Entscheidung:** Die Anmeldung am Abruf-Postfach wird ein Schritt in „Verbindung testen“ (Karte 535C313E); nur die
  Probe, die eine Mail schickt, bekommt einen eigenen Knopf. **Grund:** kein zweiter Prüfknopf für dieselbe Anmeldung.

## 2026-12-20 – Ein Standard-Mailserver, Zuweisung je Newsletter (Karte 9BF35111, Lino 22:04)

Vorgabe (Lino, Antwort auf die Frage nach dem Rückweg beim Globalstellen): „Gibt ja keine Kunden mehr. Es soll nur noch
einen Standard geben und dann die die man pro Newsletter zuweisen kann“. „Newsletter“ ist dabei der heutige Kunde
(Konzept `newsletter-list.md`: der Kunden-Datensatz wird der Newsletter).

- **Entscheidung:** Jeder Mailserver gehört der Installation. Es gibt kein „eigener / für mehrere Kunden“, keine
  Freigabe je Kunde und keinen eigenen Absender je Kunde mehr. Anlegen, Ändern, Löschen und den Standard wählen darf
  nur, wer alle Newsletter verwaltet. **Ersetzt** die Einträge vom 20.12. „Gemeinsame Mailserver für mehrere Kunden“
  (Freigabe, eigener Absender, Standard je Kunde) und „Eigener Mailserver wird nachträglich gemeinsam“ samt dessen
  „kein Rückweg“: Es gibt nichts mehr umzustellen.
- **Entscheidung:** Genau ein Standard für die ganze Installation. Je Newsletter lässt sich ein anderer Server
  zuweisen; ohne Zuweisung gilt der Standard. Die Zuweisung ändert, wer dort `mailserver.verwalten` hat.
  **Grund:** Vorgabe; ein neuer Newsletter verschickt sofort, ohne eigenen Server.
- **Entscheidung:** Im Entwurf entfällt die Auswahl „Versenden über“. Ein Entwurf verschickt über den Server seines
  Newsletters; eine neue Zuweisung stellt offene Entwürfe um (dann braucht es eine neue Test-Mail). Freigegebene
  Versände behalten den geprüften Server. **Grund:** Den Server zu wählen gibt es so genau einmal.
- **Entscheidung (Umstellung, Migration 0057):** Nichts verschickt danach anders als vorher. Standard der
  Installation wird der Server, über den der erste Kunde (kleinste Nummer) bisher verschickt hat; jeder andere Kunde,
  der über einen anderen Server verschickt hat, bekommt diesen als Zuweisung. Ein eigener Absender eines Kunden auf
  einem gemeinsamen Server wird ein eigener Eintrag mit denselben Zugangsdaten und diesem Absender
  („Bezeichnung – Kunde“), weil es Absender je Kunde nicht mehr gibt. Ein Kunde ohne jeden Server verschickt danach
  über den Standard.
- **Rückweg:** Nur hinzufügen (expand); alte Spalten und `mailserver_customers` bleiben bis zum Aufräumen. Das vorige
  Abbild läuft weiter und sieht alle Server als gemeinsam; einen eigenen Server anlegen geht dort nicht mehr.

## 2026-12-20 – Schutz vor automatischen Anmeldungen mit dem Torwache-Kern (Karte C613767C)

- **Entscheidung:** Der Schutz ist ein Modul aus dem Kern von Torwache (Crate `verification`, fester Git-Stand), kein
  eigener Dienst. Je Kunde unter „Einstellungen“ einschaltbar, dann je Eingangsweg: Anmeldeseite unter der
  Systemadresse, Anmeldeseite unter der eigenen Domain, Formulare auf der Website. Jeder Weg eines Kunden ist eine
  Einbindung des Kerns (`c<id>-<weg>`); dieselben Schalter und Zahlen per MCP (`signup_protection`,
  `signup_protection_save`). **Grund:** Lino 20.12. 21:33/21:39 („Torwache als Modul im Newsletter System“); der Kern
  entscheidet, zählt und summiert, das Programm hält nur Zeilen (keine zweite Rechnung).
- **Entscheidung:** Schlüssel der Aufgaben zufällig je Installation (Tabelle `einstellungen`), die Prüf-Geheimnisse je
  Weg daraus abgeleitet; benutzte Aufgaben, Zahlen und Schalter in eigenen Tabellen (Migration 0042). **Grund:** Mehrere
  Repliken teilen die Datenbank; nichts davon verlässt das Programm.
- **Entscheidung:** Ist der Schutz für Formulare an, ersetzt er im Formular-Code Cloudflare Turnstile; der Code muss dann
  neu eingefügt werden (Hinweis in der Karte). Die PHP-Bibliothek (Server der Website) bleibt bei Turnstile: dort
  rechnet kein Browser des Lesers für uns. **Grund:** Zwei Prüfungen im selben Formular wären zwei Lösungen für ein
  Problem. Ob Turnstile ganz entfällt, entscheidet Lino (Review an der Karte).
- **Entscheidung:** Ein Weg, der aus ist, verlangt keine Aufgabe und zählt jede Anmeldung als angenommen; ohne eigene
  Domain bzw. ohne eingetragene Website heißt der Weg „noch nicht eingerichtet“. **Grund:** Torwache-Entscheidung
  „ausgeschaltete Einbindung“: niemand bleibt an einem ausgeschalteten Weg hängen, die Statistik zeigt ihn trotzdem.

## 2026-12-20 – Person ohne Einladungsmail, Zugang zurücksetzen (Karte A47DE3A2)

- **Anlegen ohne Mail:** Wer Personen verwalten darf, wählt beim Anlegen „Per E-Mail schicken“ ab und bekommt den
  Link angezeigt. Dasselbe später auf der Seite der Person („Link zum Weitergeben anzeigen“), nur solange die Person nie
  eingerichtet und nie angemeldet war; für sich selbst gibt es das nicht. Wer alle Kunden verwaltet, bekommt nur von
  Personen mit demselben Recht einen Link. **Grund:** Der Link ist ein Zugang; wer ihn hat, richtet das Konto ein.
- **Assistent zeigt nie einen Link.** `person_create` legt an und schickt höchstens die Mail; `person_access` mit
  `reset_access` schickt den Link an die Adresse der Person. **Grund:** Ein Link im Chat wäre ein Zugang im Verlauf.
- **Zurücksetzen = neuer Link mit Merker** (`setup_links.replaces_access`). Bis zur Benutzung gilt der alte Zugang; wird
  der Link benutzt, entfallen Passwort und alle Passkeys außer dem neuen, offene Anmeldungen enden. **Verworfen:** den
  Zugang sofort löschen, dann wäre die Person bei verlorener Mail ausgesperrt.
- **Ehrliche Meldung:** Das Anlegen mit Mail und der Link schicken warten auf den Mailserver und melden, wenn die Mail
  nicht rausging (502 bzw. `mail_sent: false`); die Person ist dann trotzdem angelegt.
- **Die Bestätigung der Mail-Rückfrage bleibt:** Nur das Anlegen ohne Mail braucht keine, es geht ja keine Mail raus.


## 2026-12-20 – Mehrfachauswahl bei den Entwürfen: Löschen und Zuweisen, ein Baustein (Karte 706E4407)

- **Entschieden (Lino, 20.12. 12:59):** Neu nur bei den Entwürfen: abhaken, dann „Löschen“ und (für wer alle Kunden
  verwaltet) „Anderem Kunden zuweisen“. Versände, Protokoll, Tags und Personen bekommen keine Auswahl. Auswahlleiste,
  Haken und „Alle auswählen“ sind ein Baustein (`SelectionBar`, `SelectableCard`, `Selection`) für Empfänger und
  Entwürfe; es gibt keinen Modus „Auswählen“.
- **Ein Weg zum Löschen:** `Store::delete_drafts` für Oberfläche (`POST /verwaltung/api/drafts/delete`), einzelnen
  Entwurf und Assistent (`draft_delete`). Ohne Bestätigung passiert nichts. Es löscht nur, was noch Entwurf ist;
  Freigegebene und Verschickte bleiben und werden in der Meldung genannt. Recht: wer den Entwurf bearbeiten darf.
- **Entwürfe an einen Tag** löscht nur, wer das Recht zum Bearbeiten für alle Newsletter hat (wie das Bearbeiten
  selbst); sonst wird nichts gelöscht und die Meldung sagt warum. Solche Entwürfe haben für andere keinen Haken.
- **Schon gelöschte oder nicht erreichbare Nummern** zählen als „nicht mehr da“ und stoppen die anderen nicht
  (Oberfläche, zweiter Reiter); der Assistent bekommt wie bei allen Werkzeugen „gibt es nicht“ und es wird nichts gelöscht.
- **Die Leiste klebt bei 68 px,** unter der 60 px hohen Kopfzeile (vorher 8 px: sie rutschte dahinter).
- **Bilder** liegen an der Karte, nicht im Repo (`make draft-selection-images`).

## 2026-12-20 – Protokoll als eigene Seite (Karte D39D6B66)

- **Ein Ort:** eigener Menüpunkt „Protokoll“ unter „Verwaltung“ (Recht `benutzer.verwalten`). Der Reiter in „Personen &
  Rechte“ ist weg, `/personen/protokoll` leitet weiter.
- **Ein Katalog** (`src/audit.rs`): jede Aktion mit Bereich und deutschem Satz. Seite, Seite je Person und Assistent
  nehmen die Texte von dort. Eine neue Aktion ohne Katalog-Zeile fällt im Test und im Debug-Lauf auf.
- **Kein eigener Kunden-Filter:** Das Protokoll zeigt immer den in der Leiste gewählten Kunden, wie jede andere Seite.
  **Verworfen:** ein zweiter Umschalter im Filter (Abweichung vom Konzept), er wäre derselbe Weg doppelt.
- **Filterleiste** von „Empfänger“ und „Protokoll“ ist ein Baustein (`FilterBar.svelte`); die Auswahl steht in der
  Adresse.
- **Keine Empfänger-Adressen beim Lesen:** Gespeicherte Zeilen bleiben, wie sie sind; beim Anzeigen wird die Adresse
  entfernt, der Verweis „Empfänger ansehen“ führt zur Person.
- **Schnittstelle** `GET /verwaltung/api/audit-log` (ersetzt `…/protokoll`), Werkzeug `audit_log` mit denselben Filtern.

## 2026-12-20 – Tag-Liste: schmale Liste, „Noch niemand“ statt „0 Personen“ (Karte 7E084740)
- **Entscheidung:** Die Tag-Liste ist höchstens 880 px breit, die Spalte heißt „Personen“, und ein Tag ohne Personen zeigt
  grau „Noch niemand“ ohne Link. Nur diese Liste ändert sich; die Zähler in Filtern und Dialogen bleiben.
- **Grund:** Auf breiten Bildschirmen lagen Name, Zahl und „Bearbeiten“ weit auseinander; ein Link auf eine leere Liste
  führt ins Leere. Lino hat den Vorschlag am 20.12. angenommen.

## 2026-12-21 – Übersicht mit drei Diagrammen: eine Quelle, Warnungen als feste Zeile oben (Karte BB3B43B3, Bau 8)

- **Entschieden (Lino, 20.12., Konzepte `overview-charts.md` und `overview-widgets.md`):** Die Übersicht zeigt oben eine
  Zeile mit den Warnungen, darunter die Zahlen von heute, drei Diagramme (Angemeldete Empfänger, Anmeldungen und
  Abmeldungen, Letzte Versände) und „Letzter Versand“. Ein Klick auf ein Diagramm öffnet die Großansicht mit genauen
  Zahlen beim Darüberfahren oder mit den Pfeiltasten und einer Tabelle mit denselben Zahlen. Der Standard passt am
  Rechner (1280 × 800) ohne Scrollen, auch in der breiteren Schrift der CI.
- **Ersetzt die Entscheidung von f-c4b59d57 (Warnungen unter dem Inhalt):** Damals stand die Warnung unten, damit beim Laden
  nichts springt. Jetzt gibt es die Zeile immer, auch im Platzhalter („Keine Hinweise“, bei Hinweisen „2 Hinweise: … ·
  Ansehen“); sie ist immer eine Zeile hoch, also verschiebt auch eine späte Warnung nichts. „Ansehen“ klappt die
  vollständigen Meldungen mit den Links auf.
- **Eine Quelle, ein Weg:** `GET /verwaltung/api/overview/series?range=30d|12m|all` rechnet in SQL aus `contacts`,
  `campaigns` und `deliveries`; es gibt keine neue Tabelle. Die Oberfläche und das MCP-Werkzeug `overview` lesen
  dieselbe Funktion (`verwaltung::overview`), die Zahlen oben (`counts`) kommen auch von dort. Ein E2E-Test vergleicht
  API, MCP und Tabelle der Oberfläche.
- **Wann jemand „angemeldet“ zählt:** Zu einem Stichtag zählt, wer bis dahin bestätigt und nicht abgemeldet war.
  Tage und Monate sind UTC. Es werden keine Nullen vor dem ersten Eintrag erfunden; vor dem ersten Eintrag fehlt die
  Linie (Leerzustand). „Bereinigt“, „unbestätigt“ und ohne Bestätigung zählen nie mit.
- **Wer was sieht:** Die Reihen der Versände nur mit `versand.lesen`; ohne das Recht gibt es die Kachel nicht und im
  MCP `sends: null`. Bei „Kunden“ mit Auswahl zählt nur, was im Umfang liegt (`Umfang::kontakte`, `Umfang::versaende`).
  Wer zu einem anderen Kunden verschoben wurde, fehlt in der Vergangenheit des alten Kunden.
- **Zeiträume:** 30 Tage (täglich) und 12 Monate (monatlich) schaltet der Knopf oben um; „Alles“ gibt es nur in der
  Großansicht (monatlich, ab dem ersten Eintrag).
- **Darstellung:** reines SVG ohne Bibliothek. Die Achse der Linie beginnt nicht bei 0 (und der Satz darunter sagt das),
  keine Füllung; Blau für Anmeldungen und Zugestellt, Orange für Abmeldungen und Gescheitert (hell `#257de0`/`#e0601c` (Orange auf Weiß mindestens 3 : 1; Abmeldungen zusätzlich schraffiert),
  dunkel `#338ced`/`#e76624`). Jedes Diagramm hat einen Text für Vorlesegeräte und die Tabelle in der Großansicht.
  Öffnungs- und Klickraten bleiben ungezählt.
- **Erstes Einrichten:** „Noch offen“ ist zunächst eine Zeile („4 Schritte“, bei fehlendem Mailserver mit dem Knopf
  „Mailserver einrichten“) mit „Alle anzeigen“ / „Zuklappen“. So bleiben Zahlen und die drei Diagramme bei 1280x800 ohne
  Scrollen im Blick; nur die unterste Zeile der leeren Kachel „Letzter Versand“ braucht dann noch bis zu 46 px inneres
  Scrollen. Aufgeklappt darf der Teil unter dem Kopf innen scrollen; die Seite selbst nie. Sobald alles eingerichtet ist,
  passt alles auf den Bildschirm. Das prüft `e2e/overview.mjs`. **Grund:** Entscheidung von Lino (21.12.) zu Befund B7.
- **Nachbesserung Runde 2:** Das Diagramm „Anmeldungen und Abmeldungen“ stapelt die Säulen (Anmeldungen unten, schraffierte
  Abmeldungen darüber), damit auch im 30-Tage-Standard erkennbare Säulen stehen. Die Zahl in der Hinweiszeile kommt aus dem
  Hinweis selbst, nicht aus der Kachel „Unzustellbar“; auf dem Handy steht nur „2 Hinweise“ mit Knopf, damit nichts mitten
  im Wort abgeschnitten wird. Der Punkt zwischen „Heute versendet“ und „Dauerhaft ausgeschlossen“ entfällt, wo beide
  untereinander stehen.
- **Nachbesserung Runde 3:** Ist die Hinweisliste aufgeklappt, steht in der Zeile oben nur „2 Hinweise“; die Einzelheiten
  stehen in der Liste und nicht doppelt. In der Tabelle der Großansicht bleibt jedes Datum auf dem Handy in einer Zeile
  („So., 22.11.2026“, bei den Versänden „19. Dez.“).
- **Bilder** liegen an der Karte, nicht im Repo (`make overview-images`).

## 2026-12-21 – Formular mit Tag bei bekannter Adresse: Info-Mail statt Bestätigung

- **Entscheidung (Lino 21.12.):** Wer den Newsletter schon bestätigt abonniert hat und sich über ein Formular mit Tag
  erneut einträgt, wartet nicht auf eine Bestätigung. Der Tag gilt sofort (Nachweis „ohne Bestätigung“, mit dem Text
  und der Version des Formulars), und eine kurze Info-Mail sagt „Sie sind bereits angemeldet“, bei neuem Tag mit dem
  Zusatz zum Tag. Wer abgemeldet, unbestätigt oder bereinigt ist oder den Tag selbst zurückgenommen hat, bekommt wie
  bisher die Bestätigungs-Mail.
- **Datenschutz:** Die Antwort des Formulars hängt nur von der Einstellung des Tags ab, nie von der Adresse („Danke!
  Bitte schauen Sie in Ihr Postfach.“, wo eine Bestätigung nötig ist). Nur die Mail verrät den Unterschied, und die geht
  an die Adresse selbst.
- **Missbrauch:** Höchstens eine Info-Mail je Adresse in 24 Stunden (`notify_log`, Art `already`). Der Tag wird auch
  dann gesetzt, wenn die Mail zurückgehalten wird.
- **Texte:** Die Info-Mail ist eine Systemmail unter „Mails an Leser“ (Art `already_subscribed`, Abschnitt System),
  mit Abmeldelink im Fuß. Platzhalter „Thema“ = Name des neuen Tags. Der Standardtext kennt zwei Fassungen (mit und
  ohne neuen Tag); ein eigener Text gilt für beide.
- **Anmeldung ohne Tag:** entschieden am 25.12., siehe „Info-Mail auch ohne Tag, abschaltbar“.

## 2026-12-21 – Umbau Schritt 1: Wortwahl, Umschalter, Seite „Newsletter“, Gruppen (Karte 3BAF0BDA)
- **Entscheidung:** In Oberfläche und MCP heißt es „Newsletter“, nicht „Kunde“. Die Seite liegt unter `/verwaltung/newsletter`
  (`/verwaltung/kunden` leitet weiter). Alte MCP-Werkzeugnamen und die Parameter `kunde`/`customer` gelten noch eine Version
  lang und werden beim Aufruf auf die neuen Namen umgelegt. Der Platzhalter `{{newsletter}}` gilt neben `{{kunde}}`. Der Name
  eines Newsletters und der Name seiner einzigen inneren Liste bleiben gleich.
- **Gruppen:** Newsletter-Gruppen sind eine Ebene tief und haben nur einen Namen (`newsletter_groups`, `mandanten.newsletter_group_id`,
  Migration 0060, nur Hinzufügen). Ein Newsletter ist in höchstens einer Gruppe; Löschen einer Gruppe löscht keinen Newsletter.
  Nur der Betreiber (alle Newsletter verwalten) legt an, benennt um, löscht und ordnet zu, in der Oberfläche und mit den
  MCP-Werkzeugen `newsletter_groups`, `newsletter_group_save`, `newsletter_group_assign`, `newsletter_group_delete`.
  Der Umschalter zeigt die Gruppen als Überschriften.
- **Keine Passkey-Bestätigung** für Gruppen in Schritt 1: Sie ändern keine Rechte und keinen Versand. Ab Schritt 2 (Gruppe
  als Ziel eines Zugangs) wird neu entschieden. Das Löschen fragt vorher und nennt die betroffenen Newsletter (MCP: Rückfrage mit Code).
- **Protokoll:** Anlegen, Umbenennen und Löschen einer Gruppe stehen beim ersten Newsletter, das Zuordnen beim betroffenen Newsletter.
- **Stilllegen und Löschen (Karte 2599BBF6) heißen jetzt** `newsletter_archive`, `newsletter_restore`, `newsletter_delete`,
  `newsletter_consent_proofs`, `newsletter_create`; die `customer_*`-Namen gelten als Alias. Auch `media_*`,
  `signup_protection*` und `audit_log` nehmen den Parameter `newsletter` statt `customer`. Ältere Protokollzeilen mit
  „Letzter Kunde entfernt“ werden weiter gelesen. Die HTTP-Pfade `…/customers/…` und deutsche Feldnamen bleiben bis zum
  Aufräum-Schritt (Schritt 5).

## 2026-12-20 – Abrufe je Medium (Karte 18296090)

- **Tabelle `media_fetches`** (Medium, Tag, Anzahl, Zeit des letzten Abrufs), nichts zur Person. Gezählt wird beim
  Ausliefern über `/media/…`, `/fotos/…` und die Website-Anbindung; die Vorschau der Verwaltung (`?v=`) und
  unbekannte Links zählen nicht. Der Tag ist der Berliner Tag. **Grund:** Der Link ist für alle gleich, es soll keine
  Öffnungsmessung werden (Konzept Medien, Frage 6).
- **Zählen bremst die Auslieferung nicht aus:** ein Fehler beim Zählen wird nur protokolliert.
- **Speicheranzeige und Speichergrenze bleiben aus Medien 2 draußen,** bis der Umbau „Aus Kunden werden Newsletter“
  gemergt ist (Lino 20.12. 20:36); sie werden dann je Newsletter gebaut, nicht je Kunde.

## 2026-12-20 – Newsletter stilllegen und endgültig löschen (Karte 2599BBF6)

- **Entscheidung:** Zwei Wege, beide nur für Betreiber: „Stilllegen“ (umkehrbar, nichts geht verloren) und „Endgültig
  löschen“ mit Download der Einwilligungsnachweise davor, ohne Wartezeit. Löschen geht direkt aus einem aktiven
  Newsletter; ein vorheriges Stilllegen ist nicht nötig. **Grund:** Lino 20.12.: ein Weg weniger, derselbe Schutz durch
  Namen tippen, Häkchen und Mailbestätigung. Beim Löschen werden Versände zuerst angehalten; läuft noch eine Mail,
  bricht das Löschen mit einer Meldung ab.
- **Der erste Newsletter bleibt.** Er trägt Anmelde- und Einladungsmails; Stilllegen und Löschen sind für ihn gesperrt.
- **Ein Löschpfad:** `removal::wipe_customer` räumt für „Newsletter löschen“ und den bestehenden Löschpfad gleich auf;
  Personen, die nur hier waren, gehen mit.
- **Namen:** Oberfläche und Assistent sagen „Newsletter“, Schnittstellen und Tabellen heißen vorerst weiter
  `customers/…`/`mandanten` (Umbenennung läuft getrennt, Karte f-1a2cc269).

## 2026-12-21 – Mails an Leser: Systemmail und Bestätigungsseiten (Karte 336C5489, Bau 19)

- **Eine Tabelle, ein Editor:** „Neuer Abmelde-Link“ und die vier Seiten („Bitte bestätigen“, „Anmeldung bestätigt“,
  „Abgemeldet“, „Link abgelaufen“) sind weitere Arten (`kind`) in `signup_mails`, mit denselben Schritten
  (Entwurf, Prüfen, Übernehmen, Zurück auf Standard, Versionen). Mails und Seiten entstehen im selben Mail-Editor
  aus Bausteinen (`mail_blocks`). Die Seite „Anmelde-Mails“ heißt jetzt „Mails an Leser“ (`/mails-an-leser`) mit den
  Abschnitten Anmeldung, Systemmails und Seiten.
- **Seiten haben kein HTML:** Sie laufen im Rahmen der Leserseite (Absender, Farben, Impressum, Datenschutz) unter
  einer CSP ohne Inline-Stile. `mail_blocks::render_page` erzeugt deshalb HTML nur mit Klassen; Bilder laden über
  ihren Link. Die Überschrift einer Seite steht im Feld „Überschrift“ (Spalte `subject`).
- **Prüfschritt bei Seiten ist die Vorschau** statt einer Test-Mail: Die Vorschau zeigt die echte Leserseite im
  Rahmen (Handy und Rechner). „Übernehmen“ speichert, markiert geprüft und übernimmt in einem Schritt.
- **Pflicht-Links sperren:** Fehlt der Bestätigungs- oder Abmeldelink, sind Test-Mail und Übernehmen gesperrt; die
  Meldung sagt, was fehlt. Der Server lehnt solche Stände zusätzlich ab.
- **„Bitte bestätigen“ ist die Seite direkt nach dem Eintragen.** Wählt jemand mehrere Newsletter auf einmal, gilt ein
  fester Text, weil die Seite dann zu keinem einzelnen Newsletter gehört.
- **Neuer Abmelde-Link:** Bei mehreren Newslettern eines Kunden nimmt die Mail den Text des ersten Newsletters.
- **„Zur Anmeldung“ auf „Link abgelaufen“** zeigt mit `{{signup_link}}` auf die Anmeldeseite des Kunden (absolute
  Adresse). „Sie sind jetzt auch von allen anderen Newslettern abgemeldet“ bleibt ein fester Satz.
- **Weg A (Website-SDK)** bleibt unberührt: Dort zeigt die Website des Kunden ihre eigenen Seiten.
- **Migrationen** 0047 (Anmelde-Mails, PR #181) und 0051 (Bausteine je Mail und Seite, Abstand zu den Nummern der parallelen Zweige) wegen gleicher Nummern auf parallelen
  Zweigen neu nummeriert. `frist_tage` fällt aus `/api/einstellungen` weg, die Seiten bringen die Gültigkeit selbst.
- **„Sie sind angemeldet“ ohne Satz zur Willkommens-Mail:** Die Willkommens-Mail lässt sich abschalten; ein fester
  Satz „Zur Begrüßung haben wir Ihnen eine E-Mail geschickt“ wäre dann falsch. Wer ihn will, schreibt ihn in die Seite.
- **Frühere Fassungen auch für Systemmail und Seiten:** Eine Fassung behält ihre Bausteine; „Zurückholen“ setzt sie
  wieder in den Editor. Bei Seiten gibt es keine Test-Mail, die Hinweise sagen dort nur „Übernehmen“.
- **Schalter „Bestätigungs-Mail“** betrifft nur Bestätigungs- und Willkommens-Mail; nur diese tragen in der Liste
  „geht gerade nicht raus“. Systemmail und Seiten bleiben unberührt.
- **Bausteine in Entwürfen gehören zu PR #189.** Dieser Zweig übernimmt aus dem Mail-Editor nur Oberfläche,
  Bausteine und Vorschau; die Bausteine je Newsletter-Entwurf (Migration 0058, Speichern, Test) kommen mit #189 und #214.

## 2026-12-21 – Empfänger-Vorschau im Entwurf (Karte 870B3BA2)

- **Eine Bedingung für alles:** `versand::audience_condition` entscheidet, wer einen Entwurf bekommt. Zählung,
  Vorschau („Geht an N“, „Nicht dabei“), Empfängerliste (`campaign=<Nr>`), Assistent (`check_draft`, `contacts`) und
  Freigabe (`recipient_condition`) bauen darauf auf. Die Zahl im Entwurf ist die Zahl der Sendungen, kein zweiter Weg.
- **Gründe für „Nicht dabei“** (je Person genau einer, in dieser Reihenfolge): dauerhaft unzustellbar, abgemeldet
  (Person oder dieser Newsletter), Anmeldung unbestätigt, sonst „Newsletter nicht abonniert“ (mit Tags: „Tag nur von
  Hand gesetzt“). Bei Tags zählen nur Personen mit den Tags; ohne Tag alle Personen des Kunden. **Grund:** ein
  Grund je Person, damit die Zahlen zusammen die Menge der Nicht-Dabei ergeben.
- **Liste:** Filter `campaign` und `campaign_part=included|excluded` gelten in Liste, CSV, Sammelaktionen und
  Assistent. Ein schon freigegebener Versand zeigt, wer eine Mail bekam (Sendungen), nicht die heutige Auswahl.
  Wer Entwürfe, aber keine Empfänger lesen darf, sieht Zahl und Gründe, aber keinen Link und keine Liste.
- **„Liste ansehen“ speichert zuerst** (`autosave.flush`), damit die Liste zur Auswahl auf dem Bildschirm passt.
- **`check_draft`** nennt zusätzlich Zahl, Gründe und eine Stichprobe von fünf Adressen (nur mit Leserecht für
  Empfänger); die Spam-Einschätzung bleibt unverändert im selben Ergebnis.

## 2026-12-21 – Drei Fächer für die Tags im Entwurf (Karte 120147AB)

- **Fächer wie auf „Empfänger“:** „Muss alle haben“ (`all`), „Muss mindestens einen haben“ (`any`), „Darf keinen
  haben“ (`none`). `campaign_tags.bucket` (Migration 0054) hält das Fach; oder wird „mindestens einer“, und wird
  „alle“, ohne Bedeutungsänderung. **Grund:** Konzept 8, Frage 2; die Regel steht einmal in `versand::audience_condition`.
- **Alte Speicherung bleibt gültig:** Ein Tag im Fach „mindestens einer“ steht weiter nur in `campaigns.tag_id`, mehrere
  oder andere Fächer in `campaign_tags` mit `tag_id = 0`. Der Fingerabdruck der Entwurfs (`fingerprint`) schreibt Wahlen,
  die die alten Spalten ausdrücken konnten, wie bisher; schon getestete Entwürfe bleiben getestet. **Rückweg:** Ein
  älteres Abbild liest „keiner davon“ als „oder“; Entwürfe mit diesem Fach vor einem Rückschritt prüfen.
- **Nur „keiner davon“:** alle Abonnenten, außer wer einen dieser Tags trägt. Wer ihn trägt, gehört nicht zur Auswahl
  und taucht deshalb auch nicht unter „Nicht dabei“ auf.
- **Schnittstellen:** `tags_all`, `tags_any`, `tags_none` (Verwaltung und Assistent); `tags` mit `tag_match` gilt weiter
  und wird „mindestens einer“ oder „alle“. Beides zusammen wird abgewiesen. Die Sätze („mit dem Tag …, ohne den Tag …“)
  kommen vom Server (`audience_sentence`, `tags_label`), die Oberfläche baut keine eigenen.
- **„Austragen“** nimmt nur Tags aus den ersten beiden Fächern (`campaign_tags.bucket <> 'none'`); wer einen
  ausgeschlossenen Tag trägt, bekommt die Mail nicht und hat dort nichts zum Austragen.
- **Auswahl im Entwurf:** Haken je Tag wie bisher; ein ausgewählter Tag hat darunter ein Auswahlfeld mit dem Fach
  (Start: „Muss mindestens einen haben“). Ein Tag steht in genau einem Fach.

## 2026-12-20 – Regeltest für ändernde Aktionen, Anmeldungen im Protokoll (Karte 5F5BE8B7)

- **Regel:** Der Routen-Test (`jede_route_genau_ein_recht`) zählt bei jeder ändernden Kundenroute die Protokollzeilen:
  eine Zeile, außer die Route ändert nichts (Vorschau) oder ihre Aktion hängt an einem eigenen Test, der sie benennt
  (`OHNE_AENDERUNG_HIER`). Eine neue ändernde Route ohne Zeile fällt damit sofort auf.
- **Anmeldungen** sind ein eigener Bereich „Anmeldungen“ im Katalog: angemeldet (mit Gerät), abgemeldet, Gerät
  abgemeldet, alle anderen abgemeldet, Anmeldung fehlgeschlagen (mit Weg: Passkey, Passwort, Code, Bestätigung).
  Je Kunde der Person eine Zeile.
- **Keine Adresse des Besuchers** im Protokoll, auch nicht in den Einzelheiten. **Unbekannte Adressen** und unbekannte
  Passkeys schreiben nichts: sie gehören keinem Kunden, und ein Angreifer könnte sonst das Protokoll füllen.
- **Fehlversuche** laufen unter dem Handelnden „Nicht angemeldet“ (`actor = visitor`), mit der Person als Objekt, nicht
  als Handelnde: sie hat sich nicht angemeldet.
- **Offen:** Anmeldungen des Assistenten (OAuth-Weg) und erneute Bestätigung schreiben noch keine Zeile.

## 2026-12-21 – Nachtrag aus der Abnahme: Newsletter stilllegen/löschen (Karte 2599BBF6)

- **Entscheidung:** Auf der Seite, in ihren Meldungen und in den Titeln der Werkzeuge zum Anlegen, Umbenennen,
  Stilllegen und Löschen steht nur noch „Newsletter“. Die Namen `customer_*`, `/customers/…` und die Tabelle
  `mandanten` bleiben (Umbenennung der Namen im Code gehört zur Karte der Umbenennung). Beim schon stillgelegten
  Newsletter entfällt „Stilllegen“ im Löschfenster. „Endgültig löschen“ bleibt gesperrt, solange Mails unterwegs sind
  (Browser-Test mit einer Auslieferung im Zustand „sending“). Das Konzept `docs/konzept/customers-users.md` liegt
  jetzt auf `main`, die PDF nur an der Karte (8,5 MB). „Von allen Geräten abmelden“ bleibt bei Personen „noch nicht
  eingerichtet“ sichtbar (Nit der Abnahme, nicht umgesetzt): Die Meldung danach ist harmlos, ein Ausblenden hätte
  den Ablauf in `e2e/assign.mjs` und die Regeln je Zustand der Person berührt.
- **Grund:** Abnahme f-d6236b55 (Befunde 1–4, 7).

## 2026-12-21 – Verlauf am Objekt, Tabelle, Aufbewahrung (Karte 2B753129)

- **Verlauf ansehen:** ein Baustein (`ObjectHistory.svelte`) zeigt „Zuletzt geändert von … · Verlauf ansehen“ an
  Entwurf, Empfänger, Person, Tag, Formular und Mailserver, nur mit dem Recht für das Protokoll. Der Link ist das
  Protokoll mit Objektfilter und „Zurück“ zur Herkunft (nur Adressen im eigenen Pfad).
- **Tabelle:** nur über die Oberfläche (`GET …/audit-log/export`, CSV mit Semikolon), mit denselben Filtern und
  demselben Recht, höchstens 50 000 Zeilen, keine Empfänger-Adressen, Zellen mit `=`, `+`, `-`, `@` am Anfang
  bekommen ein Hochkomma.
- **Aufbewahrung:** zwei Jahre. Statt eines eigenen nächtlichen Jobs läuft das Aufräumen einmal je 24 Stunden in
  der vorhandenen Hintergrundschleife des Versands (`audit::purge`, 5000er-Pakete).
- **Prüfung der Aufbewahrung** als Datenbanktest (731 Tage alt wird gelöscht, 729 bleibt): die Schleife lässt sich im
  E2E-Prozess nicht auslösen.


## 2026-12-20 – Empfängerfilter nach der Abnahme (57365F12)

- **Entscheidung:** „Unzustellbar“ wählt man nur unter „Status“. Die Art „Zustellbarkeit“ steht nicht mehr in der Auswahl;
  `deliverable` bleibt für alte Links und den Assistenten, ein Chip mit „×“ zeigt es weiter an. **Grund:** Zwei Stellen
  für dasselbe Wort; die Nutzer sahen nicht, ob sie dasselbe bedeuten.
- **Entscheidung:** Der Chip in der Leiste liest sich wie der Satz („Tags: A und (B oder C), ohne D“). Bei „keine
  Treffer“ steht je Einschränkung, wie viele es ohne sie wären, mit Knopf zum Entfernen. **Grund:** Konzept 8
  (Bilder 8.1 und 8.3).
- **Entscheidung:** Nach Wahl oder Entfernen eines Tags bleibt der Fokus im selben Fach; das Fenster sitzt am Rechner oben
  und springt nicht mehr, wenn die Vorschlagsliste aufgeht. **Grund:** Sonst landete der nächste Tag still im Fach
  „Muss alle haben“.

## 2026-12-20 – Später bearbeiten: Nachbesserungen nach der Abnahme (Karte D3F4F627)

- **Entscheidung:** Der Knopf an einer Rechtegruppe heißt „Ändern“, das Fenster „Gruppe ändern“. **Grund:** Das Fenster
  ändert Name und Beschreibung; „Umbenennen“ versprach weniger, als der Knopf tut. Für den Namen des Newsletters
  bleibt „Umbenennen“, dort geht es nur um den Namen.
- **Entscheidung:** Der Assistent bekommt keine neuen Werkzeuge; `entwurf_speichern`, `test_mail_senden`, `fortsetzen`
  mit `release_code` und `draft_copy` sind jetzt durch End-zu-Ende-Tests belegt (`tests/e2e_teile/editability.rs`).
- **Offen, nicht in dieser Karte:** Kontaktgruppen lassen sich nur über den Assistenten ändern, nicht in der
  Oberfläche (Karte BD23868F).

## 2026-12-20 – Anmelde-Mails je Newsletter (Karte DD603CB1)

- **Nur eine Ebene:** Bestätigungs- und Willkommens-Mail gibt es je Newsletter, nicht je Tag (Lino 20.12., Frage 8).
  Tags lösen nie eine eigene Mail aus; Einträge über Tags bekommen die feste Standard-Bestätigung. Die alten
  Tag-Spalten `mail_betreff`/`mail_text` bleiben für den Rückweg in der Datenbank, werden aber nicht mehr gelesen.
- **Entwurf → Test-Mail → Übernehmen:** Eine Änderung gilt erst, wenn mit genau diesem Stand eine Test-Mail
  verschickt und dann „Übernehmen“ gedrückt wurde. Jede übernommene Fassung bleibt als Version erhalten.
- **Feste Teile** (Bestätigungslink, Abmeldelink, Fußzeile mit Absender, Impressum und Datenschutz) lassen sich
  nicht entfernen. Impressum und Datenschutz stehen jetzt auch in der Fußzeile jedes Newsletters.
- **Links in Test-Mails** zeigen auf die Systemadresse (`/test-mail`), nie auf die Kunden-Adresse: sie melden
  niemanden an und funktionieren auch, wenn der Kunde eine eigene Domain hat.
- **Schlichte Seite „Anmelde-Mails“** mit Textfeldern, bis der Entwurfs-Editor (A/B) auf `main` ist; dann wird nur
  das Textfeld getauscht. Der Formular-Dialog verlinkt nicht mehr auf einen eigenen Mail-Editor.
- **Frühere Fassungen** (Abnahme 21.12.): „Übernehmen“ und „Zurück auf Standard“ legen die bisherige eigene Fassung
  unter „Frühere Fassungen“ ab, „Zurück auf Standard“ und „Zurückholen“ auch eine offene Änderung; höchstens 30 je
  Mail. „Zurückholen“ setzt eine Fassung als Änderung in den Editor; Leser bekommen sie erst nach Test-Mail und
  „Übernehmen“. Dasselbe im Assistenten (`signup_mail_read` listet die Fassungen, `signup_mail_restore`).
- **Gleichzeitig geändert:** Der Editor schickt beim Speichern den geladenen Stand mit. Hat jemand anderes inzwischen
  gespeichert, fragt die Seite „Neu laden“ oder „Meine Fassung behalten“; ohne Stand (Assistent) wird gespeichert.
- **Hinweise im Editor:** Fehlen Impressum oder Datenschutzerklärung in den Einstellungen, sagt der Editor, was im Fuß
  fehlt. Ist die Bestätigungs-Mail des Newsletters aus, steht dort und in der Liste „geht gerade nicht raus“. Der
  Schalter „Bestätigungs-Mail“ in den Einstellungen verlinkt auf den Text der Mail.
- **Hilfetexte ohne Platzhalter-Codes:** Meldungen nennen den Bestätigungslink und die anderen Platzhalter mit Namen;
  nur das Beispiel für die HTML-Fassung zeigt den Code, weil er dort wörtlich in den Link gehört.

## 2026-12-21 – Fremde Mail in Bausteine umwandeln (Karte 06C0B994, Bau 12)

- **Prüfung je Baustein:** Ein erkannter Baustein (Überschrift, Text, Bild, Knopf, Trennlinie) wird nur genommen, wenn
  er dieselben sichtbaren Wörter und dieselben Links zeigt wie seine Stelle in der Mail und als Baustein gültig ist;
  sonst bleibt die Stelle unverändert als „HTML-Stück“ (neuer Baustein `html`). Grund: „Nichts geht verloren“ aus dem
  Konzept; Mailchimp-Platzhalter wie `*|UNSUB|*`, Sternchen im Text oder unbekannte Zeichennamen würden sonst still
  anders aussehen.
- **Was bleibt HTML-Stück:** Spalten nebeneinander, nummerierte Listen, versteckte Teile (Vorschautext), Bilder, die
  nicht aus „Medien“ stammen. Grund: Dafür gibt es (noch) keinen Baustein, der dasselbe zeigt; ein Bild von fremder
  Adresse in „Medien“ zu laden hieße fremde Adressen abrufen (siehe Regel zu `NEWSLETTER_FOTO_QUELLEN`).
- **Ausrichtung:** Eine Tabelle beginnt links, egal was die Zelle um sie sagt. Grund: So zeigen Mailprogramme
  Mailchimp-Vorlagen (die äußere Zelle ist zentriert, die Texte darin nicht).
- **Speichern:** Umwandeln speichert nur das aus den Bausteinen gebaute HTML und die Bausteine; Betreff und Textfassung
  bleiben, die Textfassung gilt weiter als selbst geschrieben. Grund: Umwandeln soll nichts still verändern; die
  Textfassung kann man danach selbst auf „automatisch“ stellen.
- **Ein Weg zum Speichern:** In der Verwaltung liefert `mail-blocks/convert` nur Vorher/Nachher; „Übernehmen“ setzt die
  Bausteine in den Mail-Editor, der sie wie jede Änderung speichert (automatisch, mit Rückgängig). Nur der Assistent
  speichert direkt (`draft_convert_blocks` mit `execute`). Grund: kein zweiter Speicherweg neben dem des Editors; so
  geht das Umwandeln auch an anderen Stellen des Editors (Systemmails, Bestätigungsseiten).
- **Ein HTML-Leser:** `src/html_read.rs` (aus der Spam-Einschätzung herausgezogen, um einen Baum mit Quellstellen
  erweitert) statt einer neuen Abhängigkeit. Grund: keine zweite Lösung; das Umwandeln braucht die Quellstellen, um
  HTML-Stücke Zeichen für Zeichen zu übernehmen.
- **Die eingefügte Mail bleibt als frühere Fassung:** Wird aus einer Mail ohne Bausteine eine mit Bausteinen (oder
  umgekehrt), bewahrt das Speichern den Stand davor immer auf, auch wenn dieselbe Person vor weniger als 2 Minuten
  gespeichert hat; der Assistent bewahrt ihn vor `execute` ebenso auf. Grund: „Rückgängig“ im Editor gilt nur bis zum
  Neuladen; unter „Frühere Fassungen“ kommt die eingefügte Mail auch später zurück.
- **Vergleich auf dem Handy:** Ist der Rahmen schmaler als 640 px, zeigt er die Mail ganz, verkleinert auf seine Breite,
  statt sie rechts abzuschneiden. Grund: Fremde Vorlagen haben oft feste Spaltenbreiten; im Vergleich soll man die ganze
  Mail sehen. Die Test-Mail selbst bleibt, wie die Vorlage sie baut.
- **Bilder einer eingefügten Mail im Editor:** Die Seite der Verwaltung erlaubt Bilder auch von https-Adressen (sonst gilt
  ihre Richtlinie unverändert; öffentliche Seiten bleiben bei eigenen Bildern). Grund: Nach „Übernehmen“ sahen die Bilder
  der fremden Mail im Baukasten kaputt aus, obwohl sie in der Mail erhalten sind; die Vorschau zeigte sie schon immer.
  Skripte, Stile und Abrufe bleiben auf die eigene Adresse beschränkt.
- **Nachher in der Gestaltung des Baukastens (Lino, 21.12.):** Texte und Links bleiben gleich; das Aussehen darf leicht
  abweichen, weil Schrift, Abstände und der weiße Kasten vom Baukasten kommen. Kein Angleichen an die alte Gestaltung.
  Der Dialog sagt das und nennt den Rückweg („Rückgängig“, „Frühere Fassungen“).
- **Bilder fremder Mails bleiben im HTML-Stück:** Das Programm ruft keine fremden Adressen ab, um Bilder zu prüfen (die
  Ausnahme für `NEWSLETTER_FOTO_QUELLEN` bleibt, wie sie ist). Der Dialog sagt, dass Bilder im HTML-Stück bleiben und im
  Editor zu sehen sind.
- **Hinweis unter „Text ändern“:** Seit Bau 5 auf `main` ist, öffnen eingefügte Mails in „Text ändern“; dort steht der Hinweis „In Bausteine umwandeln …“. Unter „HTML“ steht er nicht ein zweites Mal.

## 2026-12-21 – „Text ändern“ direkt in der Mail (Karte 51A9F673, Bau 5)

- **Nur Textstellen und Link-Ziele ändern sich, der Rest bleibt Byte für Byte:** Der Server liest die Mail einmal in
  Stellen (Text zwischen Tags, ohne Kopf, Stile, Skripte und Kommentare; `href` von Links) und schreibt nur diese
  Bereiche neu, maskiert (`src/text_edit.rs`). Darum geht es mit jedem HTML, auch aus Mailchimp. Eingetipptes HTML
  erscheint als Text; Link-Ziele nur `https://`, `http://`, `mailto:` oder `tel:`.
- **Die Mail läuft im Rahmen ohne Skripte, die Verwaltung liest nur mit:** Die markierte Mail kommt wie die Vorschau
  aus `vorschauen` (nur für die Person, die sie geöffnet hat), aber ohne `sandbox` in der Richtlinie und im Rahmen mit
  `allow-same-origin`, damit die Seite das Getippte lesen kann. Skripte bleiben aus (kein `allow-scripts`,
  `default-src 'none'`). Eine gewöhnliche Vorschau wird nie als änderbar ausgeliefert (Marke am Anfang).
- **Rechnen statt Speichern:** Öffnen und Übernehmen speichern nichts; die Seite speichert das Ergebnis wie jede
  andere Änderung (automatisches Speichern mit Fassungsprüfung, danach neue Test-Mail). Kein zweiter Speicherweg.
- **Textfassung zieht mit, wenn die Stelle dort wörtlich steht** (Leerraum zählt als ein Leerzeichen), sonst nennt die
  Seite sie. Gilt gleich für den Assistenten (`draft_text_replace`).
- **Assistent:** `draft_text_replace` nennt die Stelle mit ihren Worten; mehrdeutige oder fehlende Stellen werden
  abgelehnt, eine Stelle geht nicht über Hervorhebungen oder Links hinweg. `draft_read` kommt aus dem Baukasten
  (Karte 7B5355B7) und wird nicht doppelt gebaut.
- **Stellen mit Namen (Abnahme):** `draft_read` liefert bei HTML ohne Bausteine `places` mit Namen (`t0`, … für Texte,
  `l0`, … für Link-Ziele, in der Reihenfolge der Mail und mit derselben Zählung wie die Marken der Verwaltung).
  `draft_text_replace` nimmt statt `old` auch `place`; so ändert der Assistent genau eine von zwei gleichen Stellen
  (etwa zweimal „Mehr erfahren“). Ein Name gilt nur für die gerade gelesene Fassung; nach einer Änderung neu lesen.
- **Gesperrte Tasten sagen, warum (Abnahme):** Enter, Fett und Kursiv tun im Rahmen nichts; darüber steht dann der
  Grund (`role="status"`), bis wieder getippt wird: „Fett und Kursiv gehen unter „HTML““ bzw. „Ein Text bleibt ein
  Absatz“. Keine Leiste mit Fett und Kursiv (Konzept 6.2): Lino hat am 21.12. entschieden, dass die Sperre mit Hinweis bleibt
  („Fett und Kursiv gehen unter HTML“), damit fremde Mails Zeichen für Zeichen gleich bleiben. Der Hinweis steht
  auch im Text über der Mail, nicht erst nach einem Tastendruck. Der Hinweis zur Textfassung nennt sie bei ihrem Namen und führt
  mit „Zur Textfassung“ hin (in „Versand“ ab 1280 px, sonst unter der Mail).
- **Kein eigener Umschalter:** „Text ändern“ ist der Platz `textEdit` im Mail-Editor des Baukastens; Bau 5 geht erst
  nach ihm auf `main` (Brain 21.12.). Grund: jede Funktion gibt es nur einmal.
- **Nicht für Mails aus Bausteinen:** Deren HTML baut der Baukasten vor dem Versand neu; eine Änderung im HTML ginge
  dabei verloren. Die Seite bietet „Text ändern“ darum nur für Mails mit eigenem HTML an, und `draft_text_replace`
  lehnt Baustein-Mails ab (Texte darin ändert `entwurf_speichern` mit `blocks`).
- **`contenteditable="true"` statt `"plaintext-only"`:** Chromium zeigt bei `plaintext-only` Zeilenumbrüche und
  Einrückungen aus dem Quelltext, die Mail sähe beim Ändern anders aus als beim Empfang. Fett, Kursiv und eingefügte
  Formatierung blockt die Seite; Einfügen und Ziehen bringen nur den Text. Gelesen wird ohnehin nur der Text.
- **Der Rahmen ist so hoch wie die Mail:** keine leere Fläche darunter und keine zweite Bildlaufleiste, auch auf dem
  Handy; nach Eingaben und bei anderer Breite wird neu gemessen.

## 2026-12-21 – Empfänger löschen, Sperre als Prüfwert (Karte 0DF14C52)

- **Ein Löschpfad:** `removal::delete_contacts` für Liste, Seite des Empfängers und Assistent (`contact_delete`). Ohne
  Bestätigung passiert nichts (Oberfläche: Dialog mit Anzahl; Assistent: Probelauf, dann `confirm`). Weg sind
  Kontakt, Abos, Tags, Gruppen, Verlauf, Nachweise, offene Bestätigungen und Vormerkungen derselben Adresse. Berichte
  behalten Sendungen ohne Person und ohne Fehlertext (er nennt oft die Adresse); nie verschickte Sendungen gehen mit.
  Protokolleinträge zur Person verlieren ihren Bezug, der neue Eintrag nennt nur die Anzahl. **Grund:** Löschanfragen
  nach DSGVO; die Zahlen alter Versände bleiben stimmig.
- **Recht `kontakte.loeschen`** je Newsletter, bei bestehenden Kunden für Gruppen mit `gruppen.verwalten`, nicht für
  „Adresspflege“. Wer auch bei einem Newsletter ohne dieses Recht angemeldet ist, bleibt und wird genannt; ebenso, wer
  gerade eine Mail bekommt. **Grund:** Löschen wirkt über alle Newsletter des Kunden und ist nicht umkehrbar.
- **Sperre nur als SHA-256 von „Kunde:Adresse“** (Standard aus), je Kunde eigene Liste. Sie greift bei Anmeldung
  (Antwort wie immer, keine Mail), Vormerken, Import („übersprungen“) und Zuweisen (Vorschau nennt sie). Aufheben
  nur bewusst beim „Empfänger hinzufügen“ durch wer löschen darf, erst nach der Rückfrage zur Mail. **Grund:** Karte
  („nie still wieder freigegeben“); ein eigener Bildschirm für Sperren wäre eine zweite Stelle für dasselbe.
- **Kein Passkey-Schritt** wie bei Kunden oder Installation: Der Dialog mit Anzahl reicht wie beim Löschen von
  Entwürfen. **Grund:** Karte verlangt Sicherheitsabfrage mit Anzahl; Abmelden geht heute ebenso ohne.
- **Nach der Abnahme (Needs changes):** Die Sperre prüft auch „Adresse ändern“ und den Bestätigungs-Link eines
  Adresswechsels; gemeinsamer Prüfschritt `block_gate` für Hinzufügen und Adresse ändern. Löschen nach Filter schickt
  die im Dialog genannte Zahl mit (`count`); passen mehr, wird nichts gelöscht. „Löschen“ ist auf der Seite der Person
  die betonte Aktion, „Empfänger abmelden“ umrandet: das Endgültige wiegt schwerer als das Umkehrbare.
- **Notizen** (Karte f-52a053f2) hängen am Kontakt und gehen beim Löschen mit, sobald es sie gibt (Fremdschlüssel mit
  `ON DELETE CASCADE`); der Test `deleting_a_recipient_leaves_no_personal_trace…` findet jede neue Spalte mit der
  Adresse oder `contact_id`.

## 2026-12-21 – Übergangspfade der .env-Übernahme entfernt, Update nur ab v0.12.0 (Karte 6126F783)

- **Entschieden (Lino, 20.12. 22:41, Frage 2225BCA8):** „Ja, alle sind aktuell – aufräumen.“ Die einmalige Übernahme der
  alten `.env`-Werte in die Datenbank ist weg: Texte, Farbe, Einwilligungsstand, Rückmeldung, Prüfadressen, Mailserver,
  Website-Schlüssel und Schalter der Installation. Das Programm liest diese Variablen nicht mehr (keine Warnung, kein
  Abbruch bei ungültigem Wert). Es gelten nur noch Verwaltung und Datenbank.
- **Mindestversion belegt:** Der Übernahme-Code steht seit v0.3.0 im Programm (`git log -S`, `git tag --contains`), die Warnung
  „steht noch in der Umgebung“ seit v0.12.0. Veröffentlicht sind v0.1.0 bis v0.16.0; die Deploy-Stände auf dem Zweig `deploy`
  (deploy-0.13.0, deploy-0.14.0) liegen darüber. **Unterstützter Ausgangsstand ist v0.12.0**; ältere Installationen gehen
  zuerst auf v0.16.0. Den Stand der Server selbst konnte der Agent nicht prüfen (kein Zugang), Lino hat ihn bestätigt.
- **Keine Sperre in `update.sh`:** Die Mindestversion steht in README, Betriebshandbuch, Deploy-Anleitung und
  CHANGELOG. **Verworfen:** eine Prüfung im Skript, sie würde eine zweite Stelle mit der Versionsnummer pflegen.
- **Die Marker-Spalten bleiben** (`mandanten.env_uebernommen`, `angaben_uebernommen`, `website_uebernommen`,
  `newsletters.env_uebernommen`, Zeile `env_uebernommen` in `einstellungen`). **Grund:** Der Rückweg auf die vorige Fassung
  liest sie noch; eine spätere Fassung entfernt sie mit eigener Migration.
- **Der Schlüsselwechsel bleibt** (`NEWSLETTER_ENCRYPTION_KEY_OLD`, `stack.schluessel-alt.yaml`): Er ist eine Funktion, kein
  Übergangspfad. `DATABASE_URL(_FILE)` bleibt für Entwicklung und Tests; nur der Swarm-Rest `DATABASE_URL_SECRET` ist weg.
- **Frische Installation** braucht die Übernahme nicht: Der Abgleich nach der Migration legt Newsletter 1 an, den
  Mailserver legt man in der Verwaltung an.
- **Test-Aufbau:** Tests und Bildskripte, die vorher Umgebungsvariablen setzten, richten die Datenbank jetzt über
  `newsletter e2e-seed` ein (Modul `e2e_seed`, nur im Bau mit Feature `e2e`, nie im ausgelieferten Programm). Es ruft
  dieselben Funktionen wie die Verwaltung auf. Der Rust-E2E-Aufbau (`start_with`) übersetzt die alten Namen in der Liste
  der Zusatzwerte weiter, damit bestehende Tests und offene Zweige unverändert laufen. Smoke und Swarm-Smoke tragen den
  Mailserver per SQL ein, weil das ausgelieferte Abbild den Unterbefehl nicht hat.
- **`make update-probe`** startet jetzt beim veröffentlichten Abbild v0.12.0 (vorher dem ältesten Stand mit Übernahme).

## 2026-12-21 – Empfängerfilter: „keine Treffer“ nach der zweiten Abnahme (57365F12)

- **Entscheidung:** Jeder Vorschlag bei „keine Treffer“ wird vorab gezählt und nur angeboten, wenn er mindestens einen
  Empfänger zurückbringt; die Zahl steht im Satz davor. Das Fach „mindestens einen“ wird nie mit „muss alle haben“
  zusammengelegt: „Ein passender Tag reicht“ gibt es nur, wenn dieses Fach leer ist. **Grund:** Befund 1 der Abnahme
  f-5141819a: Der Vorschlag nannte die falsche Ursache, landete wieder bei 0 und warf die Bedingung der Person um.
  **Verworfen:** eine feste Erklärung „Kein Empfänger hat alle Tags“ ohne Zählung, sie stimmte nicht, wenn der Status
  die Ursache war.
- **Entscheidung:** „Suche und Filter zurücksetzen“ steht nur, wenn mindestens zwei Einschränkungen aktiv sind; bei
  einer gibt es nur deren Knopf. **Grund:** Befund 3: zwei Knöpfe mit gleicher Wirkung. Der Satz unter der Leiste
  und der Chip bleiben beide, weil die Karte beides verlangt (Befund 6, Frage an Lino).
- **Entscheidung (dritte Abnahme, f-fdc5cc99):** „Keine Treffer“ nennt die Ursache wieder, diesmal aus den gezählten
  Schritten statt aus einem festen Text: haben die Pflicht-Tags allein 0 Treffer, steht „Niemand hat „A“ und „B“
  zugleich.“; sonst heißen die Einschränkungen, deren Wegfall wieder Empfänger bringt („Der Filter „Status“ schließt alle
  aus, die die übrigen Filter durchlassen.“ bzw. „Die Filter „Tags“ und „Status“ passen nicht zusammen.“). Schritte mit
  gleichen Empfängern erscheinen einmal (der erste bleibt). **Hauptaktion:** bei Tags ohne gemeinsame Person „Ein passender
  Tag reicht“, sonst der Schritt mit den meisten Empfängern; ohne Schritt das Zurücksetzen. Das Zurücksetzen ist sonst ein
  ruhiger Link und heißt ohne Suche „Alle Filter zurücksetzen“. **Grund:** Befunde 1–3 der Abnahme f-fdc5cc99.
- **Entscheidung:** Escape schließt in der Tag-Auswahl erst die offene Vorschlagsliste, ein zweites Escape das Fenster.
  Alte Links mit `deliverable` zeigen „Zustellbarkeit: zustellbar/unzustellbar“.

## 2026-12-21 – Mails an Leser: Nachbesserungen nach der Abnahme (Karte 336C5489)

- **„Text ändern“ (B1):** Der Modus kommt mit #203 (Bau 5) für Entwürfe und wird für Mails und Seiten an Leser
  angeschlossen, sobald #203 gemergt ist. Bis dahin nennt der Dialog „In HTML umwandeln?“ nur die Wege, die die
  Seite wirklich bietet; „Text ändern“ steht dort nur, wenn der Editor ihn hat.
- **Textfassung (B2):** Der Hinweis unter „Textfassung“ sagt je Mail, was wirklich passiert: Bestätigungs-Mail und
  „Neuer Abmelde-Link“ brauchen ihren Link selbst im Text, nur die Willkommens-Mail bekommt den Abmeldelink unten dazu.
- **Ein Umschalter (B3):** Handy/Rechner steht nur in der Leiste des Editors und gilt für Fläche und Vorschau der
  Seite. Die Vorschau ist so hoch wie die Seite (B8), statt eines festen Fensters.
- **Titel der Seite (B4):** Der Titel steht auf der Fläche dort, wo Leser ihn sehen, und heißt „Titel der Seite“;
  „Überschrift“ bleibt der Baustein. Liste, Hinweise, Fehlermeldung und MCP sagen ebenfalls „Titel“.

## 2026-12-21 – Entwurf als Vorlage speichern (Karte 40418E4C)
- **Vorlagen gehören zu einem Newsletter** (`mail_templates`, Name je Newsletter einmalig, Löschen des Newsletters oder
  Kunden nimmt sie mit). Eine Vorlage hat Bausteine (oder eingefügtes HTML) und Text, einen Betreff als Vorschlag, aber
  keine Empfänger und keinen Versandstand.
- **Anlegen nur an einer Stelle:** „Als Vorlage speichern“ im Entwurf; „Aus Vorlage“ nur unter „Entwürfe“. Der Menüpunkt
  „Vorlagen“ verwaltet (ansehen, umbenennen, löschen), er legt nichts an: kein zweiter Weg.
- **Rechte:** ansehen mit „Versand ansehen“, alles andere mit „Versand bearbeiten“, je Newsletter im Umfang der Person.
  Protokoll: `template.save`, `template.rename`, `template.delete`, `template.use`.
- **Bausteine werden mit dem Entwurf gespeichert** (`campaigns.blocks`, `text_manual`), über Oberfläche und Assistent
  gleich; „Entwurf kopieren“ nimmt sie mit. Der Entwurf mit Bausteinen zeigt die Vorschau im Editor selbst, nicht in
  einer zweiten Spalte.
- **Die Fläche der Bausteine** setzt die `style`-Angaben des Mail-HTML nach dem Einfügen über das CSSOM, weil die
  Inhaltsrichtlinie der Verwaltung (`style-src 'self'`) sie sonst ignoriert. Die Richtlinie bleibt streng.
- **Migrationen** 0049 (Bausteine am Entwurf) und 0050 (Vorlagen).


## 2026-12-20 – Formular ohne Tag, Herkunft je Eintragung, eine Bestätigung je Newsletter, Notizen (Karte 2C527233)

Lino 20.12. 20:10, vier Wünsche. Nur Hinzufügen (Migrationen 0060–0062), nichts vom Konzept „Kunden zu Newslettern“ vorweggenommen.

- **Formular ohne Tag:** `optin_ways.tag_id` darf leer sein. Ein solches Formular meldet zum Newsletter an (Standard-Newsletter
  des Kunden, mit Bestätigungs-Mail und Einwilligungstext „weg-…“ wie bisher). Auswahl im Dialog: „Kein Tag – nur zum
  Newsletter anmelden“. **Grund:** Ein Formular in der Fußzeile soll nur den Newsletter abonnieren lassen.
- **Herkunft je Eintragung:** neue Tabelle `contact_entries` (Weg: Formular, Anmeldeseite, Website, Import, von Hand;
  Name des Formulars und Tag werden mitgespeichert, damit der Verlauf auch nach dem Löschen des Formulars lesbar bleibt).
  Ein zweites Formular erscheint als eigene Zeile im Verlauf, nie als Ersatz. Gleicher Weg, gleiche Bezeichnung und gleicher
  Tag innerhalb 24 Stunden zählen als eine Eintragung. Bestand wird in der Migration aus Einwilligungstext und Quelle abgeleitet.
  **Verworfen:** die Herkunft in `contacts` überschreiben (ginge beim zweiten Formular verloren).
- **Eine Bestätigung je Adresse und Newsletter, Tags nie:** Ist die Adresse schon bestätigt (Newsletter abonniert oder
  bestätigte, nicht zurückgenommene Eintragung), wird der Tag sofort gesetzt, ohne Bestätigung (wer Abonnent ist, bekommt die
  Info-Mail „Sie sind bereits angemeldet“, siehe die Entscheidung zu Formularen mit Tag am 21.12.). Läuft schon eine Bestätigung
  (offene Tag-Anfrage oder wartende Newsletter-Anmeldung), wird die neue Anfrage still gespeichert und mit demselben Klick
  bestätigt. Das Wiederholen für denselben Tag nach 15 Minuten bleibt, ebenso die Schutz-Mail nach Zurücknehmen eines Tags.
  **Überholt** durch die Entscheidung „Tags haben nie eine eigene Bestätigung“ (21.12., Nachforderung der Abnahme): Es gibt
  keine Tag-Bestätigung mehr, also auch keine „Ecke“ mit zwei Mails.
- **Notizen:** `contacts.note` (höchstens 2000 Zeichen), in der Oberfläche auf der Seite der Adresse, im Assistenten über
  `contact` (lesen) und `contact_note_save` (Recht „Kontakte ändern“); jede Änderung steht im Protokoll. Die Person sieht die
  Notiz nie.

## 2026-12-20 – Turnstile: Site Key und Secret Key gehören zum Formular (Karte 2C527233, Nachtrag)

Lino 20.12.: „Warum ist das nicht pro Formular? Der Sitekey ist doch auch pro Formular. Und die Benamung soll an die von
Cloudflare angepasst werden.“

- **Secret Key je Formular** (`optin_ways.turnstile_secret`, Migration 0066, verschlüsselt, nie angezeigt; leer
  lassen = unverändert). Er steht im Formular-Dialog direkt unter dem Site Key. Das Feld „Turnstile-Geheimnis“ in den
  Einstellungen entfällt. **Grund:** Ein Widget in Cloudflare hat genau ein Paar aus Site Key und Secret Key; jede Funktion
  gibt es nur einmal.
- **Migration:** Ein bisher für den Kunden gespeicherter Wert wird in jedes Formular mit Turnstile kopiert (gleicher
  Schlüssel zur Verschlüsselung, der Wert bleibt unverändert). Formulare ohne Turnstile bekommen keinen.
- **Prüfung:** Das Formular prüft mit seinem eigenen Secret Key. Ist Turnstile an und kein Secret Key gespeichert,
  lässt sich das Formular nicht speichern („Für die Sicherheitsprüfung fehlt der Secret Key von Cloudflare Turnstile.“).
- **Namen wie in Cloudflare:** „Site Key“ und „Secret Key“ in Oberfläche, Hinweisen, MCP (`turnstile_site_key`,
  `turnstile_secret_key`) und Doku; der Hinweis sagt, wo der Wert steht (Turnstile, Widget).
- **Zuweisen an einen anderen Kunden:** Der Secret Key zieht mit dem Formular um; die frühere Sperre „Ziel hat noch keinen
  Schlüssel“ entfällt.
- **Frühere PHP-Aufrufe** `subscribe`/`preregister` ohne Formular bleiben bei dem früheren Kundenschlüssel (aus
  `NEWSLETTER_TURNSTILE_SECRET` oder der Migration, nicht mehr in der Oberfläche änderbar; „Anbindung entfernen“ löscht ihn mit).
  Mit dem neuen Parameter `form` (Kennung des Formulars) prüfen sie mit dessen Secret Key; `submitForm` tut das immer.
  **Offen für Lino:** Soll der Kundenschlüssel nach einer Übergangszeit ganz entfallen?

## 2026-12-20 – Formular ohne Test freischalten, Schnipsel mit festen Klassen (Karten 9DF81BF3, 26BE8AB0)

Lino 20.12.: „wäre schön wenn man den aufwändigen Formulartest überspringen könnte“; „Und ohne meine Klassen? Und die
Inputs sollen als Placeholder. Gibt es einen guten Grund für die Labels?“

- **Freischalten ohne Test:** `way_publish` verlangt den Testeintrag nicht mehr. Der Knopf „Freischalten“ am Formular
  fragt kurz („Sie haben dieses Formular noch nicht getestet. Nach dem Freischalten kann sich jeder über das Formular eintragen …“); der Test bleibt ein freiwilliger Weg davor
  („Erst testen“). Beim Anlegen ist „Sofort für alle freischalten“ vorgewählt (Oberfläche); im Assistenten und in der
  Schnittstelle bleibt der Standard der Test, außer `publish` ist gesetzt. **Grund:** Der Test ist ein Angebot, keine Pflicht.
- **Schnipsel:** E-Mail-Feld mit Platzhalter und `aria-label` statt sichtbarem Label; die Einwilligung bleibt sichtbarer
  Text im Label um das Kästchen (das Skript liest den Text darüber). Feste Klassen `nl-form`, `nl-email`, `nl-consent`,
  `nl-turnstile`, `nl-submit`, `nl-status`; kein CSS. Das Honigtopf-Feld ist `hidden` und per Inline-Style versteckt.
  Keine IDs an den Feldern, damit mehrere Formulare auf einer Seite nicht kollidieren.
- **Turnstile laden:** `api.js?render=explicit` wird nur einmal je Seite nachgeladen, und erst beim ersten Fokus im
  Formular; das Widget erscheint nur bei Bedarf (`interaction-only`). **Grund:** Drei Formulare auf einer Seite luden
  dreimal das Skript und drei Widgets, bevor jemand etwas tat.
- **Mails an die Bestätigten:** *Überholt* (21.12.): Ein Tag hat nie eine eigene Bestätigung, auch nicht bei der Zuordnung
  durch das Personal (siehe unten).

## 2026-12-21 – Eintragung über ein Formular mit Tag meldet beim Newsletter an (HITL 20.12. 21:42, Fehler am Vorhandenen)
- **Entscheidung:** Wer sich über ein Formular mit Tag einträgt und bestätigt (oder mit abgeschalteter Bestätigungs-Mail
  sofort eingetragen wird), ist Abonnent des Newsletters und hat den Tag. Eine Person, die vorher nur vorgemerkt war
  (Status „ohne“), wird dabei Abonnent; die Einwilligung der Eintragung (`tag_anmeldungen`) ist der Nachweis. Wer sich
  abgemeldet hat, bereinigt oder noch unbestätigt ist, wird dadurch nicht wieder angemeldet. **Grund:** Tag-Personen sind
  keine eigene Gruppe neben den Abonnenten (HITL 19:06, 19:18, 20:10); die Oberfläche zeigte sie als „kein Newsletter“.
- **Wer eine Sendung bekommt:** nur Abonnenten, die die gewählten Tags haben (`reached` in `src/versand.rs`). Der
  frühere Sonderweg „eigene Eintragung ohne Abo“ entfällt; auch der Versandlauf prüft das Abo vor jeder Mail. Wer sich
  vom Newsletter abmeldet, bekommt keine Sendung mehr, auch keine an einen Tag.
- **Das Austragen aus einer Tag-Mail** nimmt weiter die Tags der Mail weg und lässt das Abo; bei Abonnenten gehören
  auch von Hand gesetzte Tags der Mail dazu (so war es schon für Abonnenten).
- **Migration 0062:** Wer über ein Formular einen Tag eingetragen und bestätigt (oder ohne Bestätigungs-Mail
  eingetragen) hat, den Eintrag nicht zurückgenommen hat und noch „ohne“ ist, wird Abonnent (Abo des Standard-Newsletters,
  Nachweis aus dem Eintrag, `ohne_bestaetigung` falls ohne Mail). Nicht angefasst: Unbestätigte, Abgemeldete, Bereinigte,
  von Mitarbeitern Zugewiesene (`staff`), Zurückgenommene. **Zahl** der betroffenen Adressen je Installation:
  `SELECT COUNT(DISTINCT c.id) FROM contacts c JOIN tag_anmeldungen a ON a.contact_id = c.id JOIN contact_tags ct ON
  ct.contact_id = c.id AND ct.tag_id = a.tag_id WHERE c.status = 'ohne' AND a.einwilligung_version <> 'staff' AND
  a.widerrufen_at IS NULL AND (a.confirmed_at IS NOT NULL OR a.ohne_bestaetigung = 1)` (vor dem Update zählbar).


## 2026-12-21 – Obergrenzen für den Import, Abhängigkeiten in der CI geprüft (Karten 2C111D10, 01999C36)

- **Entscheidung:** Ein Import nimmt höchstens 400.000 Zeilen (alle Dateien zusammen), ein ZIP entpackt zusammen
  höchstens 50 MB (vorher nur je Datei). Die Verwaltung liest die Dateien neben den übrigen Anfragen
  (`spawn_blocking`). **Grund:** Ein einzelner Import darf den Dienst nicht für alle anhalten und den Speicher nicht
  füllen; echte Verteiler liegen weit darunter.
- **Entscheidung:** `cargo audit` läuft im CI-Lauf `test`; RUSTSEC-2026-0459 ist ausgenommen, weil der
  SQLite-Treiber nur in `Cargo.lock` steht und nicht gebaut wird. **Grund:** Bekannte Lücken fallen so beim
  nächsten Pull Request auf.
- **Entscheidung:** Dependabot-Warnungen und Sicherheitsupdates sind zusätzlich in GitHub aktiv. **Grund:**
  Verwundbare Abhängigkeiten sollen auch zwischen Pull Requests auffallen und automatisch einen Fix-PR bekommen.

## 2026-12-21 – Lists: whole entry grey on hover, short sideways page transitions (card FCE7E435)

- **Decision:** Every list entry carries the shared class `list-row` (`verwaltung.css`): the whole entry, tick area and
  rounded corners included, turns grey (`--muted`) under the pointer, with a 150 ms fade. Only on devices that can hover.
  The link inside an entry has no background of its own any more (that was the grey box that left out the tick area).
  Used by: Entwürfe, Versände, Empfänger (table row and phone card), Tags, Mails an Leser, Medien.
- **Decision:** Page changes use View Transitions (`navigation-transition.ts`, called from `geheZu` and `popstate`):
  only the content slides, 28 px sideways, old page out in 120 ms, new page in in 200 ms. Redirects (`ersetzen`) and
  query-only changes do not animate. With `prefers-reduced-motion` or without browser support the page just changes.
  A browser swipe-back (`hasUAVisualTransition`) is left to the browser.
- **Why the name is set only while sliding:** `view-transition-name` makes a stacking context; permanently on `.app-main`
  it would trap the fullscreen draft and the selection bar below the top bar.
- **Overview of the transitions:**

  | Where | Direction |
  | --- | --- |
  | Open an entry of any list (draft, mailing, recipient, image, mail to readers) | from the right |
  | Back (button or browser) to the list | from the left |
  | Menu entry further down than the current one | from the right |
  | Menu entry further up | from the left |
  | Same page, other filter or tab with only a query change | none |
  | Redirects, saving into the new address | none |
  | Reduced motion | none |
- **Übersicht für Lino (deutsch):**

  | Wo | Wie die neue Seite kommt |
  | --- | --- |
  | Eintrag in einer Liste öffnen (Entwurf, Versand, Empfänger, Bild, Mail an Leser) | gleitet von rechts herein |
  | Zurück zur Liste (Knopf oder Browser) | gleitet von links herein |
  | Menüpunkt weiter unten als der aktuelle | von rechts |
  | Menüpunkt weiter oben | von links |
  | Gleiche Seite, nur anderer Filter | keine Bewegung |
  | Automatische Weiterleitungen | keine Bewegung |
  | „Bewegung reduzieren“ im System | keine Bewegung |
- **Abgebrochene Übergänge:** Gibt der Browser einen Übergang auf („aborted because of timeout in DOM update“), wechselt
  die Seite trotzdem genau einmal und der Fehler wird nicht gemeldet (`withSlide`). Vorher kam er als ungefangener
  Seitenfehler an und machte die CI von `main` zeitweise rot (Abnahme f-4df4eaef).
- **Alle Listen:** `list-row` gilt auch für Vorlagen, Formulare, Personen, Mailserver, Newsletter, Tag-Karten und das
  Protokoll, damit die Listen überall gleich aussehen.
- **Test:** `e2e/draft-selection.mjs` (hover on text and tick area, directions, reduced motion).

## 2026-12-21 – Baukasten nach der Abnahme: „Zwei Spalten“, „Text ändern“ in Baustein-Mails als Folgekarte (Karte 7B5355B7)

- **Entscheidung:** Der Baustein „Zwei Spalten (Bild und Text)“ aus dem Konzept kommt dazu (`columns`: Bild aus
  „Medien“, über Link oder eingebettet, Text daneben, Bild links oder rechts). In der Mail sind es zwei Tabellenzellen
  zu je 50 %, auf Leserseiten zwei Spalten, die auf schmalen Bildschirmen untereinander stehen. **Grund:** Das
  Konzept nennt acht Bausteine zum Start; die Abnahme vermisste den achten.
- **Entscheidung (vorläufig, bis Lino sie sieht):** „Text ändern“ direkt in einer Mail aus Bausteinen kommt nicht mit
  Karte 7B5355B7, sondern mit der Folgekarte BDCDE5EA (verwandt: 106CCA0B für „Mails an Leser“). Bis dahin ändert man
  Text in den Einstellungen des Bausteins. **Grund:** Die Bearbeitung in der Mail muss Fett, Kursiv, Link und Liste
  in den Baustein zurückschreiben; das ist eine eigene Funktion. Vom Brain am 21.12. bestätigt (Befund B2 der Abnahme).
- **Entscheidung:** Nach dem Anklicken eines Bausteins stehen seine Einstellungen oben in der linken Spalte, und die
  Ansicht holt sie ins Bild; Mail und Werkzeugspalte bleiben am Rechner beim Blättern stehen. **Grund:** Am Rechner
  (1280 × 800) lagen die Einstellungen unterhalb des Fensters, am Handy oberhalb (Befund B1).

## 2026-12-21 – Mail-Grenze je Kunde und Absenderadresse (Karte A1CBBC55)

- **Entscheidung:** 200 je Kunde und 30 je Absenderadresse (IPv6 je /64) pro Stunde, im Speicher gezählt.
  Die beiden Zähler werden gemeinsam belastet. Über der Grenze gibt es einen sichtbaren Hinweis.
- **Grund:** Ein Kunde oder eine Quelle soll die Anmeldungen anderer Kunden nicht still ausbremsen.

## 2026-12-21 – Sofortige Anmeldung nur mit Sicherheitsprüfung (Karte 95C253B5)

- **Entscheidung:** Das Abschalten der Bestätigungs-Mail bleibt möglich. Gehostete Anmeldeseiten und
  HTML-Formulare brauchen in diesem Fall eine bestandene Prüfung des vorhandenen Torwache-Moduls
  (Karte C613767C). Bei der PHP-Anbindung bleibt die vorhandene Turnstile-Prüfung als Alternative nutzbar.
  Fehlt die Prüfung, wird die Anmeldung sichtbar abgewiesen. Der Assistent fragt vor dem Abschalten nach.
- **Grund:** Ohne Bestätigungs-Mail wird die Adresse sofort eingetragen. Die vorhandene Prüfung verhindert
  automatische Einträge und braucht keine zweite Konfiguration für dieselbe Seite.

## 2026-12-21 – Mails und Seiten an Leser im Design eines Kunden: nur Daten, kein Code (Karte 4921AD02)

- **Entscheidung:** Ein Kundendesign für Systemmails und Bestätigungsseiten entsteht nur über die vorhandenen Wege
  (`signup_mail_save` als offene Änderung, Test-Mail bzw. Vorschau, `signup_mail_publish` erst nach Ja). Mails
  bekommen eine eigene HTML-Fassung, Seiten nur Bausteine; Farbe und Rahmen der Seiten kommen aus der Akzentfarbe.
  Kein zweiter Mechanismus für Kundendesigns.
- **Logo:** Ist die Bildübernahme (`NEWSLETTER_FOTO_QUELLEN`) nicht eingerichtet, zeigt die HTML-Fassung das Logo über
  einen `https://`-Link auf die Website des Kunden (wie Fotos im ersten Versand, Eintrag 4.12.). Auf Seiten erscheint
  ein Logo nur aus „Medien“, weil ihre Richtlinie fremde Bilder sperrt.
- **Absendername:** `{{customer}}` ist der Absendername des Mailservers. Teilen sich mehrere Newsletter einen
  Mailserver, steht der Name des Newsletters deshalb ausgeschrieben im Text; den Fuß setzt das Programm weiter mit dem
  Absendernamen.
- **Farbe (Lino 21.12., Review 6F8341A2):** Akzentfarbe ist die Hauptfarbe der Kunden-Website, nicht die Logofarbe.
  Trägt sie weiße Schrift nicht mit 4,5 : 1, dunkelt das Programm sie für die Seiten selbst ab (`src/theme.rs`); die
  HTML-Fassung der Mails nimmt dieselben Werte (hell der abgedunkelte Ton mit weißer Schrift, dunkel der Originalton
  mit dunkler Schrift). Was in der Mail wichtig ist, steht inline: Webmailer schreiben `body`-Selektoren um, sodass
  Regeln für den angehängten Fuß dort nicht greifen.
- **Grund:** Alles Kundenspezifische ist Konfiguration (Leitplanke des Repos); die Wege für Änderung, Prüfung und
  Übernahme gibt es schon (Karten DD603CB1, 336C5489).

## 2026-12-21 – Tags haben nie eine eigene Bestätigung (Nachforderung der Abnahme f-52a053f2, Karte 2C527233)

Nachforderung der Abnahme: Linos Wunsch 3 („Eine Adresse soll pro Newsletter nur eine Bestätigung bekommen. Also keine
Bestätigung für ein Tag, auch wenn das durch ein zweites Formular kommt“) und die Entscheidung vom 20.12. 19:18 („Tags
werden ohne eigene Bestätigung zugewiesen, auch über Formular/SDK“) gelten ohne Ausnahme. Meine frühere Fassung ließ
Tag-Formulare und die Zuordnung durch das Personal weiter eigene Bestätigungs-Mails schicken; das ist behoben.

- **Formular oder Schnittstelle mit Tag:** Ist die Adresse schon angemeldet (bestätigt), gilt der Tag sofort, und die Info-Mail
  „Sie sind bereits angemeldet“ sagt es (höchstens eine in 24 Stunden). Alle anderen (unbekannt, noch unbestätigt, früher
  abgemeldet, bereinigt) werden zum Newsletter angemeldet: **eine** Mail „Bitte bestätigen Sie Ihre Newsletter-Anmeldung“.
  Der Tag liegt bis dahin still als offene Anfrage (`tag_anmeldungen.offen`) und wird mit demselben Klick gesetzt. Läuft schon
  eine Bestätigung (auch über ein zweites Formular), geht keine zweite raus (Mindestabstand je Adresse und Newsletter).
- **Schalter „Bestätigungs-Mail“ am Tag aus:** Die Person wird sofort angemeldet und bekommt den Tag; wer sich früher
  abgemeldet hat, bestätigt weiterhin per Mail.
- **Zurückgenommener Tag:** Wer den Tag selbst zurückgenommen hat (Link in einer Mail), bekommt ihn über ein Formular nicht
  wieder und keine Mail; nur die Verwaltung setzt ihn wieder. **Grund:** Jeder könnte die Adresse in ein Formular tippen, und
  ein Klick wird für Tags nicht mehr verlangt.
- **Zuordnung durch das Personal (Oberfläche, Assistent):** Ein Tag gilt immer sofort und schickt nie eine Mail. „Mit
  Bestätigungs-Mail“ gibt es nur noch beim Newsletter als Ziel; für einen Tag antwortet die Schnittstelle mit 422 und dem
  Satz, dass ein Tag keine Bestätigung braucht. Der Dialog zeigt für Tags keine Wahl mehr, nur den Hinweis, was protokolliert wird.
  Für den Assistenten ist der Standard beim Tag „ohne Mail“, beim Newsletter „mit Mail“.
- **Altbestand:** Bestätigungs-Mails zu Tags, die vor dem Umbau in der Warteschlange standen, werden beim erneuten Senden nur
  verworfen. Alte Links `/vormerkung/bestaetigen` funktionieren weiter.
- **Test:** `an_address_gets_one_confirmation_mail_across_forms_and_tags` deckt Wunsch 3 über alle Wege ab: Abonnent mit Tag,
  wartende Newsletter-Bestätigung, unbekannte Adresse über ein Tag-Formular, zwei Formulare, offene Tag-Anfrage plus
  Newsletter-Anmeldung, Zuordnung durch das Personal. Dazu `assigning_a_tag_never_sends_a_mail_and_never_waits_for_a_click`.
- **Wortwahl:** Der Satz „Eintragungen gehen sofort an alle.“ (Freischalten ohne Test) ist ersetzt: „Der Testeintrag war
  erfolgreich. Nach dem Freischalten kann sich jeder über das Formular eintragen, überall, wo der Code eingebaut ist.“
- **Adressseite:** Die Herkunft steht nur noch im „Verlauf“ der Adresse; die Karte „Einwilligung“ nennt sie nicht mehr, die
  Vormerkungen zeigen nur „Eingetragen am …“. Der Verlauf des Objekts heißt „Im Protokoll ansehen“, damit nicht zwei Dinge
  „Verlauf“ heißen.
- **Code auf Englisch:** Route `/note`, JSON-Feld `note`, Protokoll-Schlüssel `contact.note`, Bezeichner im Frontend.
- **Offen:** Keine Migration; alte Tag-Anmeldungen mit offener Bestätigung (`offen = 1`) werden beim Newsletter-Klick der
  Adresse mitbestätigt, sonst laufen sie nach 7 Tagen ab.

## 2026-12-21 – Formular-Code nur mit der Prüfung, die an ist (Karte 58A2A8A5)

Lino (HITL 12:45): „Bei den Opt-in-Formularen im Code steht noch was mit Turnstile, obwohl ich Turnstile bei dem deaktiviert
habe.“

- **Ursache:** Der Code-Erzeuger (`src/ways.rs`) ließ ohne Prüfung Reste stehen: das leere Feld `turnstile: ""` im Skript,
  `$field('cf-turnstile-response')` im PHP-Beispiel und die Klasse `nl-turnstile` im Einbau-Hinweis, der für jedes Formular
  gleich war.
- **Entscheidung:** Eine Stelle (`Check::of`) entscheidet je Formular „keine Prüfung“, „Turnstile“ oder „Schutz vor
  automatischen Anmeldungen“; Code und Hinweis folgen ihr (Verwaltung, MCP, PHP-Beispiel). Ohne Prüfung steht nichts davon
  im Code. Mit dem Schutz heißt das Feld `nl-check` (Hinweis nennt es so), kein Cloudflare-Skript, keine Cloudflare-Klasse,
  kein Site Key. Die Ladefunktion heißt neutral (`window.nlCheck`). **Grund:** Turnstile-Teile nur bei „an“ (Karte).
- **Nachtrag aus der Abnahme (Befund B1):** Mit dem Schutz steht im Code gar nichts mehr, das nach Turnstile heißt
  (Linos Wortlaut „mit Torwache nur Torwache-Teile“). Das ausgelieferte Skript des Schutzes bietet seine Schnittstelle
  zusätzlich als `window.nlProtection` an; das HTML-Formular schickt die Antwort als `check` (die Schnittstelle nimmt
  `check` und `turnstile`), die PHP-Seite trägt sie in ein eigenes Feld `check` ein. Der Kern (Torwache) bleibt
  unverändert. **Grund:** Die Karte verlangt es wörtlich; ohne Eingriff in den Kern möglich. Mit Turnstile bleiben
  `nl-turnstile`, `window.turnstile` und `cf-turnstile-response` (gestaltete Seiten bleiben gültig).

## 2026-12-21 – Torwache-Zeile nur bei Fehlern, ein Fehlerelement unter dem Button (Karte 762A1AFE)

Lino (HITL 19:51): Die Meldung „Sicherheitsprüfung abgeschlossen“ abschalten und nur bei Fehlern zeigen; bei den
Opt-in-Formularen die Fehlermeldung unter den Button, damit die Länge gleich bleibt; wenn möglich nur ein Element.

- **Entscheidung:** Das Newsletter-Formular und der Einbau-Code stellen das Torwache-Widget auf `status: "screen-reader"`
  (Option gibt es seit torwache #35, Pin auf `657ea25`). Erfolg bleibt als `aria-live` für Screenreader, nichts ist sichtbar.
  Das Widget selbst wird nicht verändert; die Newsletter-Seite spiegelt seine Fehler (`retry`, `unavailable`, `blocked`,
  `resubmit`) per MutationObserver in ihre eigene Meldungszeile und schaltet dabei dessen Live-Region ab (keine doppelte
  Ansage). **Grund:** Karte verlangt es; ein Schalter im Widget existierte schon, eine zweite Lösung dort war unnötig.
- **Ein Element:** Anmeldeseite und Einbau-Code haben genau eine Meldungszeile unter dem Absenden-Button (`role="alert"`)
  für Feldfehler, Serverantworten und Torwache-Fehler. Der Platz ist fest reserviert (Seite: `min-h-28` am Handy,
  `sm:min-h-20`; Einbau-Code: drei Zeilen), die Formularhöhe ändert sich nicht. Im Einbau-Code ist die Zeile bei Erfolg
  `role="status"`, bei Fehlern `role="alert"`.
- **Nicht umgesetzt:** Der Schalter für die Darstellung auf der Torwache-Seite (Karte 93BCF6BA). Der Standard ist „nur bei Fehlern“.
- **Cloudflare Turnstile:** unverändert; sein eigenes Widget bringt keine Statuszeile mit.
- **Nachforderung der Abnahme (21.12.):** Die Meldungszeile im Einbau-Code ist ein `<div class="nl-status">` und das Feld
  trägt `placeholder="Ihre E-Mail"` (Linos Nachträge 20:32 und 20:34; `aria-label` bleibt). Die Meldungen „Noch nicht
  gesendet …“ und „bitte noch einmal absenden“ sind keine Fehler und erscheinen nicht rot; nur `retry` und `unavailable`
  kommen in die Zeile. Das Feld der Prüfung ist von Anfang an unsichtbar (Inline-Stil im Code), damit sich beim ersten Klick nichts
  verschiebt; die reservierte Höhe der Anmeldeseite deckt den längsten Text bei 320 px ab.

## 2026-12-21 – Test-Mail: Hinweis zum Freigabe-Code je nach Weg (CBE35A29)

- **Entscheidung:** Aus der Verwaltung verweist die Test-Mail auf das Feld „Code aus der Test-Mail“ (am Entwurf bzw.
  beim angehaltenen Newsletter), über den Assistenten und die Befehlszeile bleibt „im Chat nennen“. **Grund:** In der
  Verwaltung gibt es keinen Chat.
- **Abnahme Runde 2 (Screenreader):** Die eigene Live-Region der Torwache ist ganz abgeschaltet (`aria-live="off"`); sie sagte
  auch „Noch nicht gesendet“ und „Bitte noch einmal senden“, obwohl das Formular von selbst sendet. Eine eigene unsichtbare
  Region der Seite (Anmeldeseite und Einbau-Code) sagt nur „Sicherheitsprüfung abgeschlossen.“ an. Der Test liest alle
  nicht abgeschalteten Live-Regionen mit.


- **Bleibt:** Mit dem Schutz stehen im Code noch `window.turnstile` und im PHP-Beispiel `cf-turnstile-response`: das Skript
  des Schutzes (Torwache) bietet dieselbe Schnittstelle unter diesen Namen an. Mit Turnstile bleibt die Klasse `nl-turnstile`
  (gestaltete Seiten bleiben gültig).

## 2026-12-21 – Menügruppen: Vorschlag, Antwort offen (Karte 9F055689)

- **Vorschlag:** Übersicht allein, darunter „Adressen“, „E-Mails“, „Verwaltung“ (`docs/konzept/menu-groups.md`). Ob die
  Gruppen fest sind oder einklappbar, entscheidet Lino; bis dahin wird nichts gebaut.
- **Grund:** Lino 21.12.: ab drei zusammengehörigen Einträgen eine Gruppe. 16 Einträge passen auf 1280 × 800 nicht.

## 2026-12-22 – Menügruppen: feste Gruppen (Variante A, Karte 9F055689)

- **Entscheidung:** Lino 22.12.: Variante A. Übersicht allein, darunter „Adressen“, „E-Mails“, „Verwaltung“ mit festen
  Überschriften, nichts zum Einklappen. Eine Gruppe ohne sichtbaren Eintrag zeigt keine Überschrift.
- **Grund:** Alles bleibt ohne Klick sichtbar. Dass man am Laptop (1280 × 800) weiter scrollen muss, ist in Kauf genommen.
- **Ersetzt:** „Antwort offen“ vom 21.12.

## 2026-12-21 – Medien: Ersetzen und Zurückholen sind eine Transaktion (Karte C239C2E6)

- **Entscheidung:** `MediaStorage` arbeitet auf der Verbindung des Aufrufers. Ersetzen und Zurückholen sperren die
  Zeile (`SELECT … FOR UPDATE`) und speichern Bytes, Angaben und das Verwerfen der Test-Mail gemeinsam; das Aufräumen
  der früheren Fassungen sperrt, was es löscht. Eine Ablage außerhalb der Datenbank kann nicht zurückrollen und muss
  alte Dateien bis zum Abschluss behalten.
- **Grund:** Mit der Speicherschicht (PR #211) waren daraus einzelne Schreibvorgänge geworden; ein Abbruch oder ein
  zweiter Aufruf konnte eine Fassung zerstören.
- **Rückweg:** Beim Start werden `bytes`/`previous_bytes` aus den vorhandenen Bytes neu gesetzt (ein älteres Abbild
  schreibt sie nicht).

## 21.12.2026 – Editor: Vollbild, Speichern-Knopf, Versionsverlauf (Karte 8F14B715)

- **Vollbild gehört dem Editor, nicht der Seite:** Der Knopf „Vollbild“ sitzt in der Werkzeugleiste des Mail-Editors (Esc beendet). Er gilt damit für Entwürfe, Mails und Seiten an Leser; das frühere Vollbild der Entwurfsansicht entfällt (kein zweiter Weg). **Grund:** Karte verlangt Vollbild nur für den Editor.
- **Ein Speichern-Knopf in der Werkzeugleiste** (Primär, „Speichern“/„Gespeichert“, Strg/⌘+S, am Handy fest unten rechts). Entwürfe speichern weiter von selbst (Entscheidung vom 18.12. bleibt); der Knopf speichert sofort. Neuer Entwurf: „Entwurf anlegen“, angehaltener Versand: nur per Knopf. Die Systemmail-Seite nutzt denselben Knopf.
- **HTML-Feld nutzt die volle Breite;** die Vorschau steht darunter, im Vollbild daneben. Seiten mit Editor haben keine Breitenbegrenzung.
- **Ein Versionsverlauf für alles:** `VersionHistory.svelte` (Liste, Vorschau, Vergleich Text + Ansicht, „Wiederherstellen“) für Entwürfe und Systemmails/Seiten; die eigene Liste auf der Systemmail-Seite entfällt. Neu: `GET versaende/{id}/versions/{version}` und `draft_versions` mit `version` für den Assistenten.

## 2026-12-21 – Anmeldeseite je Newsletter schaltbar, Name an einer Stelle (Karte AB3A585F)

- **Entscheidung:** Der Name eines Newsletters wird nur auf der Seite „Newsletter“ (Umbenennen) gepflegt; das Feld in
  den Einstellungen und `POST …/newsletter/{id}/name` entfallen (kein toter Pfad). `mandanten::umbenennen` zieht die
  einzige Liste darin mit. Der Assistent behält `newsletter_aendern`; die Seite „Newsletter“ ist Superadmin-Sache, wer
  nur `newsletter.bearbeiten` hat, benennt jetzt nur noch im Chat um (Recht entsprechend beschriftet).
- **Entscheidung:** Schalter `mandanten.signup_page` (Standard an), in Einstellungen und per `newsletter_settings_save`
  (mit Ja der Person). Aus = neutrale 404-Seite ohne Namen; `/api/anmelden` 404; Opt-in-Formulare, Website-Endpunkte,
  Bestätigen und Abmelden bleiben. Leserseiten und Ein-Klick-Seiten lassen Verweise auf die Anmeldeseite weg. Nichts
  live umgestellt: Standard ist „an“.
- **Entscheidung:** `/` führt auf `/verwaltung` (Login bzw. Übersicht); auf der Adresse eines Kunden bleibt es bei
  `/anmelden`, weil dort keine Verwaltung liegt.
- **Prüfung „eigene Hauptanmeldeseite je Newsletter“:** Texte, Akzentfarbe, rechtliche Links und Adresse in E-Mails sind
  je Newsletter änderbar (E2E `signup_page_texts_and_switch_apply_per_newsletter`). Der Pfad `/k/<kennung>/anmelden`
  ist fest (Links in Mails), eine eigene Adresse geht über „Adresse in E-Mails“. Keine Lücke offen.

## 2026-12-22 – Aus Kunden werden Newsletter: die Restteile (Karte 0192E472)

Stand gegen origin/main: Konzeptschritte 1 (Wortwahl, Gruppen), 2 (Rollen), 3 (Verschieben, Stilllegen, Löschen) und der
Nachtrag (Formular ohne Tag, Verlauf, eine Bestätigung, Notizen) waren gebaut. Gefehlt haben drei Punkte:

- **„Adressgruppe“:** Gruppen von Adressen heißen in Oberfläche, Assistent und Protokoll so. **Grund:** Konzept, „Gruppe“
  meint nur noch die Newsletter-Gruppe.
- **Schalter „Bestätigungs-Mail“ am Tag entfernt.** **Grund:** Konzept („entfällt für Tags“); jedes Formular hat den
  Schalter selbst, ein zweiter am Tag wäre ein doppelter Weg. **Ändert** den Eintrag „Tags haben nie eine eigene
  Bestätigung“ vom 21.12. (Schalter am Tag aus). Migration 0076 übernimmt den Wert des Tags in Formulare ohne eigene
  Einstellung; die Spalte bleibt für den Rückweg.
- **`preregister` aus der PHP-Bibliothek entfernt.** Die Adressen `/api/website/preregister` und `/interesse` bleiben.
  **Grund:** ältere Kopien der Bibliothek dürfen nie brechen (E6D09A52); sie melden beim Newsletter an und bestätigen per
  Mail. Ihr Entfernen gehört zum Aufräum-Schritt.
- **Nicht gebaut:** Schritt 5 (innere Liste, alte Tabellen und Datenbanknamen) laut Konzept „erst nach längerem Betrieb“.
- **Im Tag-Fenster steht keine Kennung „Für die Website“ mehr** (22.12.). **Grund:** die Website trägt Personen über
  ein Formular ein; die Kennung wird dort nicht mehr gebraucht. MCP nennt sie weiter.

## 2026-12-22 – Abgemeldete Adressen wieder anmelden (Karte 3E487ABA)

- **Entscheidung:** „Wieder anmelden“ (Liste einzeln und mehrfach, Seite einer Adresse, Assistent `contact_resubscribe`) hat
  eine Stelle: `Store::resubscribe` (`src/assignments.rs`). Standard ist die Bestätigungs-Mail über dieselbe Warteschlange
  wie beim Zuordnen; bis zum Klick ändert sich nichts (ADR 15.12. bleibt). **Grund:** kein zweiter Weg neben dem
  Zuordnen.
- **Entscheidung:** „Ohne Bestätigung“ gibt es nur mit dem eigenen Recht `contacts.resubscribe_unconfirmed` (Migration 0068:
  an die Gruppen, die Gruppen verwalten). Der Dialog nennt die Einwilligung und das Protokoll
  (`kontakt.wieder_anmelden_ohne_bestaetigung`). Wer die Adresse nie selbst bestätigt hat, wird dabei übersprungen.
- **Ändert die Entscheidung vom 19.12.** („aufheben kann eine Abmeldung nur die Person selbst“, Tags): Linos Wunsch vom
  21.12. (HITL, Punkt 11) erlaubt es für den Newsletter ausdrücklich, mit Recht und Protokoll. Tags heben eine
  Abmeldung weiterhin nie auf.
- **Nie:** unzustellbare („dauerhaft ausgeschlossen“) Adressen; gelöschte stehen nicht in der Liste, Assistent und
  Verwaltung finden sie nicht. Wer sich nicht abgemeldet hat, wird übersprungen.
- **Entscheidung:** Der Warteschlangen-Lauf prüft für den Newsletter nicht mehr den Status „abgemeldet“, sondern den
  offenen Link (Abmelden löscht ihn); sonst käme die Bestätigungs-Mail nie raus.
- **Bekannte Grenze** (aufgehoben am 22.12., siehe den nächsten Eintrag zu „Wieder anmelden“): ging nur mit einem
  Newsletter je Kunde.

## 2026-12-22 – Satz zu den Bildern im Umwandeln-Dialog (Karte C67540B4)

Entscheidung: Der Dialog unterscheidet: Bilder aus „Medien“ werden „Bild“-Bausteine, andere Bilder bleiben im
HTML-Stück.
Grund: Der frühere Satz („Bilder … bleiben als HTML-Stück“) widersprach der Zeile „Erkannt: … Bild“ darunter.
Dabei gefunden: Der Kontext zum Umwandeln lud keine Bilder, in der laufenden App wurde deshalb nie ein „Bild“-Baustein
erkannt. Jetzt lädt er die Bilder aus „Medien“, deren Schlüssel im HTML steht.

## 2026-12-22 – Rollen und Zugriff je Newsletter, Umstellung der Rechtegruppen (Karte D3818C8E)

Umsetzung von `docs/konzept/newsletter-list.md`, Abschnitte „Rechte“ und „Umstellung des Bestands“.

- **Rollen sind global**, ein Zugang ist Person + Rolle + ein Newsletter oder eine Newsletter-Gruppe
  (`access_grants`). Eine Rolle ändern darf nur, wer ihre Rechte überall hat, wo sie vergeben ist (Superadmin immer),
  sonst würde eine Änderung an einem Newsletter Rechte an einem fremden vergeben.
- Löschen lässt sich nur eine Rolle, die niemand hat.
- **Die Auswahl einzelner Listen je Rechtegruppe entfällt**: Es gibt nur noch eine Liste je Newsletter. Eine Gruppe, die
  die Liste nicht abdeckte, verliert bei der Umstellung nur die Rechte an der Liste.
- **Wer gar kein Recht hatte, sieht den Newsletter nicht mehr** (Konzept: ohne Recht unsichtbar).
- Die Umstellung ist rein additiv. Die alten Tabellen bleiben für den Rückweg; nach einem Rückweg und erneutem Update wird
  nicht noch einmal umgestellt, Änderungen aus der alten Version bleiben also aus.
- **Spätere Migrationen, die ein neues Recht verteilen, schreiben nach `role_rights`**, nicht nach `user_group_rights`.
- Bereit meldet die Anwendung erst, wenn die Umstellung gelaufen ist, nicht schon mit den Tabellen.
- **Rollen für eine Newsletter-Gruppe vergibt nur, wer alle Newsletter verwaltet** (Gruppen pflegt ohnehin nur diese
  Person; sonst müsste man die Grenzen über alle, auch künftige, Newsletter der Gruppe prüfen). Dafür geht keine
  Hinweis-Mail raus, anders als beim Hinzufügen zu einem einzelnen Newsletter.
- `deploy/compose/update.sh` ruft `newsletter migrate` auf, solange die alte App noch läuft. So bleibt die Installation
  bei gescheiterter Vorprüfung auf dem alten Stand (Swarm macht das schon mit dem Migrationsjob).

## 22.12.2026 – Editor: Nachbesserungen nach der Abnahme (Karte 8F14B715, f-14abd82c)

- **Entscheidung:** Scheitert Anlegen oder Speichern im Vollbild (Pflichtfeld, Konflikt, Verbindung), endet das Vollbild und
  die Leiste nennt den Grund; das gilt für neue Entwürfe, angehaltenen Versand und „Mails an Leser“.
- **Entscheidung:** Der Vergleich liest HTML-Mails wie der Empfänger (Wörter des HTML, Textfassung nur, wenn sie etwas
  Eigenes sagt). Sind die Wörter gleich und nur das HTML anders, sagt er das.
- **Entscheidung:** „Speichern“ (Knopf, Strg/Cmd+S) hält den Stand davor immer als Fassung fest (`pressed`); nur das
  automatische Speichern bleibt bei höchstens einer Fassung je zwei Minuten. Fassungen sind nummeriert.
- **Entscheidung:** „Frühere Fassungen“ und „Vollbild“ tragen immer Text. Dafür steht der Satz „Zuletzt gespeichert …“ unter
  1536 px nur für Screenreader da (Knopf zeigt Speichern/Gespeichert); Probleme bleiben sichtbar.
- **Entscheidung:** Die Werkzeugleiste klebt am Handy und in kleinen Fenstern unter der Kopfleiste (60 px), auf dem Laptop
  an ihrer eigenen Spalte. **Offen für Lino:** Soll die Vorschau im Vollbild neben dem HTML stehen (Feld dort schmaler)?

## 2026-12-22 – Eingefügte Mails am Handy (Karte C67540B4)

Entscheidung: Der Editor startet auf schmalen Bildschirmen in „Handy“-Breite. In „Text ändern“ wird eine Mail, die
auch dann noch breiter ist (feste Spalten), als Ganzes verkleinert, wie im Vergleich des Umwandelns.
Grund: Sie war rechts abgeschnitten; verkleinern geht für jede Mail und ändert nichts an ihrem HTML.

## 22.12.2026 – Editor: zweite Nachbesserung nach der Abnahme (Karte 8F14B715, f-14abd82c)

- **Entscheidung:** „Speichern“ (Knopf, Strg/Cmd+S) hält den gespeicherten Stand immer als Fassung fest, auch wenn der Entwurf
  sich vorher selbst gespeichert hat. Der Knopf bleibt dafür bedienbar („Gespeichert“, ruhig gestaltet). Der Stand davor
  folgt weiter der Zwei-Minuten-Regel. **Grund:** Nach dem Selbstspeichern (1 s) war der Knopf gesperrt, Zwischenstände gingen verloren.
- **Entscheidung:** Der Vergleich nennt Linkziele und Bildadressen; die Textfassung erscheint, wenn nicht beide HTML-Stände
  sie schon sagen. Die Liste der Fassungen zeigt bei HTML-Mails die Wörter des HTML statt der Textfassung.

## 2026-12-22 – System-Mails und Seiten an Leser neu gestaltet (Karte 055890AC)

- **Entscheidung:** Kontaktdaten (sechs freiwillige Felder) und Logo gehören zum Newsletter (`mandanten`), nicht zur
  einzelnen Vorlage: Verwaltung „Einstellungen“ und Assistent `newsletter_settings_save`. Leere Felder erscheinen nicht.
- **Entscheidung:** Ein gemeinsamer Rahmen für die vier System-Mails (Logo, Bausteine, Fuß) statt Logo und Fuß in jeder
  Vorlage. Die vier Seiten zeigen dieselben Angaben.
- **Maße:** Logo in höchstens 180×72 Pixel eingepasst, nie vergrößert; oben bündig im Anschnitt, Abstand links die halbe
  Logobreite; kein Strich darunter. Als feste Pixelwerte, weil Mailprogramme nicht rechnen.
- **Entscheidung:** Heißt der Absender nur „Newsletter“ oder ist er leer, steht der Kontaktname an seiner Stelle
  (sonst „Newsletter von Newsletter“).
- **Entscheidung:** Die Standardvorlagen sind aus Bausteinen gebaut (Überschrift, Satz, Knopf, Hinweis); die Textfassung
  folgt ihnen. Eigene, schon übernommene Fassungen bleiben unverändert; eigenes HTML bekommt nur den Fuß.
- **Nach der Abnahme:** Der Fuß unter eigenem HTML bringt seinen eigenen Hintergrund mit (hell weiß, dunkel dunkel), weil
  die Fläche darunter unbekannt ist. Kein Umbau an eigenem HTML selbst (Strich und Logo darin gehören der Person).

## 2026-12-22 – Umbenennen auch in der Verwaltung (Karte AB3A585F, Befund B3)

- **Entscheidung:** Die Seite „Newsletter“ ist auch für Personen mit `newsletter.bearbeiten` sichtbar. Sie sehen dort nur
  die Newsletter, für die sie das Recht haben, und nur „Umbenennen“ (dazu die Adresse der Anmeldeseite; der Knopf
  „Wechseln“ ist seit dem 23.12. entfernt, siehe unten).
  Anlegen, Gruppen, Stilllegen und Löschen bleiben Superadmin.
- **Ändert die Entscheidung vom 21.12.** („benennt jetzt nur noch im Chat um“). **Grund:** jede Funktion gibt es für
  Menschen und für Agenten (Linos Regel vom 18.12., Abnahme f-ded3cd50). Der Name wird weiter nur an dieser einen Stelle
  gepflegt, es gibt keine zweite Seite.


## 2026-12-22 – Nach dem Rückweg öffnet „Text ändern“

Entscheidung: Fallen die Bausteine weg und es steht wieder eingefügtes HTML da, wechselt der Editor von „Gestalten“
zu „Text ändern“ (ohne Bearbeitung der Texte: „HTML“), so wie eine eingefügte Mail sonst auch öffnet.
Grund: „Gestalten“ zeigte dort eine leere Mail; das sah nach Datenverlust aus.

## 2026-12-22 – Zweiter Löschweg entfernt (Karte D5DC4DA1)

- **Entscheidung:** Einen Newsletter löscht nur `customer_lifecycle::delete` über `removal::wipe_customer`.
  `removal::delete_customer`, `removal::delete_newsletter` und die Test-Kurzformen `check_confirm_token` und
  `check_unsubscribe_token` sind entfernt; Tests prüfen Links über `bestaetigung` und `abmeldung` wie das Programm.
- **Grund:** Die Funktionen hatten keinen Aufrufer im Programm, Meldung und Prüfung „Mails unterwegs“ standen doppelt.
  Wer später eine einzelne Liste innerhalb eines Newsletters löschen will, baut das am lebenden Löschweg an.

## 2026-12-22 – update.sh holt selbst, hält den Git-Ordner klein und gleicht lokale Änderungen ab (Karte C8FE5D64)

- **Eine Quelle:** Alles rund um Git steht in `scripts/pull-deploy.sh`; `update.sh` beider Wege ruft es auf und startet
  sich bei geänderten Dateien einmal neu (`NEWSLETTER_SKRIPTE_GEWECHSELT`). **Grund:** ein Weg für beide Kanäle, und
  das Skript lässt sich unverändert in andere Projekte übernehmen.
- **Erst ansehen, dann ändern:** Der neue Stand wird in ein Wegwerf-Repo geholt und verglichen; bei einem Widerspruch
  bleibt der Ordner samt `.git` unverändert. **Grund:** „vor jeder Änderung anhalten“.
- **Lokale Änderungen** ohne Widerspruch bleiben (ersetzt „update.sh verweigert bei lokalen Änderungen“). Sie werden
  bei jedem Lauf genannt; der Weg zurück nach `main` per Pull Request bleibt. **Grund:** Vorgabe Lino 21.12.
- **Nie still überspringen:** Kann Git den Ordner nicht lesen, bricht `update.sh` ab; `--dry-run` liest im Kanal
  `stable` das neueste Release und vergleicht dessen Stand. **Grund:** Sonst glaubt man, es sei geholt (Abnahme 22.12.).
- **`--rollback` und `--redeploy` holen nichts; `--no-fetch` für den Notfall.** **Grund:** Rückweg und neue
  Einstellungen dürfen nicht an GitHub hängen.
- **`stable` mit `--tag` wechselt die Skripte nicht** (wie bisher). **Grund:** Ein gezielter Stand ist ein Handgriff;
  ein Skriptstand von vor diesem Ablauf soll dabei nicht zurückkommen.
- **Verkleinert wird nur ein Betriebs-Checkout:** Branch `deploy` bzw. Stand `deploy-*`, mit `.env`, ohne
  Quellcode-Dateien, ohne eigene Commits, Stash, Worktree oder weiteres Remote.

### Gemeinsame Vorlage für die übrigen Server-Projekte

Für torwache, thermoctl-fleet, turaco, weather-backend, form-backend, lab-hub, timetrack-backend und todo:

- **Unverändert übernehmen:** `scripts/pull-deploy.sh` (keine Projektnamen darin; Schalter `--dry-run`, `--tag`,
  `--shrink-only`, `--report-change`, `--dir`). Voraussetzung im Projekt: Branch `deploy` mit fester Dateiliste, je
  Release ein Tag `deploy-<Version>`, `.env` im Projektordner.
- **Je Projekt:** der Aufruf am Anfang von `update.sh` samt Neustart mit Schleifenschutz (Variable
  `<PROJEKT>_SKRIPTE_GEWECHSELT`), Schalter `--no-fetch`, die Proben aus `scripts/test-deploy-skripte.sh`
  (Abschnitt „update.sh: fetches the operating files itself“).
- **Offen (Entscheidung nötig):** Parallel schlägt PR #248 `deploy/common/` als gemeinsame Quelle vor (noch nicht
  gemergt, von keinem Skript genutzt). Vor der Übernahme in andere Projekte muss eine der beiden Quellen weichen.
- **Offen:** Die Abweichungs-Prüfung (Vergleich der Kopie mit dieser Quelle in der CI der anderen Projekte) kommt
  mit der Übernahme dort.

## 2026-12-22 – Vorabprüfungen einer Version laufen im Updateskript (Karte C8FE5D64)

- **Entscheidung:** `update.sh` (Compose und Swarm, auch `--dry-run`) führt die Prüfung selbst mit dem neuen Abbild aus,
  vor Bestätigung, Sicherung und Umschalten. Bei Fehler ändert sich nichts. **Grund:** Lino 22.12. 09:18: „Das soll das
  Update Skript machen“.
- **Ob ein Abbild etwas zu prüfen hat,** liest das Skript am Programm ab (wie bei der Kundentrennung). **Grund:** Das gilt
  auch für das schon veröffentlichte 0.23.0; ältere Abbilder würden bei unbekanntem Befehl den Server starten.
- **Keine Prüfung** bei Erstinstallation, gleichem Stand und beim Rückschritt auf den gemerkten Vorgänger. **Grund:** Ein
  Stand, der hier schon lief, hat sie hinter sich; 0.23.0 prüft auch schon umgestellte Daten.
- **`access preflight` meldet nach der Umstellung „nichts zu klären“.** **Grund:** „Nur vorgemerkt“ ist danach normal und
  hätte jedes spätere Update blockiert.
- **Trockenlauf:** lädt das neue Abbild und startet einen kurzlebigen Prüf-Container bzw. -Dienst, sonst ändert er nichts.

## 2026-12-22 – Statuszeile der Sicherheitsprüfung als Einstellung (Karte 4E74AE45, unsichtbarer Teil)

- **Entscheidung:** Ein Wert sichtbar/versteckt je Newsletter (Vorgabe versteckt) und je Einbindung eine eigene Wahl
  (Anmeldeseite, jedes Formular) oder „wie beim Newsletter“. Gespeichert in `signup_guard_settings` und `optin_ways`
  (Migration 0072, nur zusätzliche Spalten). **Grund:** Lino 22.12. 10:44 Punkt 3; „global“ heißt hier je Newsletter, wie
  alle Schalter des Anmeldeschutzes. Eine installationsweite Stufe gibt es nicht.
- **Entscheidung:** Das ausgelieferte Skript `/protection/api.js` (Zusatz `src/status_line.js`) fragt den Wert je Formular
  unter `/protection/v1/status-line` ab; er steht nicht im Einbau-Code. **Grund:** wirkt ohne neuen Code und ohne die
  Formulare aller Newsletter in ein gemeinsames Skript zu schreiben. Ohne Antwort bleibt die Zeile versteckt.
- **Entscheidung:** Sichtbar heißt: der Satz steht in der reservierten Meldungszeile unter dem Knopf (Einbau-Code und
  Anmeldeseite), nicht über dem Knopf. **Grund:** Ein Element, gleiche Formularhöhe (762A1AFE). Nur Code von vor 0.22
  zeigt die Zeile der Prüfung an ihrer alten Stelle.
- **Entscheidung:** Der Einbau-Code setzt kein `data-status` mehr (ändert 762A1AFE); ein eigenes `data-status` der Website
  hat Vorrang. **Folge:** Mit 0.22.0 bis 0.24.0 kopierter Code trägt `data-status="screen-reader"` und bleibt versteckt, bis er neu
  eingefügt wird.
- **Offen:** Der Schalter in der Verwaltung (Karte 93BCF6BA) folgt nach Linos Ja zum gebündelten Konzept
  (`brain/nl-visible-bundle-concept`); die Route dafür steht. Die eigenständige Torwache bekommt später denselben Wert.

## 22.12.2026 – „Wieder anmelden“ ohne Kunden-Ebene (Karte 3E487ABA, Lino: „Kunden gibt es nicht mehr“)

- **Entscheidung:** Die Zuordnung läuft über den Newsletter der Adresse: angemeldet wird bei dem, von dem sie sich
  abgemeldet hat (bei mehreren der zuletzt verlassene, den die Person am Knopf ändern darf). Die Meldung „geht noch
  nicht“ entfällt, in der Verwaltung und im Assistenten (`contact_resubscribe` kennt `newsletter`).
- **Grund:** Die Funktion setzte noch „ein Newsletter je Kunde“ voraus. Die Kunden-Ebene (`mandanten`, `mandant_id`)
  steht weiter im Code und wird hier nicht umgebaut.
- **Folge:** Der Bestätigungs-Versand findet den Newsletter über den offenen Link (`abos.confirm_token`). Das Protokoll
  nennt den Namen des Newsletters statt „Newsletter“.

## 2026-12-22 – Pfade englisch, alte Adressen bleiben gültig (Karte E6D09A52)

- **Entscheidung:** Alle Pfade sind englisch (`/admin/…`, `/subscribe`, `/confirm`, `/unsubscribe`, `/preregistration/…`,
  `/c/<kennung>/…`, `/photos/…`, `/theme.css`, `/api/…` samt Verwaltungs-Schnittstelle; `mandanten` heißt `customers`,
  `versaende` in der Schnittstelle `campaigns`). Die früheren Namen stehen nur noch in `src/legacy_paths.rs`.
  `/mcp`, `/.well-known/…`, OAuth, `/health`, `/healthz`, `/ready` sind unverändert. Query-Parameter, JSON-Felder,
  Werkzeug- und Befehlsnamen folgen mit Karte 94EAB215.
- **Alte Adressen:** Seitenaufrufe werden mit 307 samt Token weitergeleitet; POSTs und Dateien (Fotos, Farben, Icon)
  werden direkt bedient. `/verwaltung/` selbst wird ausgeliefert statt umgeleitet, weil eine installierte iPhone-App
  ihren Bereich nicht verlassen kann; im Browser wechselt die Adresse auf `/admin/`. Eine lebende Sitzung zieht beim
  ersten Aufruf auf den Cookie-Pfad `/admin` um.
  Weil der Browser das alte Cookie an `/admin` nicht mitschickt, fragt die Seite ohne Anmeldung einmal
  `/verwaltung/move-session` und bekommt die Sitzung so auch beim direkten Öffnen von `/admin` oder `/`.
- **Grund:** Vorgabe Lino (Code und Adressen englisch, Sichtbares deutsch). Links in verschickten Mails und ältere
  PHP-Kopien dürfen nie brechen.
- **Ersetzt:** die Aussage, dass die API-Pfade (`/verwaltung/api/versaende`) unverändert bleiben.

## 2026-12-22 – Abgeschaffte `.env`-Namen sind Hinweise (Karte EA751D25)

- **Entscheidung:** Die abgeschafften Namen stehen als feste Liste in `deploy/swarm/lib.sh` (`RETIRED_TO_ADMIN`,
  `RETIRED_FIXED`). `settings.sh` meldet sie als Hinweis, auch in ihnen stehende Passwörter, und bietet „Alte Zeilen
  aufräumen“ (`--cleanup`): auskommentieren mit Sicherung, Passwörter und Schlüssel löschen wie bei `--unset`.
  `update.sh` (Swarm und Compose) bietet das nach dem Lauf einmal an; bei Nein bleibt ein Kommentar in der `.env`.
  Ohne Terminal oder mit `--yes` ändert es nichts und nennt nur den Menüpunkt.
- **Grund:** Die Prüfung nannte sie Tippfehler und sperrte damit jede Änderung (HITL 22.12., v0.24.0), obwohl der
  CHANGELOG 0.17.0 sagt, sie schadeten nicht. Wer eine Variable abschafft, trägt sie in die Liste ein.

## 2026-12-21 – KI-Hilfe im Mail-Editor (Karte C9C4F5F2)
- **Nur Vorschläge:** Die KI-Hilfe (Mail neu schreiben, Text umschreiben/kürzen/verbessern, HTML reparieren) speichert
  nie etwas. Die Antwort kommt mit Vorher/Nachher, erst „Übernehmen“ ändert die Mail (ein Schritt „Rückgängig“). Test-Mail
  und Freigabe bleiben wie sonst. Grund: Linos Vorgabe; eine Mail an viele darf nie ungeprüft von einer KI kommen.
- **Eine Funktion, zwei Zugänge:** `ai_assist::suggest` ist die einzige Stelle, die Claude fragt. Die Oberfläche (Dialog
  „KI-Hilfe“, `POST /admin/api/ai-assist`) und das MCP-Werkzeug `ai_assist` rufen sie auf; beide brauchen „Versand
  bearbeiten“. Der Schlüssel wird nicht über den Assistenten gesetzt (ein Geheimnis gehört nicht in einen Chat), nur in der
  Oberfläche unter „Server“.
- **Schlüssel, Modell, Limit sind Einstellungen der Installation** (Seite „Server“, nur Betreiber, Passkey-Bestätigung wie
  bei den anderen Servereinstellungen): Schlüssel verschlüsselt in `einstellungen` (AES-256-GCM wie die Mailserver-
  Zugänge), nie angezeigt, nie im Protokoll (nur „Claude-Schlüssel geändert“), nie im Repo. Modell zur Wahl:
  `claude-sonnet-5-5` (Standard) oder `claude-opus-5-5`. Ohne Schlüssel ist der Knopf sichtbar gesperrt mit dem Hinweis
  „In den Einstellungen einrichten“ (Klick erklärt es und verweist für den Betreiber auf „Server“).
- **Limit je Person und Tag** (Standard 30, höchstens 1000), Tag nach Berliner Zeit, Tabelle `ai_usage` (nur Zähler,
  kein Inhalt). Ein fehlgeschlagener oder unbrauchbarer Aufruf zählt nicht (wird zurückgegeben).
- **Keine Empfängerdaten an Claude:** Die Anfrage kennt nur Beschreibung, Auswahl und Entwurfsinhalt; es gibt kein Feld
  für Empfänger, Entwurfsnummer oder Kunden. Ein Test prüft den gesendeten Text.
- **Vorschläge müssen brauchbar sein:** Bausteine werden wie beim Speichern geprüft (ohne Bild-Bausteine, nur https);
  HTML mit Skripten, Formularen, `javascript:` oder Ereignis-Attributen wird abgelehnt (422), nicht bereinigt. Fehler,
  Zeitüberschreitung, Ablehnung und Limit sagen in einfachen Worten, was los ist; kein Text der API erreicht die Person.
- **Rohes HTTP statt SDK:** Das offizielle Rust-SDK `anthropic` ist eine Beta mit eigenem HTTP/TLS-Stack; das Programm hat
  `reqwest` (rustls) schon, und die Multi-Arch-Images werden nur von der CI gebaut. Eine Anfrage `POST /v1/messages`
  (`anthropic-version: 2026-10-21`, `output_config.effort`, `fallbacks: "default"` mit Beta `server-side-fallback-2026-07-01`,
  ohne `temperature`/`budget_tokens`/Prefill) ist klein genug. Antworten stehen in `<result>…</result>`.
- **Testhaken:** `NEWSLETTER_CLAUDE_API_URL` und `NEWSLETTER_CLAUDE_TIMEOUT_MS` gelten nur im E2E-Bau; Tests und CI
  sprechen mit einer Fälschung, nie mit der echten API.
- **Migration** 0075 (`ai_usage`); beim Zusammenführen am 22.12. umnummeriert, weil 0067 bis 0074 vergeben sind.
- **Assistent-Zugang (OAuth):** `ai_assist` braucht den Scope „Im Chat arbeiten“ (`assistent.versenden`), nicht nur
  „ansehen“: Es ruft eine kostenpflichtige fremde API und verbraucht das Tageslimit, und ein Vorschlag ist nur zum Speichern
  nützlich. Grund: ein Token, das nur lesen darf, soll nichts verbrauchen.
- **Seite „Server“ bleibt ein Bildschirm:** Zwei Spalten, links Chat und KI (Assistent, Fotos aus dem Chat, KI-Hilfe),
  rechts das Netz (Mailserver im eigenen Netz, Proxys) und darunter „Speichern“. Die KI-Hilfe ist eine kleine Karte
  (Zustand, Modell, Limit) mit „Einrichten …“/„Ändern …“; Schlüssel, Modell, Limit und Entfernen liegen im Dialog mit
  eigenem „Speichern“. Grund: Übersichtsseiten dürfen bei 1280×800 nicht scrollen (Layout-Test), auch nicht mit der
  breiteren Schrift der CI; „Speichern“ im Seitenkopf brach dort in eine eigene Zeile um.

## 2026-12-21 – Absender und Domains neben den Mailservern (Karte CE415332)

- **Absender ist ein eigenes Objekt** (Tabelle `senders`): Name, Adresse, Antworten an, Mailserver, DKIM-Weg.
  Newsletter wählen einen Absender statt eines Mailservers; der Mailserver ist nur noch der Zugang (Host, Port,
  Anmeldung, Grenzen). Grund: Lino (HITL 12:47, 14:25); eine Domain mit ihren DNS-Einträgen gehört zum Absender,
  nicht zum Postausgang.
- **Migration ohne doppelte Felder:** je Mailserver ein Absender aus seinen bisherigen Absender-Spalten; der
  bisherige Standard wird Standard-Absender, die Zuweisung je Newsletter wird zur Wahl seines Absenders. Die alten
  Spalten bleiben für den Rückweg stehen (nur erweitern), gelesen wird nur noch `senders`. Die Sicht
  `customer_mailservers` liefert die Absenderfelder aus `senders`; der Versandweg bleibt dadurch unverändert.
  Doppelte Server aus Migration 0057 bleiben, aufräumen ist Linos Sache.
- **Mailserver mit Absenderfeldern anlegen** (Setup-Skripte, MCP `mail_server_save`, Seeds) legt seinen ersten
  Absender gleich mit an. Die Oberfläche fragt diese Felder nicht mehr ab; sie stehen unter „Absender“.
- **DKIM, zwei Wege (entschieden):** „Newslettersystem signiert selbst“: RSA 2048 je Absender, privater Schlüssel
  verschlüsselt gespeichert, Selector `nl<id>`, signiert relaxed/relaxed über From, To, Subject, Date, Message-ID,
  Reply-To, List-Unsubscribe, List-Unsubscribe-Post. „Schlüssel vom Mail-Anbieter“: nur Prüfung, optional mit
  Selector. Wechsel eigen → Anbieter löscht den Schlüssel, zurück erzeugt einen neuen. Signiert wird mit einem
  eigenen Signierer auf `ring` (RFC 6376), nicht mit `lettre`s DKIM: dessen Abhängigkeiten (`rsa` 0.9,
  `curve25519-dalek` 4) haben offene Sicherheitsmeldungen; Schlüssel erzeugt `rsa` 0.10. Ein Unit-Test prüft die
  Unterschrift unabhängig mit dem veröffentlichten Schlüssel.
- **DNS-Prüfung zieht vom Mailserver zum Absender** (ersetzt den DNS-Teil von 535C313E): „Verbindung testen“ prüft
  nur noch die Verbindung. SPF-Vorschlag: bekannter Anbieter per `include:`, ein als IP-Adresse eingetragener
  Server per `ip4:`/`ip6:` (`a:<IP>` wäre ungültig), sonst `a:<host>`; ein vorhandener
  Eintrag wird ergänzt, nie verdoppelt. Ohne Betreiberrecht kein Wert aus dem Host (Zugangsdaten). DMARC-Vorschlag
  `p=none` mit `rua` an „Antworten an“, sonst die Adresse. Der Stand je Absender (eingerichtet, fehlt noch, nicht
  geprüft) wird gespeichert, damit Listen ohne DNS-Abfrage auskommen. Ein Eintrag im Zustand „offen“ (vorhanden,
  aber von hier nicht zu bestätigen) zählt nicht als „fehlt“, sondern als „nicht bestätigt“; Kasten und Warnung
  sagen dazu „kann trotzdem stimmen“ wie die Zeile selbst.
- **Versandbericht nennt den Mailserver, nicht den Absender (entschieden nach der Abnahme f-5d82ede1):** Der Bericht
  hält fest, über welchen Weg ein Versand hinausging; die Absenderadresse steht in jeder verschickten Mail und im
  Entwurf. Den Absender zusätzlich im Bericht zu speichern hieße, ihn beim Versand festzuschreiben, damit ein später
  geänderter Absender den alten Bericht nicht verfälscht. Das ist eine eigene kleine Karte, wenn Lino es möchte.
- **Warnung beim Senden:** Test-Mail und Freigabe (Oberfläche und MCP) nennen, was bei der Domain fehlt; senden
  geht trotzdem. Grund: Lino setzt die DNS-Einträge selbst, und ein fehlender Eintrag soll keinen Versand sperren.
- **MCP:** `mail_server_assign` und `mail_server_default` entfallen; neu `senders`, `sender_dns`, `sender_assign`
  (Recht „Mailserver einrichten“) sowie `sender_save`, `sender_default`, `sender_delete` (nur Betreiber).

## 2026-12-22 – Absender nach `main` gemergt (Karte CE415332)

- **Migration heißt `0073_senders.sql`** (vorher 0067, kurz 0072). Grund: `main` belegt 0067 bis 0072; der Branch war nie
  veröffentlicht, keine Installation hat die alte Nummer.
- **Rollen (0071) gelten für Absender wie für Mailserver:** Lesen, Zuweisen und Prüfen mit `mailserver.verwalten`,
  Anlegen, Ändern, Löschen und Standard nur für die Verwaltung aller Newsletter. `mail_server_assign` und
  `mail_server_default` entfallen zugunsten von `sender_assign` und `sender_default`. Grund: jede Funktion nur einmal.

## 2026-12-22 – The image smoke is an update run from the previous release (card CE415332)

- **Decision:** `scripts/smoke.sh` sets up the installation with the published v0.24.0 image (mail server stored as
  its administration does it), then starts the built image on the same database and requires the default sender
  and the confirmation mail. Nothing is entered again after the update.
- **Why:** After the senders migration (0073) the old smoke inserted a mail server without a sender and failed. The
  program was right: every existing mail server becomes a sender. The smoke now proves exactly that, per architecture,
  instead of copying the new schema by hand.

## 2026-12-22 – Anmelde-Mails, Restteile: Stufe F der Anmeldeseite (Karte DD603CB1)

- **Keine Vormerk-Mail:** Von den drei Mails im Konzept gibt es Bestätigung und Willkommen. „Vormerken“ ist entfallen
  (Lino 20.12., Review 0FA3476B), Tags lösen keine eigene Bestätigung aus (Karte 2C527233). Es wird keine nachgebaut.
- **Einleitung:** bis 1.000 Zeichen mit Zeilenumbrüchen (Migration 0074, nur breitere Spalten). Überschrift und Thema
  bleiben einzeilig bis 200 Zeichen. **Grund:** angenommenes Konzept (Review 6193FF62), Stufe F.
- **Satz neben dem Häkchen:** unter „Einstellungen“ und für den Assistenten nur zum Lesen, mit Stand. Die Seite selbst
  schreibt ihn in `App.svelte`, der Server baut ihn in `newsletter::consent_sentence`; der Browser-Test vergleicht
  beide. **Grund:** Der Satz ist der Nachweis der Einwilligung und bleibt Teil des Programms.
- **Konzept im Repo:** `docs/konzept/signup-mails.md` liegt jetzt auf `main` (der Code verwies schon darauf).

## 22.12.2026 – Vergleich nennt Bildnamen, „Speichern“ antwortet (Karte 8F14B715, Befunde N5 und N6)

- **Entscheidung:** Der Vergleich nennt Bilder mit Dateinamen und Beschreibung, nie mit `cid:`- oder `/media/`-Adresse;
  „in die Mail eingebettet“ steht dabei, damit auch nur diese Änderung sichtbar bleibt. **Ändert** die Entscheidung der
  zweiten Nachbesserung („nennt Bildadressen“). Ziele fremder Links stehen weiter als Adresse da.
- **Entscheidung:** Nach „Speichern“ bzw. „Gespeichert“ zeigt der Knopf vier Sekunden lang „Fassung gesichert“ (auch am
  Handy sichtbar, ohne Mauszeiger). Die nächste Änderung nimmt die Antwort sofort zurück.
- Der Satz im Dialog „Empfänger abmelden?“ (Karte 3E487ABA) war schon korrigiert (e8d90998, PR #282).

## 2026-12-22 – System-Mails: Rand wie die Seiten, Artikel beim Absendernamen (Karte 8179E54A)

- **Rand:** Text, Knopf und Fuß der vier System-Mails sind wie auf den Leserseiten eingerückt (48 px, am Handy 24 px);
  das Logo bleibt bei der halben Logobreite, die Seiten bleiben unverändert. **Grund:** Lino 22.12.: „Ab Bild 5 sieht
  das mit dem rand links stimmiger aus“.
- **Artikel:** „von/bei <Absender>“ in Mails und Seiten an Leser bekommt den Artikel aus dem ersten Wort des Namens
  („…praxis“, „…klinik“ → „der“; „…verein“, „…zentrum“, „…institut“ → „vom/beim“). Nur sichere Wörter stehen in der
  Liste, alle anderen Namen bleiben ohne Artikel. **Grund:** kein neues Feld, das jemand ausfüllen muss, und keine
  Kundendaten im Programm. Gilt auch für „von {{customer}}“ in eigenen Texten.
- **Nicht geändert:** der Satz neben dem Häkchen auf der Anmeldeseite (Nachweis der Einwilligung).
- **Warteseite:** „Wer schon angemeldet ist, muss nichts weiter tun.“ Manche Formulare schicken Angemeldeten eine
  Mail, die Seite verspricht darum nichts mehr über E-Mails (und verrät weiter nicht, wer angemeldet ist).

## 2026-12-22 – HIG-Prüfung der Verwaltung: 44 px nur bei Touch, Editor und Menü ausgenommen (Karte FF25E07D)

- **Entscheidung:** Die Mindestgröße 44 × 44 px gilt per `@media (pointer: coarse)` für Knöpfe, Knopf-Links, Felder und
  Reiter im Inhalt und in der Kopfzeile. Rechner mit Maus bleiben unverändert. Editor (7A0B5C05, BDCDE5EA) und Seitenmenü
  (BB05585F) werden in eigenen Karten umgebaut und bekommen nur Befunde (`docs/hig-pruefung.md`).
- **Grund:** Apple-HIG-Trefferfläche, ohne die auf 1280 × 800 passenden Seiten höher zu machen und ohne Konflikte mit den
  laufenden Umbauten.

## 22.12.2026 – Editor: Feinschliff Speichern-Knopf und Liste der Fassungen (Karte 7A0B5C05)

- **Vergleich und Bestätigung** hat die Nachbesserung zur Karte 8F14B715 (PR #289) schon gebaut (Bildnamen statt Adressen,
  „Fassung gesichert“). Sie bleibt; keine zweite Lösung (Vorschaubilder verworfen).
- **Knopf:** Bei gespeichertem Entwurf „Fassung festhalten“ statt „Gespeichert“. **Grund:** Der Knopf nennt, was er tut.
- **Liste:** Der oberste Eintrag heißt „Jetziger Stand“, wenn er gleich ist (kein „Wiederherstellen“); sonst „Danach
  geändert: …“. Dafür lädt der Dialog die Fassungen (höchstens 30) nacheinander. **Grund:** N7; kein Datenmodell.

## 2026-12-22 – Page transitions: only the new page is shown, wide pages are wide while loading (card 2B88EEE3)

Changes the decision of 2026-12-21 (card FCE7E435) "old page out in 120 ms".

- **Decision:** During a page change the old page is not drawn at all; only the new one fades in and slides 28 px in
  200 ms. Directions, reduced motion and browser support stay as they were (`verwaltung.css`, "Page transitions").
- **Decision:** A page that ends up wide carries the class `page-wide`, also on its loading placeholder (draft, mail to
  readers), so its width is set in the same moment as the page change and not again when the content arrives.
- **Grund:** Lino 22.12.: „Da überlagert sich das teils“, „Und wenn die Seite dann breiter wird buggt das auch rum“. The
  cross-fade showed both pages half transparent, the old picture was scaled to the new width, and "Mails an Leser"
  widened only after loading.
- **Checked, unchanged:** The loading placeholder appears 200 ms after the page change starts, so it fades in as the
  slide ends and lies over no other content (`Laden.svelte`). When the content arrives, the width stays; the inner
  arrangement still changes, because the placeholder of the draft and of "Mails an Leser" is a generic form.
- **Test limit:** Headless WebKit does not photograph the new page during a view transition (also not on a minimal
  page), so the mid-change pictures from WebKit only show that the old page is gone.

## 2026-12-22 – „Text ändern“ in Mails aus Bausteinen (Karte BDCDE5EA)

- **Derselbe Reiter, kein zweiter Weg:** Baustein-Mails bekommen „Text ändern“ (dieselbe Oberfläche wie eingefügtes
  HTML) statt eines zweiten Eingabewegs auf der Fläche von „Gestalten“. Ersetzt „Nicht für Mails aus Bausteinen“ vom
  21.12. für die Verwaltung; der Assistent ändert Bausteine weiter mit `entwurf_speichern` (`blocks`).
- **Die Änderung geht in den Baustein, nicht ins HTML:** `campaigns/text-edit` nimmt `blocks`; `src/mail_blocks/places.rs`
  ersetzt nur die getippte Stelle im Markup, HTML und Textfassung baut der Baukasten wie bisher.
- **Formatierung bleibt:** Eingaben, die das Markup verändern würden (etwa `**`), und das Leeren einer Stelle werden mit
  Hinweis abgelehnt. Grund: Fett, Kursiv, Link und Liste dürfen beim Tippen nicht unbemerkt kippen.
- **Wo:** Entwürfe und Mails unter „Mails an Leser“, nicht die Leserseiten (die ändert man in ihren Bausteinen; 106CCA0B
  für eingefügtes HTML dort bleibt offen).
- **Nachbesserung nach der Abnahme:** Das Adressfeld eines Links liegt unter dem Link auf der Mail, Meldungen stehen
  darunter. **Grund:** Nichts darf die Mail unter der Maus verschieben (Doppelklick).
- **Abgelehnt heißt nicht gespeichert:** Speichern, Test-Mail, Freigabe und Übernehmen sind gesperrt; Wechsel der Art
  und Rückgängig fragen vorher. Die übrigen Eingaben einzeln zu übernehmen wäre ein eigener Ausbau und ist nicht gebaut.

## 2026-12-22 – Verwaltungsmails gestaltet: erst Entwurf (Karte 4CCE1B92)

- **Entscheidung:** Ein gemeinsames Layout (`src/admin_mail.rs`) auf dem Rahmen der System-Mails: Akzentstrich und
  Absendername, Überschrift, Text, ein Knopf, Gültigkeit, Link zum Kopieren; nichts wird nachgeladen. Vorerst nur
  Einladung und Versandbericht, die übrigen Mails folgen nach Linos Ansicht.
  **Grund:** Karte: zuerst Entwurf; der Rahmen ist schon hell, dunkel und Outlook-tauglich aufgebaut.
- **Entscheidung:** Der Versandbericht bekommt den Knopf „Bericht ansehen“ (`/verwaltung/campaigns/<id>`), der Link
  steht auch in der Textfassung. **Grund:** Die Mail soll einen klaren Knopf haben; Text und HTML sagen dasselbe.

## 2026-12-22 – Links aus Mails nennen den Newsletter (Karte 4CCE1B92, Abnahme)

- **Entscheidung:** Der Berichtslink ist `/admin/campaigns/<id>?newsletter=<id>`. Die Oberfläche merkt sich den
  Newsletter für diesen Reiter und entfernt den Zusatz aus der Adresse. **Grund:** Ein aus der Mail geöffneter Reiter
  nahm sonst den ersten Newsletter der Person und fand den Versand nicht.
- **Entscheidung:** Der Hinweis „Was tun?“ nennt „Empfänger hinzufügen“ (Mail und Assistent). **Grund:** Er behauptete,
  Adressen ließen sich nicht eintragen; die Verwaltung kann das.

## 2026-12-22 – Entwurf der Verwaltungsmails freigegeben, gemergt (Karte 4CCE1B92, f-25cb9645)

- **Entscheidung:** PR #275 geht nach `main`. **Grund:** Der Entwurf ist laut Auftrag freigegeben. Die Mails übernehmen
  dabei den inzwischen eingerückten Rahmen der System-Mails; die übrigen Verwaltungsmails folgen getrennt.

## 2026-12-22 – Unterseiten bleiben im Ladezustand: Ursache und Zeitgrenze (Karte 360BE715)

- **Ursache (nachgestellt):** Bricht der Browser eine laufende Anfrage ab (neu laden, Tab schließen, Newsletter
  wechseln), verwarf der Server sie mitten im Lesen einer Datenbankantwort. Die Verbindung war danach unbrauchbar, und
  ihr Platz im Vorrat (10) kam nicht zurück. Mit jedem verlorenen Platz warten alle Seiten länger; ohne freien Platz
  antwortet nichts mehr, bis die Gesundheitsprüfung im Swarm das Programm neu startet. Im Swarm mit 1 ms Weg zur
  Datenbank reichten 75 abgebrochene Seitenaufrufe. Spur im Log: „error occurred while testing the connection
  on-release“ und „pool timed out while waiting for an open connection“.
- **Entscheidung:** Jede Anfrage läuft auf dem Server zu Ende, auch wenn niemand mehr wartet (`run_to_the_end` in
  `web.rs`, äußerste Schicht); die Prüfung hinter `/ready` ebenso. **Grund:** behebt es für alle Wege an einer Stelle,
  und eine Änderung bleibt nie halb liegen.
- **Zweite Ursache (nachgestellt):** Bei schnellem Hin und Zurück lief der ältere Seitenwechsel nach dem neueren und
  zeigte dauerhaft die falsche Seite. Ein Seitenwechsel liest die Adresse jetzt erst, wenn er wirklich läuft
  (`showAddress` in `api.svelte.ts`).
- **Ausgeschlossen:** Leerlauf. Im lokalen Swarm (nginx mit HTTP/2, Routing Mesh) luden alle Seiten nach 17 Minuten
  Pause in rund 0,2 s; das Programm fragt die Datenbank alle 5 Sekunden, die Verbindungen ruhen also nie lange.
- **Zeitgrenze:** Lesende Anfragen 10 s, dann genau eine stille Wiederholung, danach Meldung mit „Erneut versuchen“.
  Wiederholt wird nur, wenn keine brauchbare Antwort kam (Zeit, Verbindung, abgeschnitten, kein JSON); einen Fehler, den
  der Server selbst nennt, zeigt die Seite sofort. **Ändert** „Kein automatisches Wiederholen“ vom 16.12.
  (Karte 6665C074), wie auf der Karte gewünscht.
- **Schreibende Anfragen** werden nie wiederholt und haben keine Zeitgrenze (ein Import dauert Minuten). Ist ihre
  Antwort unlesbar, bittet die Seite, neu zu laden und nachzusehen, statt „gespeichert“ zu behaupten. Vorschauen
  (POST, ändern nichts) haben 20 s, ohne Wiederholung.
- **„Zuletzt benutzt“ einer Sitzung** wird höchstens einmal je Minute gespeichert, vorher bei jeder Anfrage. **Grund:**
  Alle Anfragen einer Person warteten auf dieselbe Zeile; unter Last gemessen bis 6 s. Die Abmeldung nach 8 Stunden
  Leerlauf kommt dadurch höchstens eine Minute früher.
- **Verlassene Seite:** Ihre Leseanfragen werden abgebrochen, damit eine langsame nicht die nächste Seite aufhält.

## 2026-12-22 – Eine Funktion für die deutsche Uhrzeit (Karte 299AC13E)

- **Entscheidung:** `german_time` in `src/german_time.rs` ist die einzige Umrechnung von UTC nach deutscher Zeit
  (dazu `midnight_utc` für die Gegenrichtung „Tagesbeginn“). Alle Anzeigen und Kalendertage gehen darüber.
  **Grund:** An sieben Stellen stand die Umrechnung einzeln, zwei hatten sie vergessen.
- **Verwaltung:** zeigt Zeiten immer in deutscher Zeit, auch wenn der Rechner auf eine andere Zone steht.
  **Grund:** Verwaltung und Assistent nennen für dasselbe Ereignis dieselbe Uhrzeit.
- **Antworten an den Assistenten:** Alle Zeitfelder der Daten tragen die deutsche Zeit mit Abstand zu UTC
  (`…+01:00`), umgestellt an einer Stelle (`german_stamps` in `src/mcp.rs`). **Grund:** Der Assistent liest oft die
  Daten statt des Textes. Schreibweise im Text wie in der Verwaltung: „16.01.2026, 00:30 Uhr“.
- **Einzelne Versände** in der Übersicht stehen unter dem deutschen Tag; nur die Summen je Tag bleiben UTC.
- **Bleibt UTC:** CSV-Exporte (Spalten sagen „(UTC)“ bzw. sind Datenaustausch) und die Tage der Übersichts-Diagramme.
- Schon protokollierte Einträge „abgemeldet seit …“ werden nicht nachträglich geändert.

## 2026-12-23 – Laborglas-Look: alle übrigen Seiten (Karte 5FD682EB)

- **Entwürfe und Versände als Umschläge** (Vorlage): Betreff im Fenster als Titel des Eintrags, darunter Zustand, Datum und
  Zahlen. Der Zustand steht damit am Handy unter dem Umschlag statt neben dem Betreff. Mehrfachauswahl sitzt als Haken in
  der Ecke des Umschlags. **Grund:** Vorlage; nichts doppelt (Betreff nur einmal).
- **Anmelde- und Einrichtungsseiten der Verwaltung** ohne Akzentfarbe der Einstellungen (Orange als Hauptknopf). Das ersetzt
  das „vorerst“ aus Teil 1. **Grund:** Sie gehören zur Verwaltung; die Seiten und Mails der Leser behalten ihre Farbe.
- **Gebaut auf** `brain/laborglas-pages-5fd682eb` mit Teil 1 darin; damit sind alle Seiten umgestellt, der Zusammenführung
  nach `main` steht die Bedingung aus Teil 1 nicht mehr entgegen.

## 2026-12-23 – Laborglas-Look, Teil 1: Grundgerüst und Übersicht (Karte E8A95BD2)

- **Entscheidung (Lino 23.12., zur dritten Fassung des Entwurfs: „Ja bitte bauen“):** Ersetzt die ruhige dunkelblaue
  Fassung (`brain/calm-design`), deren Rahmen übernommen ist. Gebaut wird auf dem Sammelzweig
  `brain/laborglas-ui-e8a95bd2`; nach `main` erst, wenn alle Seiten umgestellt sind. Grund: kein Mischzustand im Release.
- **Farbregel:** Orange nur für Hauptknopf, Symbol des aktuellen Bereichs, Diagramme und Fortschritt, wichtigste Zahl je
  Ansicht. Petrol nur für die zweite Datenreihe (Abmeldungen). Rot nur für Gescheitertes, ein kleiner gelber Punkt für
  Unbestätigt, alles andere grau. Alle Farben stehen in `frontend/src/verwaltung/tokens.css`.
- **Die Akzentfarbe aus den Einstellungen färbt die Verwaltung nicht mehr,** nur noch Anmeldeseite, Leserseiten und Mails des
  Kunden (unverändert) sowie vorerst den Rahmen der Verwalter-Anmeldung. Grund: Farbregel.
- **Schrift:** National Park für Überschriften und Zahlen, selbst gehostet (`frontend/src/verwaltung/fonts/`, OFL, die Lizenz wird
  mit ausgeliefert und ist im Kopf der Seite verlinkt); Text in der Schrift des Geräts. Die CSP der Verwaltung erlaubt
  dafür `font-src 'self'`.
- **Gerüst:** Am Rechner schwebt die Seitenleiste, eine obere Leiste gibt es nicht. Handy und Tablet: Leiste mit „Menü“, am
  Handy die vier Hauptbereiche unten, am Tablet oben. Im Mail-Editor entfällt die untere Leiste, dort sitzt der
  Speichern-Knopf. Keine Luftpostborte und kein farbiges Newsletter-Icon in der Leiste mehr (steht nicht in der Vorlage);
  das Icon bleibt in Browser-Reiter, Startbildschirm und Anmeldung.
- **Was der Vorlage fehlt, sitzt ruhig:** Newsletter wechseln im Kopf der Seitenleiste (der Name ist die Auswahl),
  Einklappen und Abmelden als graue Symbole neben „Darstellung“ und dem eigenen Namen.
- **Übersicht, ändert „drei Diagramme“ vom 21.12.:** Zwei Diagramme wie in der Vorlage; die Großansicht der Versände öffnet sich über
  „Versände vergleichen“ in der Karte „Letzter Versand“. Abmeldungen stehen unter der Nulllinie (gleicher Maßstab) statt
  schraffiert auf den Anmeldungen, so bleiben sie auch ohne Farbsehen unterscheidbar. Der Satz „Die Achse beginnt nicht bei
  0“ steht in der Großansicht. „Noch offen“ nimmt den Platz der Zeile „Keine Hinweise“ ein.
- **„Neuer Entwurf“** steht oben auf der Übersicht (Vorlage) und ersetzt „Ersten Entwurf schreiben“. Fehlt der Mailserver, ist
  er grau, weil dann „Mailserver einrichten“ der Hauptknopf ist.
- **Bei 1280 × 800** sind Diagramme und Menüzeilen etwas niedriger als in der Vorlage, damit alles ohne Scrollen passt
  (Entscheidung vom 21.12. gilt weiter).

## 2026-12-23 – Empfänger hinzufügen und Adresse ändern im Assistenten (Karte C3108FCC)

- **Entscheidung:** Zwei Werkzeuge `contact_add` und `contact_change_address` mit dem Chat-Recht und demselben Recht wie
  in der Verwaltung (`kontakte.anlegen` bzw. `kontakte.aendern`). Die Schritte hinter „Empfänger hinzufügen“ liegen in
  `abos.rs` (`plan_add_recipient`, `add_recipient`) und werden von beiden benutzt; „Adresse ändern“ nutzt wie bisher
  `adresse_aendern`. **Grund:** Karte; keine zweite Fassung der Regeln.
- **Entscheidung:** Immer mit Bestätigungs-Mail, ohne Rückfrage-Code; „nur auf ausdrücklichen Wunsch“ steht in der
  Anleitung und den Werkzeugbeschreibungen. **Grund:** Wie `contact_resubscribe`; vor dem Klick ist niemand angemeldet.
- **Entscheidung:** Gesperrte (gelöschte) Adressen nur mit `unblock` und dem Recht zum Löschen. **Grund:** dieselbe
  Regel wie in der Verwaltung.
- **Offen:** „Adresse ändern“ hat weder in der Verwaltung noch hier eine Grenze je Empfänger (Hinzufügen: 15 Minuten,
  5 in 24 Stunden); jeder Aufruf schickt eine Mail.

## 2026-12-23 – Anzahl der Sicherungen nicht in `.env.example` (Karte CEA6587A)

- **Entscheidung:** `NEWSLETTER_BACKUP_KEEP` steht nicht in der Vorlage. Voreinstellung 14 in `scripts/backup-db.sh`,
  ändern mit `settings.sh --set`, vorhandene `.env`-Einträge werden weiter gelesen.
- **Grund:** Lino: in `.env` nur, was vor dem Start feststehen muss.

## 2026-12-22 – KI-Hilfe: Modelle 5.6 und Haiku (Karten 7A49BD4F, B839C706)

- **Entscheidung:** Zur Wahl stehen `claude-sonnet-5-6` (Standard), `claude-opus-5-6` und `claude-haiku-5-5`; das ersetzt
  die 5.5-Auswahl vom 21.12. **Grund:** Lino (22.12. 22:23); ein Haiku 5.6 gibt es nicht.
- **Gespeicherte 5.5-Werte** werden beim Lesen auf den Nachfolger abgebildet, ohne Migration. **Grund:** Beim Rückweg
  auf das vorige Abbild bleibt der Wert dort gültig.
- **Haiku 5.5 ohne `fallbacks`** und ohne den Beta-Kopf dazu; eine Ablehnung wird wie sonst gemeldet. **Grund:** Für
  Haiku gibt es keinen serverseitigen Fallback (Skill claude-api). `effort` (`low`/`medium`) gilt für alle drei,
  `thinking` und Sampling-Parameter werden bei keinem gesendet.

## 2026-12-22 – DKIM-Unterschriften prüft in den Tests ein fremder Prüfer (Karte 5F2552BF)

- **Entscheidung:** `mail-auth` (nur Test-Abhängigkeit) prüft die Unterschrift, auch nach dem SMTP-Weg gegen Mailpit
  (`tests/gemeinsam/dkim_check.rs`).
- **Grund:** Der eigene Nachbau im Test hatte denselben Fehler wie die Unterschrift (Leerzeichen am Zeilenanfang
  entfernt, RFC 6376 §3.4.4 verlangt eines) und war deshalb grün.

## 2026-12-22 – `git pull` im Release-Stand holt den eigenen Tag (Karte CA9FF6D9)

- **Entscheidung:** Steht der Ordner auf `deploy-<Version>`, zeigt `remote.origin.fetch` auf genau diesen Tag, sonst auf
  den Branch `deploy` (`scripts/pull-deploy.sh`). `git pull` meldet dort „Already up to date“.
- **Grund:** Der Release-Commit liegt neben dem Branch. Ihn in die Linie von `deploy` zu nehmen hilft nicht: Die
  Server-Klone sind ohne Geschichte (`--depth 1`), Git kennt die Abstammung dort nicht (im Test nachgestellt).
- **Grenze:** Ein Server, der noch mit den Skripten bis 0.26.0 auf einem Release steht, meldet es bis zum nächsten
  `update.sh` weiter; das ändert kein neues Release nachträglich.

## 2026-12-23 – v0.26.1 baut auf v0.26.0 auf, nicht auf main (Karte 5F2552BF)

- **Entscheidung:** Das Patch-Release entsteht auf dem Branch `release/0.26.1` ab `v0.26.0` und enthält nur den
  DKIM-Fix und den `git pull`-Fix. **Grund:** `main` hat seit v0.26.0 die Migration `0076` (PR #277); ein Patch gegen
  eine Störung soll die Datenbank nicht umstellen.

## 2026-12-23 – Eigener Schlüssel: nie ohne Unterschrift senden, Selector per Migration 0077 (Karte 5F2552BF)

- **Entscheidung:** Im Weg „eigener Schlüssel“ ist der Selector immer `nl<id>` und bleibt bei jeder Änderung. Fehlen
  Selector oder Schlüssel, wartet die Mail mit einer Meldung, statt unsigniert rauszugehen. Bestehende Absender
  repariert die Migration `0077`.
- **Grund:** Das Ändern eines Absenders leerte den Selector, die Mails gingen ohne Unterschrift raus.
- **Zu v0.26.1:** Es enthält damit genau eine Migration (`0077`, ändert nur Daten, kein Schema). Die Nummer lässt
  `0076` von `main` frei; das spätere Update auf `main` spielt `0076` nachträglich ein.

## 2026-12-22 – Testläufe räumen hinter sich auf (Karte D8A5B081)

- **Entscheidung:** Jeder Testlauf (Testprozess) nennt seine Datenbanken `t_<Lauf>_<Zufall>` und hält, solange er
  lebt, die Datenbanksperre `newsletter_testrun_<Lauf>`. Am Ende löscht er seine Datenbanken; der nächste Lauf löscht
  nur die, deren Sperre frei ist. **Grund:** Rund 2.200 liegengebliebene Datenbanken (12 GB). Eine Sperre gibt der
  Server auch nach `kill -9` frei, Alter oder Prozessnummern müsste man raten.
- **Entscheidung:** Datenbanken alter Testläufe (`t_<16 Zeichen>`, ohne Sperre) werden erst gelöscht, wenn alle ihre
  Tabellen älter als 6 Stunden sind und niemand verbunden ist; leere bleiben. **Grund:** Ein Lauf mit altem Stand
  kann gleichzeitig laufen.
- **Entscheidung:** Tests und Skripte nennen dem Programm ihre Prozessnummer (`NEWSLETTER_EXIT_WITH_PARENT`); ist der
  Prozess weg, endet das Programm. Nur im E2E-Bau. **Grund:** Nach `kill -9` läuft kein Aufräumen im Aufrufer mehr,
  Server liefen tagelang weiter.

## 2026-12-23 – Probe der eigenen DKIM-Unterschrift unter „Absender“ (Karte F3B00450)

- **Entscheidung:** Die Seite eines Absenders mit eigenem Schlüssel schickt eine Test-Mail an die angemeldete Person
  und prüft die zurückgegebene Original-Mail (Datei oder eingefügt) gegen den bei der Domain veröffentlichten
  Schlüssel. Es wird nichts gespeichert. **Grund:** Lino 22.12.: „Jetzt umsetzen“. Das Programm liest noch kein
  Postfach; die angenommene Prüf-Mail mit Abruf per IMAP (19.12., Paket C) setzt den ungebauten Abruf voraus. Wird er
  gebaut, ersetzt er das Zurückgeben an derselben Stelle, ein zweiter Prüfweg entsteht nicht.
- **Entscheidung:** Geprüft wird mit `mail-auth` (jetzt Laufzeit-Abhängigkeit, Backend `rust-crypto`), nicht mit dem
  eigenen Signierer. **Grund:** Ein Nachbau hätte denselben Fehler wie die Unterschrift (siehe 5F2552BF).
- Die Erklärung „An einer echten Mail prüfen“ bleibt nur beim Schlüssel des Mail-Anbieters.

## 2026-12-23 – Versandbericht: Link zum Empfänger entscheidet der Server (Karte 4A197F8C)

- **Entscheidung:** Der Bericht liefert zu einer nicht zustellbaren Adresse nur dann `recipient_id`, wenn die Person
  diesen Empfänger öffnen darf (Recht `kontakte.lesen`, dieselbe Bedingung wie die Empfängerseite). Die Oberfläche
  zeigt dann einen Link, sonst Text.
- **Grund:** Nur eine Stelle prüft das Recht; ein Empfänger, der inzwischen zu einem anderen Newsletter gehört,
  bekommt so keinen Link auf „Nicht gefunden“. Die Mail „Versand abgeschlossen“ und der Assistent bleiben unverändert.

## 2026-12-23 – Tests starten das Programm nur an einer Stelle (Karte D8A5B081, Abnahme)

- **Entscheidung:** Die E2E-Tests starten das Programm ausschließlich über `program_command()`; ein Test prüft das.
  Wer selbst einen Testlauf abbricht, räumt danach sofort auf (`testdb::sweep_dead_runs`). **Grund:** Ein zweiter
  Startweg ohne Elternprozess ließ nach `kill -9` einen Server zurück, und der Abbruchtest selbst einen Rest.

## 2026-12-22 – Adresse der Anmeldeseite änderbar, frühere gelten weiter (Karte 088F4FEA)

- **Angenommen:** `docs/konzept/address-and-paths.md` (Branch `brain/address-concept-088f4fea`), laut Auftrag am 20.12. von
  Lino angenommen, gebaut nach den Empfehlungen: erster Newsletter ohne Zusatz, frühere Adressen für immer, ein Fenster
  „Bearbeiten“ (Variante A). Ersetzt „wartet auf Lino“ (19.12.) und „Der Pfad ist fest“ (21.12., Karte AB3A585F).
  Die eigene Domain je Newsletter (9BE7E000) war schon gebaut und bleibt, wie sie ist.
- **Entscheidung:** Ändern dürfen nur Personen, die alle Newsletter verwalten (wie im Konzept); wer nur
  `newsletter.bearbeiten` hat, benennt weiter nur um. **Grund:** Die Adresse ist über alle Newsletter eindeutig.
- **Entscheidung:** Der Assistent heißt `newsletter_address_set` (Konzept: `customer_slug_set`). **Grund:** „Kunden gibt es
  nicht mehr“ (22.12.).
- **Entscheidung:** Die Tabelle `former_customer_slugs` enthält nur frühere Kurznamen; der gültige steht weiter am
  Newsletter. Beim Löschen wandern sie nach `deleted_customers` und bleiben gesperrt.
- **Entscheidung:** Ein Update statt zwei. **Grund:** Die englischen Pfade (E6D09A52) sind schon in main; nach einem
  Rückweg fehlen nur Links mit einem inzwischen geänderten Kurznamen (steht im CHANGELOG).
- **Offen (23.12., Abnahme B2):** Das Konzept sah zwei Updates vor (Frage 5). Ob das eine reicht, ist als Rückfrage
  gemeldet; bis zur Antwort gilt ein Update. **Grund:** Bei zwei müsste ein Release ohne die Änderungsfunktion vorangehen.


## 2026-12-23 – Entwurf: Spam-Einschätzung steht in „Versand“ oben (Karte 6EB41730)

- **Entscheidung:** In der Spalte „Versand“ steht die Spam-Einschätzung als Erstes, darunter Empfänger, Absender und
  Textfassung. Test-Mail, Code und Freigabe bleiben unten fest. Geht die Spalte unter ihrem Rand weiter, steht in
  einer eigenen Zeile darunter „Mehr darunter“ (verdeckt nichts, ein Klick blättert weiter).
- **Grund:** Bei 1280×800 bleiben über dem Freigabe-Block rund 300 px. Unter Empfängern und Absender war die
  Einschätzung mitten im Satz abgeschnitten. Die Zahl der Empfänger steht zusätzlich im Freigabe-Knopf, sie geht beim
  Umstellen also nicht aus dem Blick. Ersetzt die Reihenfolge aus dem Eintrag zur Entwurfsansicht (Karte 75584588).
- **Breite:** Die Spalte ist 19 rem breit (vorher 17), der Erklärtext der Warnungen klein (`text-xs`), damit zwei
  Warnungen bei 1280×800 ganz passen. Auf 19 rem verliert der Editor 32 px.

## 2026-12-23 – v0.26.3: die schweren Funde aus der Fehlersuche (Karte 37740B08)

- **Entscheidung:** v0.26.3 entsteht wie v0.26.1 auf `release/0.26.3` ab `v0.26.2` und enthält nur diese acht
  Behebungen, ohne Migration. **Grund:** Auftrag; `main` hat Neues samt Migrationen.
- **Entscheidung:** Die Freigabe friert neben Absender auch die Unterschrift ein (`approved_config.signature`, der
  Schlüssel verschlüsselt wie in `senders`; der Schlüsselwechsel erfasst ihn). Früher freigegebene Versände suchen sie
  über die Absenderadresse. **Grund:** „Freigegebene Versände behalten Absender und Server“; spätere Änderungen am
  Absender dürfen weder fremd noch gar nicht unterschreiben. Keine Migration, eine ältere Version ignoriert das Feld.
- **Entscheidung:** Eine Mail darf 120 s dauern. Antwortet der Mailserver nicht, ist die Zustellung „unklar“ (nicht
  wiederholen), alles Übrige über diesen Server ruht 15 Minuten. **Grund:** Jeder neue Versuch kostet einen Empfänger
  und hält die Versandschleife für die ganze Frist auf.
- **Entscheidung:** Abgelehnte Anmeldung (530, 534, 535, 538) ist „wartet“, wie ein fehlendes Passwort.
- **Offen:** Ein beim Anhalten auf einen anderen Server umgezogener Absender: „Fortsetzen“ friert weiter den ersten
  Absender des alten Servers ein (Absenderadresse kann wechseln, Unterschrift passt dazu). Nicht Teil der acht Funde.


## 2026-12-23 – Versand zur Wunschzeit (Karte 5DF8E4E1)

- **Angenommen:** Konzept `docs/konzept/scheduled-send.md` (Branch `brain/5df8e4e1-scheduled-send-concept`, `26fa08c8`),
  von Lino am 22.12. im Review 095D0F00 angenommen; gebaut nach seinen Empfehlungen: Empfänger sind die bei der Freigabe
  (nicht spätere Anmeldungen); war der Server zur Wunschzeit aus, wird verschickt, sobald er wieder läuft.
- **Entscheidung:** Kein neuer Zustand: `approved` mit `campaigns.scheduled_at` (Migration `0079`), die Zustellungen
  tragen die Zeit als `next_attempt_at`. **Grund:** Die Versandschleife bleibt, wie sie ist, und ein Rückweg auf das
  vorige Abbild verschickt weiter zur richtigen Zeit.
- **Entscheidung:** Zeit ohne Versatz ist deutsche Zeit, in Oberfläche und Assistent. Die Oberfläche rechnet nicht
  selbst um. **Grund:** wie überall in der Verwaltung (Karte 299AC13E).
- **Entscheidung:** Ändern und Abbrechen nur vor der Wunschzeit; danach gibt es wie bisher „Anhalten“. Text oder
  Empfänger ändern geht nur über Abbrechen. **Grund:** Es geht nie ein ungeprüfter Stand raus.
- **Entscheidung:** Die Frage „Wann versenden?“ (wie im angenommenen Entwurf ein eigener Block unter dem Code)
  erscheint erst, wenn die Test-Mail verschickt ist. **Grund:** Vorher lässt sich nichts freigeben, und bei 1280×800
  blieben sonst die Hinweise der Spam-Einschätzung darüber nicht lesbar.

## 2026-12-23 – Entwurf: Hinweis auf die Spam-Einschätzung weiter oben (Karte 6EB41730, Abnahme)

- **Entscheidung:** Ist die Einschätzung in „Versand“ nach oben hinausgeschoben (nach dem Schreiben der Textfassung),
  steht über der Spalte eine eigene Zeile „Spam-Einschätzung oben: <Ergebnis>“; ein Klick blättert hin. Die Spalte
  springt nicht von selbst, weil das beim Tippen das Textfeld wegschieben würde.
- **Grund:** Sonst ließ sich freigeben, ohne die Einschätzung zur neuen Fassung im Blick gehabt zu haben.

## 2026-12-23 – CI kürzer: Teile nebeneinander, Caches nur von main (Karte BD6852E8)

- **Entscheidung:** E2E läuft in vier Jobs (`E2E_PART` in `scripts/e2e.sh`), die Betriebsskripte in einem eigenen Job
  `scripts`; `scripts/test-e2e-parts.sh` belegt, dass die Teile zusammen genau den vollen Lauf ergeben. **Grund:**
  Der Job `e2e` brauchte 25 min am Stück.
- **Entscheidung:** Der Swarm-Smoke läuft je Plattform in zwei Hälften (`SMOKE_PART`) nebeneinander auf demselben
  Runner, nicht in eigenen Jobs. **Grund:** So bleiben Bau, Smoke und Push je Plattform ein Job; das geprüfte Abbild
  muss nicht zwischen Jobs übergeben werden.
- **Entscheidung:** Rust-Caches speichert nur `main`. **Grund:** 10,7 GB belegt bei 10 GB Grenze, jeder PR und
  Probezweig legte 400 bis 800 MB an und verdrängte die Caches von `main`.
- **Stand:** arm64 lief schon nativ (`ubuntu-24.04-arm`, ohne QEMU); daran war nichts zu kürzen.


## 2026-12-23 – Rückläufer: Rückadresse, Abholen, Anzeige (Karte A4F0A6C5)

- **Entscheidung:** Der Umschlag-Absender wechselt nur dann zum Konto des Mailservers, wenn das Programm selbst
  unterschreibt, die Konto-Domain von der Absender-Domain abweicht und der veröffentlichte DKIM-Eintrag beim Senden
  zum Schlüssel passt (5 Minuten gemerkt). **Grund:** Sonst fällt DMARC (Lino 23.12., 12:10).
- **Entscheidung:** Konto = Benutzer des Rückläufer-Postfachs, sonst SMTP-Benutzer, nur wenn er eine Adresse ist.
  **Grund:** Versand-Dienste haben oft keinen Adress-Benutzer; dann bleibt alles wie bisher.
- **Entscheidung:** Kein neuer Bericht: Rückläufer stehen in „Nicht zustellbar“ des Versands, mit den vorhandenen
  Klartext-Gründen. „Nicht zustellbar“ heißt überall „sofort abgelehnt oder als Rückläufer gemeldet“.
  **Grund:** Jede Funktion nur einmal; Gründe nur an einer Stelle (Lino 23.12., 12:14).
- **Entscheidung:** Das Postfach richtet man nur in der Verwaltung ein (Passwort); `mail_servers` (Assistent) zeigt
  den Stand. **Grund:** Passwörter werden nie über den Assistenten eingegeben.
- **Offen:** POP3 als Rückfall, die Probe-Rückläufer und die Zahl „nicht zuordenbar“ aus `zustellung.md` sind nicht
  gebaut. Beim Weg „Schlüssel vom Mail-Anbieter“ bleibt die Rückadresse die Absenderadresse.
- **Grenze:** Lehnt der Postausgang das Konto als Umschlag-Absender ab (etwa ein Rückläufer-Postfach, das nicht zum
  SMTP-Benutzer gehört), zeigt das die Test-Mail; dann das Postfach des SMTP-Benutzers eintragen.

## 2026-12-22 – Bilder der Einstellungen zeigen die gemeinte Stelle (Karte 055890AC, f-9a985d4f)

- **Entscheidung:** Zustandsbilder der Einstellungen werden auf das Fenster um die gemeinte Stelle geschnitten und diese rosa
  umrandet; „ausgefüllt“ wird vor den Fehlerfällen aufgenommen. **Grund:** Abnahme f-1596aec6 (N1, N3): ganze Seiten ohne
  Markierung, und eine alte Fehlermeldung unter einer richtigen Adresse.

## 2026-12-23 – Formular-Code: Datenschutz-Link und eine Fehlermeldung (Karte 83A29B69)

- **Entscheidung:** Die Datenschutz-Adresse je Formular ist freiwillig; leer gilt die des Newsletters. Erlaubt sind
  `https://…` und ein Anker `#name`; ein Anker öffnet im selben Tab, eine ganze Adresse in einem neuen. **Grund:**
  Lino 23.12.; Seiten mit zugeklapptem Datenschutztext klappen ihn beim Klick auf genau `href="#name"` auf.
- **Entscheidung:** Eine eingetragene Adresse bleibt am Formular, auch wenn es zu einem anderen Newsletter wechselt.
  **Grund:** Sie gehört zur Website, auf der das Formular eingebaut ist.
- **Entscheidung:** Der gesendete `consent_text` bleibt unverändert, der Link steht in einer eigenen Zeile darunter.
  **Grund:** Der Einwilligungsnachweis vergleicht den Text.
- **Entscheidung:** Der Code und die eigene Anmelde- und Abmeldeseite prüfen die Felder selbst (`noValidate`);
  `required` bleibt im HTML. **Grund:** Eine Meldung an einer Stelle statt Sprechblase plus Meldung; ohne Skript prüft
  weiter der Browser.

## 2026-12-23 – Schutz vor Bots: konzeptunabhängige Teile (Karte 93BCF6BA)

- **Entscheidung:** Das Feld `turnstile` wird in Verwaltungs-API und MCP weiter angenommen, die alte Spalte läuft mit.
  **Grund:** Bestehende Aufrufe und ein Zurück auf die alte Version funktionieren.
- **Entscheidung:** Der Hauptschalter entfällt nur in der Oberfläche; `enabled` ist an, sobald ein Eingang geschützt
  ist. **Grund:** Je Eingang genügt eine Wahl.
- **Entscheidung:** Die PHP-Bibliothek ohne Formular behält den Schalter für Website-Formulare. Ein neues Formular
  bekommt die Torwache, wenn dieser an ist. **Grund:** Bisheriges Verhalten bleibt.
- **Entscheidung:** Abgelehnt wird nur eine ausdrücklich gewählte, unmögliche Kombination ohne Bestätigungs-Mail.
  **Grund:** Bestehende Formulare bleiben speicherbar.
- **Nicht gebaut (offen bis zum Konzept):** eigene IP-Sperrliste, öffentliche Listen, Verlauf je Eintrag (nur
  Tageszahlen). Die Wahl je Formular liegt vorläufig im Formular-Dialog.

## 2026-12-23 – Release erst sichtbar, wenn das Abbild da ist (Karte 14B52CFB)

- **Entscheidung:** Ein Release wird als Entwurf angelegt. `image.yml` legt nach dem Multi-Arch-Manifest den Tag
  `deploy-<Version>` an (ruft `deploy-branch.yml` auf, das nicht mehr selbst auf Release-Tags startet) und
  veröffentlicht erst danach den Entwurf. Ablauf: `docs/ci.md`, „Release“.
- **Entscheidung:** Im Kanal `stable` fragt `update.sh` vor jeder Änderung die Registry (`docker manifest inspect`).
  Nur „manifest unknown“ bzw. „no such manifest“ heißt „wird noch gebaut“; andere Fehler meldet wie bisher der Pull.
  Mit `--tag` bleibt die bisherige Meldung, denn ein vertippter Tag wird nie gebaut.
- **Nachtrag 2026-12-24:** Bei der Erstinstallation fragt `setup.sh` in den lesenden Vorprüfungen, vor `swarm init`,
  Datenbank, Secrets und `.env`. Erst `update.sh` hätte es zu spät gemerkt: „nichts geändert“ wäre falsch gewesen, und
  derselbe `setup.sh`-Befehl wäre an der schon vorhandenen `.env` gescheitert.
- **Grund:** Am 23.12. war das Release 0.27.0 ab 20:17 öffentlich, das Abbild erst ab 20:45; das Update brach mit
  „manifest unknown“ ab, nachdem die Betriebsdateien schon gewechselt waren.

## 2026-12-24 – Schutz vor Bots: Sperrliste und öffentliche Listen (Karte 91DB21BA)

- **Entscheidung:** Die eigene Sperrliste prüft das Programm beim Absenden selbst, nicht der Torwache-Kern. **Grund:**
  Der Kern kennt bewusst keine Sperrliste (KONZEPT torwache, Punkt 9); so bleibt er unverändert.
- **Entscheidung:** Öffentliche Listen nutzt der Kern (nur `raise`), geladen nur, solange ein Newsletter sie
  eingeschaltet hat, im Arbeitsspeicher. **Grund:** Keine Abrufe nach außen, die niemand wollte; nach einem Neustart
  wird neu geladen.
- **Entscheidung:** Ist der alte Turnstile-Schlüssel des Newsletters hinterlegt, heißt die Wahl „ohne Torwache“ bei der
  PHP-Bibliothek ohne Formular „Cloudflare Turnstile“. **Grund:** Genau das passiert dann; „kein Bot-Schutz“ wäre falsch.
- **Offen (nicht im angenommenen Konzept):** Debug-Ausgabe im Torwache-Widget (`data-debug`, Änderung am Kern) und die
  Zahl der erschwerten Aufgaben je Eingang (Kartenkommentar 5444766D).

## 2026-12-23: Anmeldeschutz auf aktuellem Torwache-Kern, Siegel noch aus (Karte 29214EA5)
Entscheidung: `verification` steht auf torwache `1556194`. Die Rate je Adresse erschwert nur noch, sie weist nicht
mehr ab; `Retry-After` an den Widget-Routen entfällt damit. Das neue Siegel im Absendeknopf ist im Newsletter
abgeschaltet (`seal: "off"` im ausgelieferten Skript).
Grund: Der Pilot wies vielgenutzte Adressen ab. Das Siegel ist sichtbar neu und kommt erst nach Linos Ja.

## 2026-12-24 – Schutz vor Bots: „Deutlich schwerer ab“ statt „Abweisen ab“ (Karte 91DB21BA)

Entscheidung: Die eigenen Werte heißen `raise_at` und `slow_at`; die Stufen sprechen nur noch von schwereren Aufgaben.
Grund: Der Torwache-Kern weist seit Karte 29214EA5 niemanden mehr wegen der Menge ab; „abweisen“ wäre falsch.

## 2026-12-23 – Newsletter wechseln nur in der Seitenleiste (Karte 02CD2017)

- **Entscheidung:** Der Knopf „Wechseln“ auf der Seite „Newsletter“ ist entfernt. Gewechselt wird nur über die Auswahl
  in der Seitenleiste; die Seite zeigt weiter „gerade gewählt“.
- **Grund:** Jede Funktion genau einmal (Linos Regel vom 18.12.).

## 2026-12-24 – Umlaut-Domain geht in ASCII-Form raus, gespeichert bleibt die Eingabe (Karte 0808F5D1)

- **Entscheidung:** `From`, Antwortadresse, Umschlag und `d=` der Unterschrift tragen die Domain als `xn--…`
  (`senders::ascii_domain`). In der Datenbank und auf den Seiten bleibt die Schreibweise mit Umlaut.
- **Grund:** Mit Umlaut wurde `d=` als `=?utf-8?b?…` verpackt und die Unterschrift war nie prüfbar; Server ohne
  SMTPUTF8 nehmen die Adresse nicht. Die Umwandlung beim Versand wirkt auch für schon gespeicherte Absender und
  Versände, ohne Migration.

## 2026-12-24 – Verlauf nennt eine Bestätigungs-Mail erst, wenn sie verschickt ist (Karte 56DAEE03)

- **Stand:** Den Fall der Karte (schon bestätigt, Sperrfrist) behebt seit 21.12. PR #219. Offen war der Fall, dass der
  Versand selbst scheitert: Der Verlauf nannte trotzdem „Bestätigungs-Mail verschickt“.
- **Entscheidung:** „Empfänger hinzufügen“ und „Adresse ändern“ schicken die Bestätigungs-Mail in der Verwaltung sofort
  (höchstens 30 Sekunden) statt über die Warteschlange; der Verlaufseintrag entsteht erst danach und nennt das Ergebnis.
  Die Oberfläche sagt es, wenn die Mail nicht rausging. Der Assistent (MCP) nutzt dieselbe Stelle (`web::MailRecord`).
- **Grund:** Nur so steht das Ergebnis fest, wenn der Eintrag geschrieben wird (wie beim Code zur Adresse in E-Mails).
  Die öffentliche Anmeldung bleibt bei der Warteschlange, sonst verriete die Antwortzeit, wer angemeldet ist.
- **Grenze:** „verschickt“ heißt: vom Mailserver angenommen. Eine spätere Rückläufer-Mail ändert den Eintrag nicht.

## 2026-12-24 – Zwei kürzere Seiten am Handy (Karte FF25E07D)

- **Entscheidung:** Unter 640 px steht „Anderem Newsletter zuweisen“ bei Tags und Formularen nicht mehr in der Zeile,
  sondern in „Bearbeiten“. Tablet und Rechner behalten den Knopf in der Zeile; auf jeder Größe gibt es genau einen Weg.
  **Grund:** Review BFB660F1 (Lino 23.12.) betraf die langen Handy-Seiten.
- **Entscheidung:** Der Knopf wird per CSS ausgeblendet, nicht entfernt. **Grund:** Sonst schließt das Drehen des
  Handys das offene Zuweisen-Fenster.
- **Entscheidung:** Unter 640 px sind die Rollen zugeklappt und einzeln aufklappbar; eine neu angelegte ist offen,
  eine ungespeicherte Auswahl wird auch zugeklappt angezeigt.

## 2026-12-24 – Versand zur Wunschzeit: Migration behält die Nummer 0079 (Karte 5DF8E4E1)

- **Entscheidung:** `0079_scheduled_send.sql` wird nicht umnummeriert, obwohl 0.27.0 schon `0080` und `0081`
  ausliefert. **Grund:** `sqlx` spielt beim Update jede noch fehlende Migration ein, auch eine mit kleinerer Nummer; die
  Migration ergänzt nur eine eigene Spalte und hängt an keiner der späteren.

## 2026-12-24 – Rückfrage auf jedem Weg aus ungespeicherten Eingaben (Karte 3200D68D)

- **Entscheidung:** Neben Menü, Verweisen und Tab schließen fragen auch Zurück/Vorwärts des Browsers, „Abmelden“ und
  der Newsletter-Wechsel. Alle nutzen `leave.ask`. Bleibt die Person nach „Zurück“, wird die Adresse der Seite neu in
  den Verlauf gelegt (die Vorwärts-Einträge entfallen).
- **Grund:** Abnahme f-f2772987: Über „Zurück“ und „Abmelden“ ging der Text ohne Frage verloren. Beim Wechsel des
  Newsletters wurde die neue Wahl vor der Frage gemerkt; wer blieb, hätte im falschen Newsletter angelegt.

## 2026-12-24 – Versand und Absender: Zeitpunkt je Mail, Abschluss, Zahlen, Auswahl (Karte 250EDFA8)

- **Entscheidung:** Im Durchgang zählt für jede Mail die Startzeit plus die seither vergangene Zeit (`RoundClock`):
  Sendezeit, Sperre, Wiederholung, Pausen und Grenzen. **Grund:** Ein Durchgang dauert unter Umständen Stunden.
- **Entscheidung:** Angehalten ohne offene Sendung gilt als fertig. **Grund:** Es gibt nichts fortzusetzen.
- **Entscheidung:** Gelöschte gescheiterte Empfänger bleiben als Anzahl im Bericht (`failed_deleted`), ohne Adresse.
  **Grund:** Die Zahlen gehen auf, die gelöschte Adresse kommt nicht zurück.
- **Entscheidung:** Wird der ausgewählte Absender Standard, fällt die Auswahl weg; der Newsletter folgt danach dem
  Standard. **Grund:** Wie beim Wählen: Standard wählen heißt ihm folgen. Ohne Migration.
- **Nicht neu gebaut:** „Unterschrift nach Domain-Wechsel“ (Fund 3 im Versand) ist seit 0.26.3 behoben (Commit 3da60bcf).

## 2026-12-24 – Sperrfrist spricht von Versuchen, nicht von Mails (Karte 56DAEE03, Nachbesserung)

- **Entscheidung:** Verlauf, Meldung und Assistent begründen die Sperrfrist mit „zwischen zwei Versuchen liegen
  mindestens 15 Minuten“ (höchstens 5 Versuche in 24 Stunden) und sagen „Jetzt geht keine Bestätigungs-Mail raus“
  statt „keine weitere“. Ersetzt den Wortlaut vom 13.12. (Karte C7D02F07).
- **Entscheidung:** Scheitert die Mail nach „Adresse ändern“ bei unbestätigter Adresse, nennt die Meldung die mögliche
  Wartezeit („frühestens 15 Minuten nach dem letzten Versuch“).
- **Grund:** Die Grenze zählt jeden Versuch, auch einen gescheiterten. Die alten Sätze setzten eine verschickte Mail
  voraus, die es dann nie gab. Ein neutraler Satz stimmt in beiden Fällen und braucht keinen neuen Zustand.

## 2026-12-24 – HIG-Befunde im Laborglas-Look: der Umschlag wächst mit dem Betreff (Karte 68614D67)

- **Entscheidung:** In „Entwürfe“ und „Versände“ zeigt der Umschlag den ganzen Betreff und wird bei langem Betreff höher;
  ersetzt die Kürzung nach zwei Zeilen aus der Vorlage. Der Umschlag der Übersicht bleibt, der Betreff steht dort daneben.
  **Grund:** Befund K3 der angenommenen HIG-Prüfung (FF25E07D) gilt weiter.

## 2026-12-24 – Symbol je Newsletter auf allen Leserseiten (Karte F687B460)

- **Entscheidung:** Das Symbol ist ein Bild aus „Medien“ (`mandanten.symbol_media_id`, wie das Logo), kein eigener
  Ablageort. Ausgeliefert wird es verkleinert als `/favicon.ico` (32), `/apple-touch-icon.png` (180, weißer Grund),
  `/symbol-192.png`, `/symbol-512.png` und `/site.webmanifest`, auf der eigenen Domain an der Wurzel, auf der
  Systemadresse unter `/c/<kennung>/` (an der Wurzel für den ersten Newsletter).
- **Entscheidung:** Ohne eigenes Bild: Anfangsbuchstabe auf der Akzentfarbe (angenommenes Konzept, Review 985D51EF).
  Buchstabe und Name auf dem Home-Bildschirm kommen vom Absendernamen, den Leser auf den Seiten sehen, nicht vom
  internen Namen des Newsletters (der erste heißt „Standard“); ohne Absender vom internen Namen.
  Er wird aus wenigen Strichen gezeichnet, ohne Schriftdatei und ohne neue Abhängigkeit.
- **Entscheidung:** Die Verweise im Seitenkopf setzt eine Stelle für alle HTML-Antworten außer Verwaltung und
  Assistenten-Anmeldung (`reader_symbol::head_links`). **Grund:** Keine neue Leserseite kann das Symbol vergessen.
- **Ändert** die Festlegung vom 14.12. nur darin, dass `/favicon.ico` an der Wurzel jetzt das Symbol des Newsletters
  liefert. Das Zeichen der Verwaltung bleibt unter `/admin/icon/`.
- **Stand der Oberfläche:** Die Karte „Symbol“ steht in den Einstellungen als eigener Baustein (`SymbolCard.svelte`);
  der Abschnitt „Branding“ (Karte 792E646C) war beim Bau noch nicht in `main`. Er übernimmt die Karte.

## 2026-12-24 – Vorschau beim Teilen von Links (OpenGraph, Karte 6E3E358F)

- **Entscheidung:** Titel, Beschreibung und Bild gehören zum Newsletter (`mandanten`), wie Logo und Kontaktdaten, und
  stehen in „Einstellungen“ sowie in `newsletter_settings(_save)`. **Grund:** ein Ort je Angabe, keine zweite Seite.
- **Entscheidung:** Die Angaben schreibt der Server in den Kopf der Seite; die Anmeldeseite trägt die eigenen, jede
  andere Leserseite nur Name und Logo, ohne `og:url`. **Grund:** Vorschau-Dienste führen kein JavaScript aus, und ein
  persönlicher Link darf weder Adresse noch Token weitergeben.
- **Entscheidung:** Ohne eigene Angaben Name und Logo, keine Beschreibung (Karte). Heißt der erste Newsletter noch
  „Standard“ (interner Vorgabename), steht der Absendername dort. Bilder und `og:url` nutzen die Adresse des
  Newsletters; bei Anbindung über die Website (SDK) die des Systems, weil nur dort die Seiten und Dateien liegen.

## 2026-12-24 – Einstellungen in Kategorien, eigenes Branding (Karte 792E646C)

Gebaut nach dem am 22.12. angenommenen Entwurf (Review 985D51EF).
- **Fünf Kategorien** statt der sechs der Karte: „Schutz“ ist schon die eigene Seite „Schutz vor Bots“; eine zweite
  Stelle dafür gäbe es sonst doppelt. „Zuweisen“ und „Aussehen der Verwaltung“ sieht nur, wer alle Newsletter verwaltet.
- **Website-Anbindung „Zuweisen“** steht nur unter „Zuweisen“, nicht mehr zusätzlich bei der Anbindung.
- **Überschrift, Einleitung, Knopf und Einwilligung** hat der Seiteneditor (Karte E2A85267, inzwischen auf main)
  übernommen. „Anmeldung“ verweist dorthin („Anmeldeseite bearbeiten“) und behält nur das Thema, das auf der
  Bestätigungsseite und in der Willkommens-Mail steht. Die Vorschau unter „Branding“ zeigt deshalb Vorgabetexte.
- **Symbol je Newsletter** (Karte F687B460, inzwischen auf main) steht unter „Branding“ und speichert weiter für sich,
  sofort beim Wählen; „Zurücksetzen“ nimmt es mit.
- **Vorschau beim Teilen von Links** (Karte 6E3E358F, inzwischen auf main) steht unter „Branding“ und wird mit der
  Kategorie gespeichert: Sie ist Teil des Auftritts je Newsletter. „Zurücksetzen“ lässt ihre Texte stehen.
- **Schrift** ist eine Auswahl aus drei Schriften, die ohne Nachladen überall vorhanden sind (Systemschrift bzw. Arial,
  Georgia, Verdana): Mail-Programme laden keine fremden Schriften.
- **Schwer lesbare Farbe** wird nicht abgelehnt, sondern wie bisher abgedunkelt verwendet; die Seite sagt das.
- **Kategorien haben eigene Adressen** (`/admin/settings/branding` …); die früheren Sprungmarken (`#logo`, `#contact`
  …) führen dorthin. Rechte unverändert.

## 2026-12-24 – Nachweis je Anmeldung bleibt erhalten (Karten 1F1EAA95, 069805FA, 378860DB, B707C666)

- **Entscheidung:** Der Zustimmungstext steht an der Anmeldung (`abos.consent_wording`); vor dem Überschreiben einer
  früheren Anmeldung wandert deren Nachweis nach `consent_history`. **Grund:** Am Kontakt gab es nur einen Text und eine
  Anmeldung, eine zweite oder erneute Anmeldung hat den früheren Nachweis überschrieben.
- **Entscheidung:** Eine nicht versendete Bestätigungs-Mail aus dem Formular kommt in die vorhandene Warteschlange
  (`confirmation_queue`), jetzt je Kontakt, Tag und Newsletter. **Grund:** kein zweiter Wiederholweg.

## 2026-12-24 – Rechte im Assistenten wie in der Verwaltung (Fehlersuche Rechte, F2 und F3)

- **Entscheidung:** `tag_setzen`, das nur vom Newsletter abmeldet (`reason: unwanted`, ohne `all`), braucht
  `kontakte.abmelden` statt `kontakte.aendern`; alles andere bleibt. **Grund:** dieselbe Handlung, dasselbe Recht.
- **Entscheidung:** Name, Beschreibung und Rechte einer Rolle werden in einer Transaktion gespeichert. **Grund:** Eine
  abgelehnte Änderung darf nichts halb ändern.

## 2026-12-24 – Rückweg und Update (Fehlersuche Update, Funde 2 bis 4)

- **Entscheidung:** `mandanten.default_global_mailserver_id` wird mit der Absenderwahl mitgeschrieben;
  `server_choice_seen` merkt, was diese Version geschrieben hat. Ein abweichender Wert stammt von der Vorversion nach
  einem Rückweg und gilt (Sicht `customer_senders`, Migration 0085). **Grund:** kein Trigger (braucht bei manchen
  Datenbanken besondere Rechte) und kein Startlauf.
- **Entscheidung:** Beim Start wird nur noch dem ersten Newsletter zugeordnet, wer weder Mitgliedschaft noch eigene
  Rechte hat. **Grund:** Sonst kam eine entfernte Person mit Zugang über eine Newsletter-Gruppe zurück.

## 2026-12-24 – Anmeldeseite als Seite von „Mails an Leser“ (Karte E2A85267)

- **Entscheidung:** Die Anmeldeseite ist eine Seitenart (`page_signup`) wie die anderen Leserseiten, mit dem Formular
  als eigenem Baustein, den es genau einmal gibt. Die Textfelder in den Einstellungen und am Assistenten
  (`customer_save`) entfallen. **Grund:** jede Funktion genau einmal (Lino 22.12.).
- **Entscheidung:** Der Hinweis „Die Abmeldung ist jederzeit …“ ist fest. Der Nachweis speichert den veröffentlichten
  Satz samt Hinweis; weicht der gezeigte Satz ab, wird die Seite neu geladen. **Grund:** gespeichert werden darf nur,
  was die Person gelesen hat.
- **Entscheidung:** Bei mehreren öffentlichen Listen auf einer Seite bleibt der feste Einwilligungssatz. **Grund:** ein
  eigener Satz je Liste passt nicht zu einem gemeinsamen Häkchen.
- **Entscheidung:** Migration 0090 übernimmt nur eigene Texte; die alten Spalten bleiben. **Grund:** Rückweg auf die
  Vorversion.

## 2026-12-24 – Schutz vor Bots: Zahl der schwereren Aufgaben und Konsolen-Ausgabe (Karte 77D0D146)

- **Entscheidung:** „Schwerer“ zählt das Programm selbst: eine ausgegebene Aufgabe mit mehr Bits als die Stufe des
  Eingangs (`harder` in den Tageszahlen). Die Zähler des Kerns je Ursache lassen sich nicht addieren, weil eine Aufgabe
  mehrere Ursachen haben kann. Gezählt werden Aufgaben, nicht Personen.
- **Entscheidung:** Die Zahl steht je Eingang, dort wo angenommen und abgewiesen stehen. Alle Formulare der Website mit
  Torwache teilen sich einen Eingang (ein Sitekey); je einzelnem Formular zählt nichts davon.
- **Entscheidung:** Die Konsolen-Ausgabe entsteht ohne Änderung am Kern: `src/debug_console.js` umschließt das
  ausgelieferte Widget-Skript und gibt ihm ein eigenes `fetch` und `Worker`. Ob geschrieben wird, fragt das Skript je
  Sitekey (`/protection/v1/debug`), damit auch gescheiterte Abrufe in der Konsole stehen; das Skript selbst bleibt für
  alle gleich und zwischenspeicherbar. Ohne Schalter wird nichts geschrieben. Ersetzt den offenen Punkt `data-debug`
  vom selben Tag (Karte 91DB21BA).

## 2026-12-24 – Eigene Farbe der Verwaltung im Laborglas-Look (Karte 68614D67)

- **Entscheidung:** Ohne eigene Farbe bleibt das Orange der Vorlage. Ist unter „Aussehen der Verwaltung“ eine Farbe
  gewählt, färbt sie die Hauptknöpfe; ein eigenes Logo ersetzt das Zeichen oben im Menü.
  **Grund:** Die Einstellung aus Karte 792E646C soll mit dem neuen Aussehen nicht wirkungslos werden.

## 2026-12-24 – Entfernte Personen bleiben entfernt, „+all“ in jeder Schreibweise (Karten 5B6CE6C3, 64499A35, 74B184FD, 46338C0F)

- **Befund:** Die Fehler der vier Karten waren mit den Karten 250EDFA8 und 01B89E03 behoben. Zwei Reste blieben:
  Wer die letzte Rolle über eine Gruppe verliert (auch durch Löschen der Gruppe) oder alle Newsletter verwaltet und aus
  dem einzigen entfernt wird, stand nach dem nächsten Start wieder beim ersten. Ein „+ALL“ in Großschreibung zeigte grün.
- **Entscheidung:** `users.placed` (Migration 0092) merkt, wer schon einmal Zugang hatte oder von dieser Fassung
  angelegt wurde. Nur Zeilen mit 0 (ein Abbild vor der Kundentrennung schreibt die Spalte nicht) kommen beim Start zum
  ersten Newsletter. **Grund:** Die Annahme vom 16.12. („ohne Zeile ist nur, wer aus einem Rückweg stammt“) stimmt seit
  den Gruppen nicht mehr. **Verworfen:** aus dem Protokoll schließen (wird nach der Aufbewahrungsfrist gelöscht) oder
  nur bei genau einem Newsletter nachziehen (ändert den Rückweg).

## 2026-12-24 – Sofort-Speichern am Symbol und Vorauswahl des Schutzes (Nacharbeit Karte F687B460)

- **Entscheidung:** Die Karte „Symbol“ (jetzt unter „Branding“) speichert weiter beim Wählen und sagt das selbst.
  **Grund:** Abnahme f-be3ef5f8, Befund 3: Nichts zeigte, dass sie ohne „Speichern“ speichert.
- **Entscheidung:** Die Seite „Formulare“ lädt den Stand des Bot-Schutzes zusammen mit den Formularen; erst danach gibt
  es „Neues Formular“. **Grund:** Wer sofort klickte, bekam „Kein Bot-Schutz“ statt „Torwache“ vorausgewählt (roter
  CI-Lauf 51549886386).

## 2026-12-24 – Einstellungen: Nachbesserung nach der Abnahme (Karte 792E646C)

- **Entscheidung:** Das Symbol ist ein Feld im Branding (nach den Logos) und wird mit „Speichern“ gespeichert; die
  eigene Karte mit sofortigem Speichern entfällt. **Grund:** ein Speichern je Kategorie, wie im angenommenen Entwurf.
- **Entscheidung:** Entfernen und Zurücksetzen fragen in einem Dialog mit eigenen Knöpfen nach; „Entfernen“ beim
  Aussehen der Verwaltung gilt erst mit „Speichern“. **Grund:** kein stiller Verlust.
- **Entscheidung:** Die Vorschau von Anmeldeseite und Mail kommt vom Server, mit den noch nicht gespeicherten Angaben,
  und speichert nichts. **Grund:** Sie soll zeigen, was die Leser sehen, ohne die Seite ein zweites Mal nachzubauen.
- **Entscheidung:** Die Adresse in E-Mails klappt in der Karte „Eigene Website und Adresse“ mit „Ändern“ auf.
  **Grund:** ein Speichern je Kategorie und nur ein hervorgehobener Knopf.
- Damit ist die Zeile „Die Karte ‚Symbol‘ speichert weiter beim Wählen“ (F687B460) überholt: Das Symbol speichert nicht
  mehr sofort, der Hinweis darauf entfällt.

## 2026-12-24 – Release 1.0.0 vorbereitet: eine Nummer, Entwurf bis zu Linos Ja (Karte 43D0909A)

- **Entscheidung (Lino):** Das neue Aussehen erscheint als 1.0.0, vorher kommt es in kein 0.x. Der Stand bleibt ein
  Entwurfs-PR, bis 0.29.0 veröffentlicht ist und Lino die Bilder abgenommen hat.
- **Entscheidung:** `Cargo.toml`, Oberflächen-Paket und der neueste Abschnitt der Änderungsliste tragen dieselbe Nummer;
  `tests/version.rs` prüft das. Ab 1.0.0 gehört zu jedem Release auch die neue Nummer in `Cargo.toml`.
  **Grund:** `Cargo.toml` stand bis dahin auf 0.1.0, das Programm nannte also nie seine Release-Nummer.
- **Entscheidung:** In der Änderungsliste stehen die bisher unveröffentlichten Punkte unter `[0.29.0]`, darüber
  `[1.0.0]`; beide Daten („noch nicht veröffentlicht“) werden beim jeweiligen Release eingetragen.
- **Entscheidung:** Der Release-Text liegt als `docs/releases/1.0.0.md` mit kleinen Bildern (`docs/bilder/release-1.0.0/`)
  im Repo, nicht als Release-Entwurf bei GitHub. **Grund:** So lässt er sich im PR ansehen, und es kann nichts
  versehentlich veröffentlicht werden.
- **Entscheidung:** Die Oberfläche bekommt dafür keine Anzeige der Versionsnummer. **Grund:** Sie zeigt bisher keine,
  und das Release soll nur die vorhandenen Stellen auf 1.0.0 bringen.

## 2026-12-24 – Logo und Symbol der Verwaltung aus „Medien“ (Karte 7CEE93AC)

- **Entscheidung:** „Aussehen der Verwaltung“ nutzt für Logo und Symbol denselben Baustein wie „Branding“ (auswählen
  oder im Dialog hochladen). Gespeichert wird beim „Speichern“ eine eigene, verkleinerte Kopie in `admin_branding`,
  kein Verweis auf „Medien“. **Grund:** Medien gehören zu einem Newsletter, dieses Aussehen gilt für alle; das Bild
  bleibt, wenn es dort gelöscht wird, und ist auch vor der Anmeldung abrufbar.
- **Entscheidung:** Der Server nimmt nur ein Bild aus „Medien“ des gewählten Newsletters (im Assistenten
  `logo_media_id`/`symbol_media_id` mit `newsletter`). **Grund:** dieselbe Regel wie beim Branding; die Auswahl zeigt
  auch nur diese Bilder.

## 2026-12-25 – Abweisungen nach Website, Formular und Schritt (Karte 3D2D4F65, Entwurf B)

- **Entscheidung:** Gezählt wird im Kern torwache (`Store::add_rejections`, torwache PR 78), der Newsletter speichert in
  `signup_guard_rejections`. Ändert die Entscheidung aus 77D0D146, je einzelnem Formular nichts zu zählen (Vorschlag B4).
  **Grund:** Entwurf B ist angenommen; die Zählung soll für alle Nutzer des Kerns gleich sein.
- **Entscheidung:** Höchstens 20 Website-Namen je Newsletter und Tag, der Rest als „weitere“ (B5). Die Grenze sitzt im
  Newsletter, der Kern behält 50 je Eingang. **Grund:** Der Name ist frei wählbar und darf die Tabelle nicht füllen.
- **Entscheidung:** Der Code für die Website trägt `data-form`. Eine Kennung, die kein Formular des Newsletters hat,
  wird nie angezeigt („Unbekanntes Formular“). **Grund:** Sie kommt vom Aufrufer.
- **Entscheidung:** „Diese Website erlauben“ nutzt das vorhandene Speichern von „Formulare und Seiten“, kein eigener
  Schreibweg. **Grund:** eine Stelle für Rechte, Prüfung und Protokoll.

## 2026-12-25 – 1.0.0 wird veröffentlicht (Karte 43D0909A)

- **Entscheidung (Lino, Review 43DB31B4):** 1.0.0 geht hinaus, ohne Entwurfs-Hinweis, mit Datum vom 25.12. Der
  Release-Text bei GitHub ist `docs/releases/1.0.0.md`; die Bilder verlinkt er über den Tag `v1.0.0`.
  **Grund:** Relative Bildpfade zeigt eine Release-Seite nicht.
- **Entscheidung:** Spätere Arbeit an der Oberfläche (HIG-Korrekturen, PR 366; Statistik, PR 368) gehört nicht in
  1.0.0. **Grund:** Abgenommen ist der Stand ohne sie.

## 2026-12-25 – „Text ändern“ für eingefügtes HTML unter „Mails an Leser“ (Karte 106CCA0B)

- **Entscheidung:** Eingefügte Mails unter „Mails an Leser“ bekommen denselben Reiter „Text ändern“ wie Entwürfe und
  öffnen darin. Leserseiten bleiben bei „Gestalten“: Sie haben kein eingefügtes HTML, und die Entscheidung vom 22.12.
  (BDCDE5EA) nimmt Bausteine auf Seiten aus. Ob Seiten den Reiter trotzdem bekommen sollen, liegt als Frage beim Brain.
- **Entscheidung:** `campaigns/text-edit` verlangt mit `reader_mail` das Recht `newsletter.verwalten` statt
  `versand.bearbeiten`. **Grund:** Wer die Mails an Leser pflegen darf, bekam sonst eine Ablehnung; der Aufruf rechnet
  nur über das mitgeschickte HTML.

## 2026-12-25 – „Domains & Website“: Adresse in E-Mails und Website-Anbindung ziehen um (Karte 5F17216F)

- **Entscheidung (angenommen von Lino 20.12., Konzept E056A6B6):** Eigener Menüpunkt `/domains-and-website` nach
  „Mailserver“. In „Einstellungen“ → „Anmeldung“ bleibt nur ein Satz mit Link. Ersetzt „Die Adresse in E-Mails klappt
  in der Karte ‚Eigene Website und Adresse‘ auf“ (792E646C vom 24.12.).
- **Entscheidung:** Der Menüpunkt erscheint mit `kunde.verwalten`. Das Konzept nennt auch `mailserver.verwalten`, „jede
  Karte nur mit ihrem Recht“ und „im Menü nur mit mindestens einer Karte“: Beide jetzigen Karten brauchen
  `kunde.verwalten`. **Grund:** mit nur `mailserver.verwalten` wäre die Seite leer; das Recht kommt mit den
  Domain-Karten dazu. Wer nur ansehen darf, sieht die beiden Karten nicht mehr (vorher nur lesend in „Einstellungen“).
- **Entscheidung:** Die Seite liest über `GET /admin/api/link-address/manage` mit `kunde.verwalten`;
  `GET /admin/api/link-address` (Seite „Formulare“) bleibt bei `kontakte.lesen`. **Grund:** Das Recht zum Ändern
  reicht für die Seite, und jede Route hat genau ein Recht (`jede_route_genau_ein_recht`).
- **Entscheidung:** Der Assistent setzt die Adresse nur noch mit `link_address_set`; `newsletter_settings_save` lehnt
  `link_mode`, `link_host`, `link_url` mit diesem Hinweis ab. **Grund:** jede Funktion genau einmal (Lino 22.12.), wie
  in der Oberfläche.

## 2026-12-25 – Code auf Englisch: Modul für Modul, Schnittstellen zuletzt (Karte 94EAB215)

- **Entscheidung:** Jeder Schritt übersetzt ein Modul (Dateiname, Typen, Funktionen, Kommentare, Tests) ohne
  Verhaltensänderung, je Schritt ein PR. Unverändert bleiben vorerst: Feldnamen, die Datenbankspalten oder JSON-Felder
  sind, Datenbanktabellen, Rechtenamen (`kontakte.lesen` …), Aktionsnamen im Protokoll, die Marke `// nl-frei:` und alle
  deutschen Nutzertexte. Sie folgen in eigenen Schritten, Datenbank nur per Migration mit Test gegen Altdaten,
  Schnittstellen mit den alten Namen als Alias.
- **Grund:** Alte Links, eingebaute Formulare und alte MCP-Namen dürfen nie brechen (Karte 94EAB215).

## 2026-12-25 – Abweichungen von der Server-Vorlage (Karte 1A36B495)

Die Server-Vorlage bringt Dateien und Secrets für Dienste mit, die dieses Programm nicht hat oder anders löst. Es werden
keine leeren Dateien nur für die Prüfung angelegt. Was Betreiber davon brauchen, steht in
[BETRIEB.md](BETRIEB.md#unterschiede-zur-server-vorlage).

Ablage und Board:

- Abweichung ADR: Entscheidungen stehen gesammelt in dieser Datei (Entscheidung vom 4.12.), kein zweiter Ordner `docs/adr/`.
- Abweichung TODOLINO: öffentliches Repo; `.todolino.json` würde die Kennung eines internen Planungsprojekts nennen.

Stack-Zusätze und Anleitungen:

- Abweichung VORLAGE-STACK[configs]: kein Prüfskript als Config nötig, die Bereitschaftsprüfung steckt im Programm.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.anthropic.yaml]: der Claude-Schlüssel wird in der Verwaltung („Server“) eingetragen und verschlüsselt in der Datenbank gespeichert.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.github.yaml]: das Programm hat keine GitHub-Anbindung.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.mail.yaml]: Mailserver samt Passwort werden in der Verwaltung („Mailserver“) angelegt, nicht im Stack.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.openai.yaml]: das Programm nutzt OpenAI nicht.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.pinned.yaml]: denselben Zweck (bevorzugter Node) erfüllt `deploy/swarm/stack.node.yaml`.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.push.yaml]: es gibt keine App und keine Push-Mitteilungen.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.s3.yaml]: Bilder und Medien liegen in der Datenbank; eine S3-Ablage gibt es nicht.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.settings-previous.yaml]: den alten Schlüssel beim Wechsel bindet `deploy/swarm/stack.schluessel-alt.yaml` ein.
- Abweichung VORLAGE-DATEI[deploy/swarm/stack.settings.yaml]: der Schlüssel ist Pflicht und steht deshalb schon in `deploy/swarm/stack.yaml`.
- Abweichung VORLAGE-DATEI[docs/GITHUB-APP-EINRICHTUNG.md]: ohne GitHub-Anbindung gibt es nichts einzurichten.

Secrets:

- Abweichung VORLAGE-SECRET[bootstrap_token]: die erste Person entsteht per `admin.sh` (Link zum Einrichten eines Passkeys), ohne Start-Geheimnis.
- Abweichung VORLAGE-SECRET[anthropic_key]: der Claude-Schlüssel liegt verschlüsselt in der Datenbank (Verwaltung „Server“).
- Abweichung VORLAGE-SECRET[github_app_key]: keine GitHub-Anbindung.
- Abweichung VORLAGE-SECRET[github_app_client_secret]: keine GitHub-Anbindung.
- Abweichung VORLAGE-SECRET[smtp_password]: das Passwort liegt je Mailserver verschlüsselt in der Datenbank (Verwaltung „Mailserver“).
- Abweichung VORLAGE-SECRET[openai_key]: OpenAI wird nicht genutzt.
- Abweichung VORLAGE-SECRET[apns_key]: keine Push-Mitteilungen.
- Abweichung VORLAGE-SECRET[s3_access_key]: keine S3-Ablage.
- Abweichung VORLAGE-SECRET[s3_secret_key]: keine S3-Ablage.
- Abweichung VORLAGE-SECRET[settings_key_previous]: heißt hier `<STACK>_encryption_key_old` und ist nur während eines Schlüsselwechsels da.
- Abweichung VORLAGE-SECRET[settings_key]: heißt hier `<STACK>_encryption_key`.

## 2026-12-22 – Schreiben und Versenden vereinfachen: erst Vorschlag, dann Bau (Karte BB05585F)

- **Entscheidung:** Für Übersicht, Entwurf und Versand gibt es zunächst nur Zählung, Tabelle und Entwurfsbilder
  (`docs/konzept/write-send-simplify.md`). Gebaut wird erst nach Linos Ja; keine Funktion entfällt. **Grund:** Auftrag
  zur Karte und „Erst das Bild, dann der Bau“ (Lino 22.12.). Der Vorschlag ist noch nicht angenommen.

## 2026-12-25 – Vorschlag Schreiben und Versenden nach der Zweitprüfung (Karte BB05585F)

- **Entscheidung (nur Vorschlag, nicht gebaut):** Bei angefangenem Entwurf ist „Weiterschreiben“ der Hauptknopf der
  Übersicht. Am Handy steht nach der Test-Mail der Versand-Block mit dem Code über der Mail, ohne feste Leiste.
  **Grund:** Die wahrscheinlichste Aktion ist hervorgehoben; eine feste Leiste mit Code und Zeitwahl verdeckte bis zu
  237 px der Seite.
- **Entscheidung (nach der Abnahme):** Ohne Recht bleibt sichtbar, was man ansehen darf; nur die Knöpfe fehlen.
  „Anhalten“ bleibt ein Nebenknopf. Das Verb heißt überall „senden“, „zugestellt“ meint weiter das Ankommen. Am
  Rechner steht die Spalte mittig (höchstens 880 px). **Grund:** Sichtbarkeit nicht ungefragt beschneiden; die
  unübliche Aktion nicht hervorheben.

## 2026-12-25 – Vorschlag Schreiben und Versenden angenommen (Karte BB05585F)

- **Entscheidung:** Lino hat Schritt 1 angenommen (Review B16BEA0E, Stand f34feede). Der Vorschlag in
  `docs/konzept/write-send-simplify.md` ist die Vorlage für den Umbau; in der App ist noch nichts geändert.
  **Grund:** Abnahme durch Lino; ersetzt den Hinweis „noch nicht angenommen“ vom 22.12.

## 2026-12-25 – Assistent: Antwort beim Abmelden und fehlender Grund (Karte 31BF1392)

- **Entscheidung:** `tag_setzen` antwortet nach dem Abmelden mit einem Satz aus Adresse, Newsletter und Folge; bei
  `all` und bei unbekannten Adressen steht auch das da. Der einzige Newsletter ohne eigenen Namen heißt darin nur
  „Newsletter“. **Grund:** Die Antwort war nur der Name des Newsletters.
- **Entscheidung:** Auch nach dem Entfernen als „falsch zugeordnet“ antwortet `tag_setzen` mit einem solchen Satz. Beim
  Entfernen eines Tags bleibt die Antwort der Name des Tags. **Grund:** Die Rückfrage nach dem Grund bietet „falsch
  zugeordnet“ selbst an (Abnahme der Karte, 25.12.).
- **Entscheidung:** Fehlt beim Entfernen des Newsletters der Grund, hört das, wer abmelden **oder** ändern darf; wer
  keins von beidem darf, bekommt weiter die Rechte-Meldung. **Grund:** Ohne Grund steht noch nicht fest, welches Recht
  nötig ist. Die Rechte zum Entfernen selbst ändern sich nicht (Entscheidung vom 24.12.).

## 2026-12-25 – PR 369 wartet auf die Veröffentlichung von 1.0.0 (Karte 3D2D4F65)

- **Entscheidung:** PR 369 wird noch nicht gemergt; `main` ist eingearbeitet, damit er bereitliegt. **Grund:** Der Zweig
  baut auf dem unveröffentlichten 1.0.0 (Entwurfs-PR 362) auf; ein Merge brächte es nach `main` und als `latest`-Abbild
  heraus. So steht es auch im angenommenen Review C7E66ABB.
- **Entscheidung:** Beim Menü gilt der Schatten aus `main` für „es geht weiter“, in den Farben der neuen Leiste; die
  dünne Linie aus 1.0.0 entfällt. **Grund:** Eine Anzeige statt zweier; `main` ist der jüngere Stand.

## 2026-12-25 – 1.0.0 enthält, was inzwischen auf `main` liegt (Karte 43D0909A)

- **Entscheidung:** Vor dem Release wird `main` in den Release-Stand geholt; „Domains & Website“, „Text ändern“ für
  eingefügtes HTML und die klare Antwort beim Abmelden gehören damit zu 1.0.0. **Grund:** Das Release wird von `main`
  gebaut, und diese Änderungen sind dort schon abgenommen und gemergt.

## 2026-12-25 – Update von alten Ständen: Rollennamen und Vorprüfung (Karte 0D38D658)

- **Entscheidung:** Ob zwei Rollennamen gleich sind, entscheidet bei der Umstellung die Datenbank, nicht das Programm.
  Gleich für die Datenbank und gleiche Rechte: eine Rolle; andere Rechte: Zusatz wie bisher. **Grund:** Der
  Eindeutigkeitsschlüssel unterscheidet weder Akzente noch „ß“/„ss“; das Update brach sonst jedes Mal ab.
- **Entscheidung:** Solange Migration 0062 noch aussteht, zählt die Vorprüfung bestätigte Tag-Anmeldungen nicht als
  „nur vorgemerkt“ (dieselbe Bedingung wie 0062). **Grund:** Die Vorprüfung läuft vor den Migrationen und lehnte
  Updates von 0.20.0 oder älter ab, obwohl 0062 diese Personen zu Abonnenten macht (Entscheidung vom 21.12.).

## 2026-12-25 – Info-Mail auch ohne Tag, abschaltbar (Karte E81257AE, Frage A6ADBFB4)

- **Entscheidung (Lino 25.12., „Ja, soll aber optional einstellbar sein“):** Anmeldeseite, Anmeldung über die eigene
  Website und Formulare ohne Tag schicken Angemeldeten „Sie sind bereits angemeldet“. Je Newsletter schaltbar
  (`mandanten.already_subscribed_mail`, Migration 0095, Vorgabe an).
- **Formulare mit Tag** schicken die Mail weiter immer: Sie sagt, dass das Thema dazugekommen ist.
- **Schalter bei „Einstellungen“ → „Anmeldung“**, neben „Anmeldeseite“ und „Bestätigungs-Mail“, nicht auf der Seite der
  Mail. **Grund:** Er steuert, was eine Anmeldung auslöst; ein Schalter auf der Mailseite sähe aus, als gälte er auch
  für Formulare mit Tag. `signup_mails.enabled` bleibt darum allein für die Willkommens-Mail.
- **Ein Zähler:** Höchstens eine Info-Mail je Adresse in 24 Stunden, gemeinsam mit den Tag-Formularen (`notify_log`,
  Art `already`). Abgeschaltet wird nichts gezählt.
- **Nur wenn alles Gewählte schon abonniert ist:** Kommt etwas Neues dazu, gilt der übliche Weg ohne Info-Mail.

## 2026-12-25 – Entwürfe als Kacheln oder Liste (Karte CB582188)

- **Entschieden (Lino, 20.12., Konzept `konzept/draft-gallery.md`, Branch `brain/124ce641-concepts`):** Umschalter
  Kacheln/Liste, die Wahl merkt sich der Browser; Kacheln nur für Entwürfe.
- **Die kleine Vorschau lädt gar nichts nach,** auch keine eigenen Bilder der Installation: Bilder stehen als graue Fläche
  mit Bild-Zeichen da, in der Größe des Bildes (26.12.: der Server ersetzt die Bildquelle, ein Ersatz per
  Stylesheet verzerrte Bilder mit `height:auto` und verdeckte die Mail; 25.12., Abnahme: kein Symbol für ein kaputtes Bild und keine Beschreibung). Grund: Wortlaut der Karte („ohne nachgeladene Inhalte“); wer die Liste ansieht, soll keinem
  fremden Server etwas verraten.
- **„Geändert von“** kommt aus dem, was am Entwurf schon steht (`edited_at`, `edited_by`). Ohne Person (älterer Entwurf,
  Befehlszeile) steht nur „Geändert“ mit dem Zeitpunkt.
- **Filter** nach Betreff, Stand und „Geändert von“; eine neue Suche beendet die Auswahl, damit nichts Unsichtbares
  gelöscht wird. Höchstens 24 Vorschauen auf einmal, dann „Mehr laden“.

## 2026-12-26 – „Text ändern“ zeigt eine breite Mail auch am Rechner ganz (Karte 106CCA0B)

Entscheidung: Ist eine eingefügte Mail breiter als der Platz im Editor (feste Spalten), wird sie auch in „Rechner“-Breite
als Ganzes verkleinert statt seitlich geschoben, wie schon am Handy (C67540B4) und im Vergleich beim Umwandeln.
Grund: Abnahme f-aba5b177: bei 1280 Pixel Fensterbreite endete die Zeile mitten im Wort, ohne sichtbaren Rollbalken.
