# Newsletter

Schlankes, quelloffenes Newsletter-System in Rust: Menschen melden sich auf einer Webseite an, bestätigen
ihre Anmeldung per E-Mail (Double-Opt-in) und können sich jederzeit wieder abmelden – auch mit einem Klick
direkt im Mail-Programm.

## Funktionsumfang (Stufe 1)

- **Formulare (Opt-in-Wege)** je Newsletter unter „Formulare“: Name, Tag, Anbindung (PHP-SDK oder eigene Domain), eigene
  Wahl der Bestätigungs-Mail und optional Cloudflare Turnstile. Der Code-Dialog zeigt den passenden Ausschnitt samt
  Einbauort. Im Test lässt das Formular nur die festgelegte Testadresse zu. Nach dem erfolgreichen Test genügt
  „Für alle freischalten“ (auch ohne Test). Ein Tag hat nie eine eigene Bestätigung: Wer schon angemeldet ist, bekommt den
  Tag sofort (mit kurzer Info-Mail; dieselbe Mail geht auch bei erneuter Anmeldung ohne Tag raus, je Newsletter abschaltbar); alle anderen bekommen die eine Bestätigungs-Mail des Newsletters, und derselbe Klick
  setzt den Tag. Die Mail ist unter „Mails an Leser“ änderbar.
  Unter der Einwilligung verlinkt der Code die Datenschutzerklärung: je Formular eine eigene Adresse (`https://…` oder
  ein Anker wie `#datenschutz`), sonst die aus den Einstellungen. Fehler stehen als eine Meldung unter dem Knopf
  (gestaltbar über `.nl-status[role=alert]`).
- **Bestätigungs-Mail** je Anmeldeweg abschaltbar (Vorgabe an): Newsletter-Anmeldung unter „Einstellungen“ und
  eingebundene Formulare unter „Formulare“. Ein Tag hat keinen eigenen Schalter.
  Ist die Mail aus, gilt der Eintrag sofort und der Einwilligungsnachweis wird gespeichert.
- **Mehrere Newsletter je Kunde:** Sind mehrere öffentlich, zeigt `/subscribe` eine Auswahl mit Haken je Newsletter;
  `/subscribe/<kennung>` ist die Seite eines Newsletters (nicht öffentliche: `404`). Jeder gewählte Newsletter wird mit
  einer eigenen Mail bestätigt, hat seinen eigenen Abmelde-Link und lässt sich einzeln abmelden; die Abmeldeseite
  bietet danach „Auch von allen anderen Newslettern abmelden“. Mit nur einem Newsletter sieht alles aus wie unten
  beschrieben. Ein zweiter Newsletter lässt sich noch nicht in der Verwaltung anlegen (Stufe D).
- **Anmeldung** unter `/subscribe`: E-Mail-Adresse, Pflicht-Häkchen zur Einwilligung, verstecktes Feld gegen
  Spam-Programme, optionale Herkunft über `?quelle=…`. Gespeichert werden Status `pending`, Zeitpunkt der
  Anmeldung, IP-Adresse, Herkunft und Version des Einwilligungstexts (siehe [Einwilligungsnachweis](#einwilligungsnachweis)). Neue, wartende und bereits angemeldete Adressen
  bekommen dieselbe Antwort. Höchstens 5 Anmeldungen je IP und Minute (IPv6 je /64). Je Empfänger geht
  höchstens eine Bestätigungs-Mail je 15 Minuten und höchstens 5 in 24 Stunden raus (in der Datenbank gezählt,
  Tabelle `notify_log`); bis dahin gilt der Link der letzten Mail weiter. Adressen werden in einer eindeutigen
  Normalform gespeichert, verglichen und angeschrieben: lokaler Teil nur ASCII (sonst abgelehnt), Domain nach
  IDNA in ASCII und klein (`BÜCHER.example` → `xn--bcher-kva.example`). Mails gehen immer an die gespeicherte Adresse.
  Je Kunde sind höchstens 200 Bestätigungs- und Link-Mails je Stunde möglich, je Absenderadresse höchstens 30.
  Wer die Grenze erreicht, erhält einen Hinweis. Die Antwort verrät dabei nie, ob die Adresse bekannt ist.
  Ohne Bestätigungs-Mail braucht die gehostete Anmeldeseite eine bestandene Torwache-Prüfung. Das gilt auch
  für eingebettete HTML-Formulare. Bei der PHP-Anbindung kann Cloudflare Turnstile die Prüfung übernehmen.
- **Bestätigung** über den Link aus der Mail (`/confirm?token=…`, 7 Tage gültig). Erst der Klick auf den
  Knopf bestätigt; das bloße Öffnen des Links (z. B. durch Link-Scanner) ändert nichts. Danach kommt eine
  Willkommens-Mail mit Abmelde-Link und den Kopfzeilen `List-Unsubscribe` und
  `List-Unsubscribe-Post: List-Unsubscribe=One-Click`.
- **Abmeldung** unter `/unsubscribe?token=…` mit Knopf, beliebig oft wiederholbar. Mail-Programme melden nach
  RFC 8058 mit einem `POST` auf genau diesen Link ab (Body `List-Unsubscribe=One-Click`); das erledigt das
  Programm selbst, ohne JavaScript. `newsletter::links::unsubscribe` liefert Link und Kopfzeilen für jede
  künftige Mail.
- **Neuer Abmelde-Link**: Ist ein Abmelde-Link ungültig oder wird `/unsubscribe` ohne Link aufgerufen, kann man
  seine E-Mail-Adresse eingeben und bekommt einen neuen Link per Mail („Vom Newsletter abmelden“, mit
  `List-Unsubscribe`). Mail nur an angemeldete Adressen; die Antwort ist für jede gültige Adresse gleich, damit
  niemand erfährt, ob eine Adresse bekannt ist. Verstecktes Feld gegen Spam-Programme, höchstens 5 Anfragen je
  IP und Minute (IPv6 je /64); je Empfänger dieselbe Grenze wie bei der Bestätigungs-Mail.
- **Schutz der Schnittstelle**: `POST /api/*` nimmt nur `Content-Type: application/json` an (sonst `415`) und,
  wenn der Browser einen `Origin` mitschickt, nur den Ursprung von `NEWSLETTER_PUBLIC_URL` (sonst `403`). So
  können fremde Webseiten über ihre Besucher keine Anmeldungen oder Link-Mails auslösen. `POST /unsubscribe`
  (Ein-Klick-Abmeldung) ist davon ausgenommen. Bestätigungs- und Link-Mails gehen über eine begrenzte
  Warteschlange im Hintergrund raus; die Antwort wartet nicht auf den Mailserver, und ein Versandfehler wird
  nur protokolliert. So verraten weder Antwortzeit noch Status, ob eine Adresse angemeldet ist.
- **Oberfläche**: Svelte 5, Tailwind 4 und shadcn-svelte-Komponenten (bits-ui), als statische Seite ins
  Programm eingebettet. Deutsch in Sie-Form, hell und dunkel, ab 320 px bedienbar, Kontrast mindestens 4,5:1.
  Name und Akzentfarbe kommen aus der Konfiguration; die Farbe wird für beide Modi automatisch so angepasst,
  dass der Kontrast reicht. Die Anmeldeseite wird wie die anderen Leserseiten unter „Mails an Leser“ gestaltet
  (Texte und Bilder über und unter dem Formular; das Formular ist ein fester Baustein).
- **Sicherheit**: strenge Content-Security-Policy ohne fremde Quellen, `nosniff`, `Referrer-Policy:
  no-referrer`, `Cache-Control: no-store` auf allen API-Antworten.
- `GET /health` meldet, dass der Prozess lebt; `GET /ready` prüft Datenbank und Schema (`/healthz` ist ein Alias).

## Mehrere Newsletter

Eine Instanz verwaltet beliebig viele Newsletter. Jeder hat eigene Empfänger, Newsletter, Mailserver, Personen und
Gruppen, eigene Akzentfarbe, eine eigene, selbst gestaltete Anmeldeseite unter `/c/<kennung>/subscribe` und eine eigene
Website-Anbindung. Wer alle Newsletter verwaltet (die erste Person aus der Einrichtung), legt Newsletter unter „Newsletter“ an,
wechselt in der Leiste zwischen ihnen und lädt je Newsletter die Verwalter ein. Der erste Newsletter ist der bisherige: seine
Seiten bleiben unter `/subscribe`.
Der Assistent nimmt bei jedem Werkzeug den Newsletter (`newsletter`) und nennt mit `newsletters` die erlaubten.
Die früheren Namen (`kunde`, `customer`, `kunden`, `customer_*`, `person_customers`, `newsletter_liste`) gelten noch eine
Version lang; `newsletter_liste` heißt jetzt `campaign_list`.

Der Schlüssel der Website-Anbindung gehört zum Newsletter und wird unter „Einstellungen“ gepflegt. Site Key und Secret Key
von Cloudflare Turnstile gehören zum Formular und werden unter „Formulare“ am jeweiligen Formular eingetragen.

## Einwilligungsnachweis

Zu jeder Adresse speichert das Programm in der Tabelle `contacts`:

| Angabe | Spalte |
|---|---|
| Zeitpunkt der Anmeldung | `signup_at` |
| IP-Adresse bei der Anmeldung | `signup_ip` |
| Zeitpunkt der Bestätigung | `confirmed_at` |
| IP-Adresse bei der Bestätigung | `confirm_ip` |
| Quelle der Anmeldung (`?quelle=…`, sonst `website`) | `source` |
| Version des Einwilligungstexts | `consent_text_version` |

Zeitpunkte in UTC. Die IP-Adresse wird wie bei der Drosselung ermittelt (siehe
[Leser-IP hinter Proxys](#leser-ip-hinter-proxys)). Meldet sich eine wartende, abgemeldete oder bereinigte Adresse
erneut an, bleiben Status und Nachweis unverändert, bis der neue Link bestätigt ist; die neue Anmeldung steht so lange
nur als offene Anfrage (`request_*`). Erst die Bestätigung übernimmt sie als Nachweis. Wer nur die Adresse kennt,
kann so keine Abmeldung aufheben, und ein späterer Import macht den Kontakt nicht wieder aktiv.

Bilder aller Seitenzustände: [`docs/bilder/stufe1/`](docs/bilder/stufe1/).

## Routen

| Methode | Pfad | Zweck |
|---|---|---|
| GET | `/subscribe`, `/subscribe/{kennung}`, `/confirm`, `/unsubscribe` | Oberfläche |
| POST | `/unsubscribe?token=…` | Ein-Klick-Abmeldung (RFC 8058), auch ohne JavaScript |
| GET | `/theme.css` | Farben aus der Konfiguration |
| GET | `/c/{kennung}/subscribe`, `…/confirm`, `…/unsubscribe`, `…/theme.css` | dasselbe für weitere Newsletter |
| GET | `/api/settings` | Absendername, Akzentfarbe, veröffentlichte Anmeldeseite, öffentliche Newsletter, Links zu Datenschutz und Impressum |
| POST | `/api/subscribe` | Anmeldung (JSON); mit eingeschaltetem Anmeldeschutz zusätzlich `protection` (Antwort des Widgets) |
| GET | `/protection/api.js` | Widget des Anmeldeschutzes (Torwache-Kern), auch unter der Domain eines Kunden |
| POST | `/protection/v1/challenge`, `/protection/v1/solve` | Aufgabe holen und Lösung abgeben (vom Widget, CORS für eingetragene Websites) |
| GET/POST | `/api/confirm` | Link prüfen / bestätigen |
| GET/POST | `/api/unsubscribe` | Link prüfen / abmelden |
| POST | `/api/unsubscribe-link` | Neuen Abmelde-Link per Mail anfordern (JSON) |
| POST | `/api/website/subscribe` | Anmeldung über den Server der Website (signiert, mit Turnstile; [unten](#anmeldung-über-den-server-der-website-php-bibliothek)) |
| GET | `/health` | Prozess lebt (ohne Abhängigkeiten) |
| GET | `/ready` | Bereit: Datenbank erreichbar, alle Migrationen eingespielt (`/healthz` ist ein Alias) |

Für Container-Healthchecks prüft `newsletter healthcheck` `/ready` selbst (das Abbild enthält weder Shell
noch curl): Exit-Code 0 nur bei Status 200. Es braucht nur `NEWSLETTER_LISTEN`.

**Schutz vor Bots** (Karten C613767C, 93BCF6BA, 91DB21BA): eigene Seite in der Verwaltung. Sie zeigt je Eingang (Anmeldeseite
unter der Systemadresse, unter der eigenen Domain, Formulare mit Torwache, Formulare mit Turnstile), was in den letzten
30 Tagen angenommen und warum abgewiesen wurde. Jedes Formular hat genau einen Schutz: keinen, die eingebaute Torwache
oder Cloudflare Turnstile (`bot_protection`: `none`, `torwache`, `turnstile`; das alte Feld `turnstile` wird weiter
angenommen). Mit Torwache löst der Browser eine kurze Rechenaufgabe, ohne Lösung antwortet `/api/subscribe` mit `422`
(`feld: "protection"`). Je Eingang lässt sich die Empfindlichkeit wählen. Für die Torwache gibt es eine eigene
Sperrliste (von dort wird nichts angenommen), Ausnahmen und drei öffentliche Listen (Tor, Spamhaus DROP,
Rechenzentren), die in der Vorgabe aus sind und nur die Aufgabe schwerer machen. Eine eingeschaltete Liste lädt das
Programm täglich (Spamhaus DROP: © The Spamhaus Project SLU; Rechenzentren: X4BNet/lists_vpn). Per MCP: `signup_protection`, `signup_protection_save` und `optin_way_save`.

Ein Antippen eines Grundes unter „Warum abgewiesen“ zeigt Website, Formular und Schritt („Prüfung gestartet“ oder
„Anmeldung abgeschickt“); eine als fremd abgewiesene Website lässt sich dort nach Rückfrage erlauben. Per MCP:
`signup_protection_rejections`. Gespeichert werden nur Rechnername der Website, Formular, Schritt, Grund und Zahl je Tag,
keine IP-Adresse und keine Seitenadresse, höchstens 20 Rechnernamen je Newsletter und Tag (der Rest zählt als „weitere“).
Den Rechnernamen meldet der Browser, er lässt sich fälschen.

Die Statuszeile „Sicherheitsprüfung abgeschlossen.“ ist in der Vorgabe unsichtbar; Fehler der Prüfung stehen immer da.
Einblenden lässt sie sich je Newsletter und je Einbindung (Anmeldeseite, einzelnes Formular) mit `status_line_save`
(`value`: `visible`, `hidden`, `default`), auf der Seite „Schutz vor Bots“ oder `POST /admin/api/signup-protection/status-line`; eingebaute Formulare
folgen ohne neuen Code (Ausnahme: Code aus Version 0.22 bis 0.24 bleibt versteckt, bis er neu eingefügt wird). Ein
eigenes `data-status` am Feld `nl-check` hat Vorrang: `screen-reader` zeigt nur Fehler, `hide-complete` blendet die
Abschlussmeldung aus, `always` oder `visible` zeigt sie.
Bilder und Browser-Test: `make protection-images`.

## Konfiguration

| Variable | Standard | Bedeutung |
|---|---|---|
| `DATABASE_URL` | – (Pflicht) | MariaDB/MySQL, z. B. `mysql://nutzer:passwort@db:3306/newsletter` |
| `NEWSLETTER_ENCRYPTION_KEY` | – (Pflicht) | Schlüssel für die Geheimnisse in der Datenbank: Mailserver-Passwörter, Claude-, Website- und DKIM-Schlüssel, Turnstile Secret Keys, zweite Anmeldestufe (32 Byte, Base64; erzeugen mit `openssl rand -base64 32`). Geht er verloren, muss all das neu eingegeben, erzeugt oder eingerichtet werden; nie ins Repo |
| `NEWSLETTER_LISTEN` | `0.0.0.0:8080` | Adresse und Port |
| `NEWSLETTER_PUBLIC_URL` | – (Pflicht) | Öffentliche Adresse für Links in Mails; ohne sie startet das Programm nicht |
| `NEWSLETTER_PASSKEY_RP_ID` / `NEWSLETTER_PASSKEY_ORIGIN` | aus `NEWSLETTER_PUBLIC_URL` | Nur falls die Verwaltung unter einer anderen Adresse läuft: Domain bzw. Ursprung der Passkeys. Passkeys gehen nur mit `https://` und einem Namen (lokal `http://localhost`), nicht mit einer IP-Adresse; sonst sind Verwaltung und Assistenten-Anmeldung aus. |

Alles Weitere steht in der Datenbank und wird in der Verwaltung gepflegt: Farbe, Texte und Einwilligungsstand der
Anmeldeseite, Absender und Postausgang, Adressen für Rückmeldung und Test-Mails, Proxys, Assistenten-Zugang,
Foto-Quellen, der Schlüssel der Website-Anbindung und je Formular Site Key und Secret Key von Turnstile. Die Texte erscheinen als reiner Text (kein HTML).
Eine nicht gesetzte oder leere Variable ergibt den Standardwert.

Fest sind Protokollstufe (`info`, Ausgabe nach stderr), Versuche je Empfänger (4), Abstand der Versanddurchläufe
(5 s), Prüfadresse von Turnstile, Abbild und die Obergrenzen je Instanz (1 CPU, 256 MB). Nur im Swarm einstellbar:
`NEWSLETTER_REPLICAS` (Zahl der Instanzen, Standard 1) und `NEWSLETTER_BEVORZUGTER_NODE` (Node mit eigenem Dienst und
eigenem Port, der allgemeine Dienst bleibt als Ersatz; leer: der Swarm verteilt frei), dazu `NEWSLETTER_BEVORZUGT_REPLICAS`
(Zahl der Instanzen auf diesem Node, Standard 1) und `NEWSLETTER_BEVORZUGT_PORT` (eigener Port, Standard 38091), siehe [Deploy-Anleitung](docs/deploy-anleitung.md#repliken-und-bevorzugter-node).

Die Konfiguration eines Einsatzes (Name, Farbe, Texte, Adressen, Zugangsdaten) liegt außerhalb dieses Repos
(Umgebungsdatei auf dem Server und Datenbank); hier stehen nur neutrale Beispielwerte.

Die Datenbanktabellen legt das Programm beim Start selbst an (`migrations/`).

### Mailserver und Absender

Postausgang, Versandgrenzen und Absender stehen nicht in der Umgebung, sondern in der Datenbank. Unter „Mailserver“
steht nur der Zugang (Server, Anmeldung, Grenzen), unter „Absender“ Name, Adresse, Antwort-Adresse, der Mailserver
und der DKIM-Weg („Newslettersystem signiert selbst“ oder „Schlüssel vom Mail-Anbieter“). Beim eigenen Schlüssel prüft die
Seite auch eine angekommene Test-Mail auf gültige Unterschrift. Je Absender zeigt die
Verwaltung die DNS-Einträge (SPF, DKIM, DMARC, MX) zum Kopieren mit Live-Prüfung je Eintrag; solange sie nicht
passt, warnen Test-Mail und Freigabe.

Mailserver und Absender gehören der ganzen Installation: Anlegen, Ändern, Löschen und den Standard wählen darf nur,
wer alle Newsletter verwaltet. Genau ein Absender ist der Standard; einem Newsletter lässt sich ein anderer zuweisen
(Recht `mailserver.verwalten`). Newsletter, Bestätigungs-, Willkommens- und Abmelde-Mails gehen über Mailserver und
Absender des Newsletters; ein freigegebener Versand behält den geprüften. Wer nicht alle Newsletter verwaltet, sieht
keine Zugangsdaten. Passwörter und DKIM-Schlüssel stehen nur verschlüsselt in der Datenbank
(`NEWSLETTER_ENCRYPTION_KEY`) und kommen nie an die Oberfläche zurück. „Test-Mail an mich“ prüft einen Mailserver
mit einer Mail an die angemeldete Person, „Verbindung testen“ prüft Verbindung und Anmeldung, ohne etwas zu senden.
Im Assistenten: `mail_servers`, `mail_server_check`, `mail_server_test`, `mail_server_save`, `mail_server_delete`,
`senders`, `sender_dns`, `sender_test`, `sender_signature_check`, `sender_assign`, `sender_save`, `sender_default`, `sender_delete` (Passwörter nur in der
Verwaltung). Konzept: [docs/konzept/senders.md](docs/konzept/senders.md).

**Rückläufer.** Unter „Mailserver“ → „Rückläufer“ → „Einrichten“ steht das Postfach (IMAP), in dem
Unzustellbar-Meldungen ankommen. Es wird alle 5 Minuten gelesen, ohne etwas zu löschen oder als gelesen zu markieren;
erkannte Meldungen stehen im Bericht des Versands unter „Nicht zustellbar“. POP3 wird nicht unterstützt. Bei einer
Absenderadresse auf fremder Domain landen die Meldungen erst dann in diesem Postfach, wenn der DKIM-Schlüssel des
Programms bei der Domain steht (`docs/konzept/send-as-domain.md`).

## Leser-IP hinter Proxys

Drosselung und Einwilligungsnachweis brauchen die IP-Adresse des Lesers. Steht das Programm hinter eigenen
Proxys (Reverse-Proxy, Load-Balancer), nennt die Verwaltung unter „Server“ bei „Zusätzliche Proxys“ deren Adressen
oder Netze (CIDR, IPv4 und IPv6, kommagetrennt). Verbindungen aus privaten Netzen (Docker, Firmennetz) gelten ohnehin
als eigener Proxy:

- **Kein Proxy eingetragen und keine Verbindung aus einem privaten Netz:** keinem Header trauen; es gilt die Adresse der Verbindung.
- **Verbindung von einem eingetragenen Proxy:** `X-Forwarded-For` wird von rechts nach links gelesen; es
  zählt der erste Eintrag, der kein eingetragener Proxy ist. Ist die Kette leer oder enthält sie einen
  ungültigen Eintrag, gilt die Adresse der Verbindung; besteht sie nur aus eingetragenen Proxys, der äußerste
  Eintrag.
- **Verbindung von einer anderen Adresse:** der Header wird ignoriert – so kann niemand eine fremde IP
  vortäuschen.

**Nur die eigenen Proxys eintragen**, nie ganze fremde Netze oder `0.0.0.0/0`: Jede eingetragene Adresse
darf die Leser-IP bestimmen. Ein ungültiger Eintrag wird beim Speichern abgelehnt.

### Anmeldung über den Server der Website (PHP-Bibliothek)

Damit die Adresse des Newsletter-Systems verborgen bleibt, nimmt der Server der Website das Formular entgegen
und reicht es mit der PHP-Bibliothek [`sdk/php`](sdk/php/README.md) an `POST /api/website/subscribe` weiter:

- **Schlüssel:** Jede Anfrage ist mit dem Schlüssel des Kunden signiert (Schlüsseldatei unter „Domains & Website“, „Adresse in E-Mails“) (HMAC-SHA256 über Zeit und Inhalt,
  Kopfzeilen `X-Newsletter-Time` und `X-Newsletter-Signature`, höchstens 5 Minuten Abweichung). Ohne gültige
  Signatur: `401`, es passiert nichts. Ohne Schlüssel ist der Weg aus (`404`).
- **Leser-IP:** Die Bibliothek schickt die IP des Lesers als `reader_ip` mit (aus `REMOTE_ADDR`, hinter eigenen
  Proxys der Website aus deren Kopfzeile). Gedrosselt, an Turnstile übergeben und als Einwilligungsnachweis
  gespeichert wird diese IP, nicht die des Website-Servers. Der Website-Server gehört deshalb **nicht** in
  den Proxys.
- **Turnstile:** Das Formular der Website zeigt das Turnstile-Widget; dessen Antwort geht als `turnstile` mit.
  Das Programm prüft sie mit dem Secret Key des Formulars (Feld `form` im Aufruf, Seite „Formulare“) und der Leser-IP bei
  Cloudflare; ohne `form` mit dem früheren Secret Key des Kunden. Nicht bestanden:
  `422` mit `field: "turnstile"`; Turnstile nicht erreichbar: `503`, nichts gespeichert.
- Danach wie `/api/subscribe`: Honeypot `website`, Prüfung von Adresse und Einwilligung, Double-Opt-in-Mail (abschaltbar, dann `"immediate": true` in der Antwort). Die früheren Namen (`/api/website/anmelden`, `interesse`, Kopfzeilen
  `X-Newsletter-Zeit`/`-Signatur`) gelten für schon eingebaute Bibliotheken weiter, mit den früheren Antworten.

Beleg: Rust-Tests `website_anmeldung_*` (`tests/api.rs`), PHP-Tests `sdk/php/tests/client_test.php` und E2E-Test
`p_php_bibliothek_der_website_meldet_mit_schluessel_und_turnstile_an` (PHP-Bibliothek als Prozess gegen das
Programm, Turnstile als Attrappe, Mail in Mailpit).

## Versand

Ein Newsletter wird als Entwurf angelegt, kann als Test-Mail an eine einzelne Adresse gehen und wird dann
freigegeben. Die Freigabe legt für jeden Kontakt mit Status `subscribed` (nie für `unsubscribed` oder `cleaned`) genau eine Sendung an (eindeutig je
Newsletter und Kontakt; ein zweiter Aufruf ändert nichts). Ein Hintergrund-Task im Programm arbeitet die
wartenden Sendungen ab. Eine öffentliche HTTP-Schnittstelle dafür gibt es noch nicht; gesteuert wird über ein
internes Unterkommando mit derselben Konfiguration wie das Programm:

```sh
newsletter campaign create --subject "Betreff" --text text.txt [--html text.html]   # gibt die ID aus
newsletter campaign update ID --subject "Betreff" --text text.txt [--html text.html] # Entwürfe und angehaltene
newsletter campaign test ID pruefer@example.test   # Test-Mail an genau eine Adresse; oben darin der Freigabe-Code
newsletter campaign approve ID CODE                # freigeben mit dem Code der letzten Test-Mail, gibt die Zahl der Sendungen aus
newsletter campaign pause ID | resume ID [CODE]    # anhalten, fortsetzen (CODE nur nach Textänderung)
newsletter campaign report ID                      # Bericht als JSON
```

**Test-Mail und Freigabe:** Die Test-Mail („[Test] …“) beginnt mit einem Hinweiskasten: wie viele
angemeldete Empfänger der Newsletter bei Freigabe bekäme und ein **Freigabe-Code** aus 6 Ziffern. Der Code
ist zufällig, steht nur in der Test-Mail und gilt nur für genau diese Fassung (Betreff, Text, HTML): Jede
Änderung braucht eine neue Test-Mail. Freigeben geht – über das Unterkommando wie über den Assistenten – nur
mit diesem Code; eine zweite Freigabe ist ein Fehler. Nach 5 falschen Eingaben gilt der Code nicht mehr, erst
eine neue Test-Mail bringt einen neuen. Gibt es keine angemeldeten Kontakte, lehnt die Freigabe
ab und der Newsletter bleibt Entwurf. Der Abmelde-Link der Test-Mail ist durch einen Hinweis ersetzt („steht
nur im echten Newsletter“), es gibt dort also keinen Link ins Leere.

**Rückmeldung:** Ist ein Newsletter fertig verschickt, geht genau eine Mail „Versand abgeschlossen: Betreff“
an die Adressen unter „Einstellungen“ bei „Bericht nach dem Versand an“ – mit gesendet, übersprungen und den nicht erreichbaren Adressen
samt Grund in einfacher Sprache (z. B. „Postfach gibt es nicht“, „Postfach ist voll“), ohne Codes des
Mailservers. War der eigene Postausgang nicht erreichbar oder ließ sich die Mail nicht bauen, sagt die
Rückmeldung das, statt es der Adresse zuzuschreiben. Der Rohtext bleibt nur im Bericht von `campaign report`;
auch der Assistent bekommt ihn nicht. Ist eine Adresse falsch, veraltet oder unbekannt, enden Rückmeldung
und `bericht` mit demselben Hinweis: eine richtige Adresse in der Verwaltung mit „Empfänger hinzufügen“
eintragen, oder die Person meldet sich selbst über die Website an. Bei vollem Postfach, Ablehnung oder Systemfehlern fehlt der Hinweis, weil er
dort nicht passt. Die Anleitung des Servers sagt dem Assistenten dasselbe, damit er keinen anderen Weg vorschlägt.

Jeder Empfänger bekommt eine eigene Mail: Text (`text/plain`), mit HTML-Fassung als `multipart/alternative`.
Das System hängt eine Fußzeile mit dem persönlichen Abmelde-Link an und setzt `List-Unsubscribe` und
`List-Unsubscribe-Post`. Wer sich nach der Freigabe abmeldet oder bereinigt wird, wird übersprungen (Status `skipped`).

Ohne Adresse unter „Bericht nach dem Versand an“ gibt es keine Rückmeldung.

- **Drosselung:** Höchstens so viele Mails je Minute, Stunde und Tag, wie der Mailserver erlaubt (in der Verwaltung je
  Mailserver; `0` = keine Grenze). Die Grenzen werden aus den Sendezeiten in der Datenbank berechnet (gleitende
  Fenster über alle Newsletter desselben Mailservers) und gelten daher auch über Neustarts hinweg.
- **Fehler:** Vorübergehende Fehler (SMTP 4xx, Verbindungsfehler) werden nach 1, 5 und dann je 30 Minuten
  wiederholt, bis vier Versuche erreicht sind. Endgültige Fehler (5xx) gelten sofort als
  fehlgeschlagen. Der Bericht nennt Adresse und Fehlertext.
- **Kein Doppelversand:** Ein Durchlauf läuft je Datenbank immer nur einmal gleichzeitig (benannte Sperre).
  Jede Sendung wird vor dem Aufruf des Mailservers in einer eigenen Transaktion als `sending` markiert
  (`SELECT … FOR UPDATE SKIP LOCKED`). Bricht das Programm mitten im Senden ab, bleibt sie in diesem Zustand;
  nach 10 Minuten wird sie als fehlgeschlagen gemeldet („Versand unterbrochen … Zustellung unklar“) und
  **nicht** erneut gesendet. Lieber einmal nicht zugestellt und gemeldet als doppelt.
- Sind alle Sendungen erledigt, wechselt der Newsletter in den Status `done`.

## Import aus Mailchimp

Bestehende Kontakte lassen sich aus dem CSV-Export von Mailchimp übernehmen. Der Import verschickt **keine**
Mails (weder Bestätigung noch Willkommen) und braucht nur `DATABASE_URL`.

**Exportieren:** In Mailchimp unter *Audience → Export audience → Export CSV* den Export anfordern. Heraus
kommt ein ZIP mit je einer CSV-Datei pro Status: `subscribed_email_audience_export_….csv` (angemeldet),
`unsubscribed_…` (abgemeldet), `cleaned_…` (bereinigt, dauerhaft unzustellbar) und gegebenenfalls
`nonsubscribed_…`. Der Klickweg samt Probelauf steht in der
[Deploy-Anleitung, Schritt 8](docs/deploy-anleitung.md#8-kontakte-aus-mailchimp-importieren).

```sh
newsletter import mailchimp --zip export.zip \
  [--zeitzone Europe/Berlin] [--einwilligung-version mailchimp-import] \
  [--ohne-bestaetigung uebernehmen|ueberspringen] [--json] [--ausfuehren]
```

Das ZIP wird nicht entpackt; auch die Verwaltung (*Import*) nimmt es direkt an. `nonsubscribed_…` und SMS-Daten
werden nicht übernommen und im Bericht genannt; ein CSV, das sich keiner Art zuordnen lässt, bricht ab. Statt
des ZIPs gehen die entpackten Dateien einzeln: `--angemeldet CSV --abgemeldet CSV --bereinigt CSV`.

Jede Datei ist optional, mindestens eine ist nötig. **Ohne `--ausfuehren` ist es ein Trockenlauf**: nichts wird
gespeichert, es kommt nur der Bericht. Mit `--ausfuehren` läuft alles in einer Transaktion – alles oder
nichts. Eine Datei, die sich nicht lesen lässt (z. B. falsche Spaltenzahl), bricht vor dem Speichern mit
Datei und Zeilennummer und einem Exit-Code ≠ 0 ab.

**Lesen:** Spalten werden über ihren Namen gefunden (Groß-/Kleinschreibung egal); Pflicht ist nur
`Email Address` (auch `E-Mail-Adresse`), fehlende und unbekannte Spalten sind in Ordnung. Eine Datei mit
`UNSUB_TIME` oder `CLEAN_TIME` wird nicht als Angemeldete angenommen. BOM, CRLF und Felder in Anführungszeichen
mit Kommas oder Zeilenumbrüchen werden verarbeitet. Zeitangaben (`YYYY-MM-DD HH:MM:SS`) gelten in der Zeitzone
aus `--zeitzone` (Standard Europe/Berlin, wie in der Verwaltung und beim Assistenten) und werden in UTC gespeichert.

**Regeln:**

- Die Datei bestimmt den Status: angemeldet → `subscribed`, abgemeldet → `unsubscribed`, bereinigt → `cleaned`.
  Bereinigte Kontakte bekommen wie abgemeldete nie eine Mail. Meldet sich eine abgemeldete oder bereinigte
  Adresse später selbst über das Formular an, läuft das normale Double-Opt-in.
- Einwilligungsnachweis: `OPTIN_TIME` → `signup_at`, `OPTIN_IP` → `signup_ip`, `CONFIRM_TIME` →
  `confirmed_at`, `CONFIRM_IP` → `confirm_ip`, `source` = `mailchimp-import`, `consent_text_version` aus
  `--einwilligung-version`. `UNSUB_TIME` bzw. `CLEAN_TIME` → `unsubscribed_at` (bei bereinigten Kontakten der
  Zeitpunkt der Bereinigung).
- Angemeldete ohne `CONFIRM_TIME` werden übernommen (`confirmed_at` bleibt leer) und gezählt; mit
  `--ohne-bestaetigung ueberspringen` werden sie nicht übernommen.
- Doppelte Adressen (ohne Groß-/Kleinschreibung, ohne Leerzeichen am Rand) werden zusammengeführt, auch über
  Dateien hinweg: inaktiv gewinnt (bereinigt vor abgemeldet vor angemeldet), bei gleichem Status die früheste
  Anmeldung.
- Abgleich mit der Datenbank: Ein hier abgemeldeter oder bereinigter Kontakt wird durch den Import **nie**
  aktiv (ein abgemeldeter kann noch bereinigt werden). Ein aktiver Kontakt (wartend oder angemeldet) wird durch
  eine Zeile aus der Abgemeldet- oder Bereinigt-Datei inaktiv – außer er hat sich hier nach dieser Abmeldung
  neu bestätigt (`confirmed_at` jünger als `UNSUB_TIME`/`CLEAN_TIME`); dann bleibt er aktiv und wird eigens
  gezählt. Ein wartender Kontakt wird durch eine Angemeldet-Zeile angemeldet und übernimmt den Nachweis aus
  Mailchimp. Der Nachweis eines bereits angemeldeten Kontakts wird nie überschrieben.
  Leere Nachweisfelder werden ergänzt, aber nur bei Kontakten, die aus Mailchimp stammen.
- **Tags:** Die Spalte `TAGS` wird übernommen, fehlende Tags werden angelegt. Sie zählen beim Versand: Ein Versand an
  einen Tag erreicht alle angemeldeten Personen mit diesem Tag, gleich woher der Tag kommt. Abgemeldete und wer zu dem Tag schon eine Eintragung hat,
  bekommen ihn nicht; ohne das Recht, Tags zu setzen bzw. anzulegen, werden nur die Adressen importiert. Andere
  Spalten (Name, Notizen, Geodaten usw.) werden nicht übernommen und im Bericht genannt.
- Jeder neue Kontakt bekommt einen Abmelde-Token. Ein zweiter Lauf mit denselben Dateien ändert nichts.
- Ungültige oder leere Adressen werden übersprungen, nicht lesbare Zeitangaben oder IP-Adressen bleiben leer;
  beides nennt der Bericht mit Datei, Zeilennummer und gekürzter Adresse (`a…@example.test`).

**Bericht** (Text auf Deutsch, mit `--json` maschinenlesbar): gelesene Zeilen je Datei, neu angelegt je
Status, geändert je Art (z. B. `pending -> subscribed`), unverändert, zusammengeführte Doppelte, ohne
Bestätigungszeit, nach Abmeldung neu angemeldet und deshalb aktiv geblieben (zählt auch als unverändert),
übersprungene Zeilen und leer gelassene Angaben mit Grund – und ob gespeichert wurde
(„Trockenlauf – nichts gespeichert“). Trockenlauf und echter Lauf liefern dieselben Zahlen.

**Echte Exportdateien gehören nie ins Repo.** Sie enthalten personenbezogene Daten; `.gitignore` schließt
übliche Exportnamen aus. Testdaten liegen erfunden unter `tests/fixtures/mailchimp/`.

## Bedienung durch den Assistenten (MCP)

Ein KI-Assistent wie Claude bedient über MCP (Model Context Protocol) Entwurf, Test-Mail, Freigabe, Anhalten,
Bericht und den Import aus Mailchimp. Im Betrieb ist das ein **öffentlicher Endpunkt `/mcp`** (Streamable
HTTP), geschützt mit OAuth; `newsletter mcp` spricht dieselben Werkzeuge über stdio und dient nur lokalen
Tests. Die Konfiguration ist dieselbe wie beim Unterkommando `campaign` (Datenbank, Schlüssel; Mailserver aus der Datenbank), dazu:

| Variable | Bedeutung |
|---|---|
| `NEWSLETTER_MCP_IMPORT_DIR` | Ordner mit den Mailchimp-Exportdateien. Importiert wird nur aus diesem Ordner (keine absoluten Pfade, kein `..`); ohne Eintrag ist der Import über den Assistenten aus. |

Der Rest steht in der Datenbank und wird in der Verwaltung gepflegt:

- **Prüfadressen** („Einstellungen“, „Test-Mails des Assistenten an“, durch Komma getrennt): Test-Mails gehen nur an diese
  Adressen; ohne Eintrag gibt es keine Test-Mail und damit auch keine Freigabe.
- **Rückmeldung** („Einstellungen“, „Bericht nach dem Versand an“): gilt auch ohne Assistent.
- **Fotos aus dem Chat** („Server“, „Erlaubte Quellen“): Ursprünge, von denen `foto_uebernehmen` Fotos laden darf
  (z. B. `https://chat.example.test`). Nur die Download-Links der Chat-Anhänge; ohne Eintrag ist die Übernahme von Fotos
  aus dem Chat aus.
- **Assistenten-Zugang** („Server“): schaltet `/mcp` mit OAuth ein; sonst gibt es keinen Netzzugang. Verlangt `https://`
  in `NEWSLETTER_PUBLIC_URL` (außer `localhost`) und eine Adresse ohne Pfad.

Werkzeuge:

| Werkzeug | Wirkung |
|---|---|
| `entwurf_speichern` | Entwurf anlegen (ohne `id`) oder ändern; verschickt nichts |
| `test_mail_senden` | Test-Mail an eine Prüfadresse (ohne Angabe an die erste eingetragene, damit der Assistent nicht nachfragen muss); nennt die Zahl der Empfänger bei Freigabe. Den Freigabe-Code bekommt der Assistent **nicht**, er steht nur in der Test-Mail |
| `freigeben` | Versand an alle Angemeldeten; nur mit dem Freigabe-Code, den die Person aus der Test-Mail nennt |
| `anhalten` / `fortsetzen` | Versand anhalten und wieder aufnehmen; verschickte Mails bleiben verschickt |
| `bericht` | Zustand, gesendet, wartend, übersprungen, nicht erreichbare Adressen mit Grund; bei einem Entwurf die Zahl der Empfänger bei Freigabe |
| `check_draft` | Spam-Einschätzung zum gespeicherten Entwurf (eigene Regeln zu Links, Betreff, Bildern, Absender); `test_mail_senden` nennt die Hinweise mit. Dasselbe steht am Entwurf unter „Test und Freigabe“. Nur eine Warnung, nichts geht an fremde Dienste |
| `overview` | die Zahlen der Übersicht (angemeldet, unbestätigt, abgemeldet, unzustellbar) und die Reihen der drei Diagramme für `30d`, `12m` oder `all`; die Reihen der Versände nur mit Recht zum Lesen der Versände |
| `campaign_list` | die letzten 20 Versände mit Nummer, Betreff, Zustand und Zahlen – für ein neues Gespräch ohne Nummer |
| `import_mailchimp` | ohne `ausfuehren_code` Probelauf mit Bericht und Code; mit dem Code des Probelaufs wird gespeichert |
| `media_upload` | Bild aus dem Chat über den Download-Link des Anhangs in „Medien“ ablegen; liefert Link und ein fertiges `<img>` für `entwurf_speichern`. `foto_uebernehmen` ist der alte Name dafür |
| `media_list` / `media_get` | Bilder mit Link, Größe, Beschreibung, Abrufen und belegtem Speicher; je Bild die Newsletter, die es zeigen |
| `media_update` | Beschreibung eines Bildes ändern |
| `media_replace` / `media_restore_previous` | Datei austauschen (der Link bleibt; bei verschickten Mails nur mit `confirm`) und die frühere Fassung 30 Tage lang zurückholen |
| `media_delete` | Bild löschen; bei verwendeten Bildern nur mit `confirm` |
| `optin_ways` / `optin_way_save` / `optin_way_delete` | Formulare für Websites auflisten, anlegen oder ändern (mit Code und Einbauort) und löschen |
| `optin_way_test` / `optin_way_publish` | Testadresse festlegen und nach erfolgreichem Eintrag für alle freischalten |
| `optin_way_link_address` | Adresse für Bestätigungen je Formular setzen (Standard, Eigene Domain (DNS), Über Ihre Website); lesen: `optin_ways` |
| `newsletter_aendern` | Name (Recht „Name eines Newsletters ändern“, in der Verwaltung auf der Seite „Newsletter“) oder Kennung (Recht „Kennung eines Newsletters ändern“) eines Newsletters ändern |

Jede Antwort kommt als Text und strukturiert; die strukturierte Fassung enthält den Text zusätzlich im Feld
`meldung`, weil manche Clients dem Modell nur sie weitergeben.

**Ablauf im Chat:** Die Person schickt Text, der Assistent speichert den Entwurf und schickt eine Test-Mail
an ihre Prüfadresse. Er sagt ihr, an wie viele Empfänger der Newsletter ginge. Sie liest die Test-Mail, nennt
den Freigabe-Code aus dem Hinweiskasten und sagt „an alle senden“. Merkt sie während des Versands einen Fehler,
hält der Assistent an. Ist alles verschickt, kommt die Rückmeldung per Mail an die Adressen unter „Bericht nach dem Versand an“ (ohne Eintrag keine Mail; `freigeben` sagt das dann). Test-Mails gibt es nur für Entwürfe.

**Schutz vor ungewolltem Versand:** Freigeben kann nur, wer die Test-Mail gelesen hat: Der Code ist zufällig
und steht nur dort, nicht in der Antwort an den Assistenten. Er gilt nur für die getestete Fassung
(Fingerabdruck in `campaigns.tested_hash`); jede Änderung braucht eine neue Test-Mail. Das Unterkommando
`campaign approve` verlangt denselben Code. Nach 5 falschen Codes (über beide Wege zusammen) gilt der Code
nicht mehr; die Antwort sagt dann, dass eine neue Test-Mail nötig ist. So lässt sich der Code nicht
durchprobieren. Eine zweite Freigabe und eine Freigabe ohne angemeldete Kontakte
sind Fehler; der Newsletter bleibt dann Entwurf. `freigeben` und `fortsetzen` sind als folgenreich
(`destructiveHint`) markiert. Der Import speichert nur mit dem Code eines Probelaufs mit genau denselben
Dateien (Inhalt) und Einstellungen.

**Medien (Bilder für Mails):** Unter „Medien“ lädt man Bilder hoch und kopiert ihren festen Link; dasselbe geht
über den Assistenten. Angenommen werden JPEG, PNG, GIF und WebP bis 15 MB. Fotos werden nach der Exif-Angabe
gedreht, auf 1200 Pixel Breite verkleinert und als JPEG neu gespeichert – ohne Exif-Daten wie Aufnahmeort und
Gerät. PNG mit Transparenz bleibt PNG, GIF bis 1 MB bleibt unverändert (größere: nur das erste Bild), HEIC wird mit
einer Anleitung abgelehnt. Beim Hochladen zeigt der Dialog Vorher und Nachher (Größe, Format, Pixel) und woran sich der
Dateiname im Link geändert hat; Bilder lassen sich auch in den Dialog ziehen. Die Bilder liegen in der Datenbank (Tabelle `media`) und sind öffentlich unter
`<öffentliche Adresse>/media/<zufall>/<dateiname>` erreichbar; in Mails steht die „Adresse in E-Mails“ des Kunden.
„Ersetzen“ behält den Link und hebt die bisherige Fassung 30 Tage auf. Gelöscht wird nur von Hand; steckt ein Bild in
einem Newsletter, fragt das Programm nach. Mail-Programme dürfen ein Bild einen Tag zwischenspeichern.

Schickt die Person im Chat ein Foto, gibt der Assistent `media_upload` den Download-Link des Anhangs. Das Programm
lädt nur von den erlaubten Quellen („Server“, „Erlaubte Quellen“) (ohne Umleitungen, höchstens 15 MB, 20 s). Fotos aus der Zeit
vor den Medien (Tabelle `fotos`, Links `/photos/<zufall>.jpg`) übernimmt das Update in „Medien“; die alten Links
funktionieren weiter. Wer die PHP-Bibliothek auf der eigenen Website nutzt: Die Bibliothek und `newsletter.php` neu
herunterladen, damit auch PNG- und GIF-Bilder mit dem richtigen Dateityp ankommen.

Andere Bilder gehen weiter als Link auf ein öffentlich erreichbares Bild (`<img src="https://…">`, z. B. aus
der Mediathek der Website). Eingebettete (`data:`), lokale oder `http://`-Bilder lehnt `entwurf_speichern` mit
Erklärung ab, weil Mail-Programme sie nicht verlässlich zeigen. Gründe und Grenzen stehen in
[docs/entscheidungen.md](docs/entscheidungen.md).

**Zugang (OAuth, Bauart wie thermoctl):** Der Assistent findet über `/.well-known/oauth-protected-resource`
(auch mit `/mcp` dahinter) und `/.well-known/oauth-authorization-server` den eingebauten OAuth-Server. Er meldet
sich unter `/oauth/register` selbst an (nur öffentliche Clients, Rücksprung `https://` oder
`http://localhost`); das gibt ihm noch kein Recht. Unter `/oauth/authorize` meldet sich eine Person mit ihrem
Benutzer (Konzept 2.3) an und stimmt zu; Code-Verfahren mit PKCE `S256`, `resource` ist Pflicht und muss
`<öffentliche Adresse>/mcp` sein. `/oauth/token` tauscht den Code (5 Minuten, genau einmal) gegen ein
Zugriffs-Token (1 Stunde) und ein Refresh-Token (30 Tage, bei jeder Erneuerung ersetzt). Ein zweimal
vorgelegter Code oder ein wiederverwendetes Refresh-Token sperrt die ganze Anmeldung; `/oauth/revoke`
widerruft sie (RFC 7009). Tokens stehen nur als SHA-256 in der Datenbank.

Scopes sind die Rechte der Benutzergruppen: `assistent.lesen` (`bericht`, `campaign_list`, `check_draft`) und
`assistent.versenden` (alle übrigen Werkzeuge). Zusätzlich verlangt jedes Werkzeug dasselbe Recht wie die
Verwaltung (zum Beispiel „Versände freigeben“ für `freigeben`), nur für die Newsletter, für die beide gelten. Ein Token trägt nur Rechte, die die Person selbst hat; jede
Anfrage prüft Sperre und Rechte neu. `tools/list` zeigt nur erlaubte Werkzeuge, ein Aufruf ohne passenden
Scope bekommt `403` mit `WWW-Authenticate: Bearer error="insufficient_scope"`. Ohne oder mit ungültigem Token
antwortet `/mcp` mit `401` und verweist per `resource_metadata` auf die Metadaten. Ein fremder
`Origin`-Header ergibt `403`; `GET /mcp` ergibt `405` (kein SSE-Strom, jede Antwort kommt als JSON). Der
eigentliche Versand läuft wie immer im Hintergrund des Hauptprogramms.

**Anbindung im Betrieb:** Connector-URL `https://<öffentliche Adresse>/mcp` in Claude oder Todolino eintragen
und anmelden; Schritte und Schnellprobe in der [Deploy-Anleitung, Schritt 6](docs/deploy-anleitung.md#6-assistent-anbinden).
Benutzer legt `newsletter benutzer anlegen --email … --name …` an; die Person richtet über den ausgegebenen
Link (60 Minuten, einmal) ein Passwort oder einen Passkey ein. Auf der Seite „Assistent verbinden“ geht beides.

### Anmeldung: Passwort oder Passkey

- **Passwort:** mindestens 12 Zeichen, keine Sonderzeichen-Pflicht, häufige und naheliegende Passwörter werden
  abgewiesen (lokale Liste), gespeichert als Argon2id. Auf einem unbekannten Gerät kommt zusätzlich ein
  sechsstelliger Code per E-Mail (10 Minuten, fünf Versuche); das Gerät lässt sich 90 Tage merken.
- **Zweite Stufe (freiwillig):** Authenticator-App mit 10 Wiederherstellungscodes; sie ersetzt den Code per Mail.
  Personen mit Rechten über alle Newsletter dürfen ein Passwort nur mit zweiter Stufe nutzen.
- **Passkey:** wie bisher, gleichwertig.
- **Mailserver gestört:** Passkey und zweite Stufe gehen weiter. Sonst am Server:
  `newsletter benutzer link --email <adresse>` gibt einen Anmelde-Link aus,
  `newsletter benutzer zweistufig-aus --email <adresse>` schaltet die zweite Stufe ab.

Für den Import über den Assistenten ein Verzeichnis des Servers schreibgeschützt in den App-Container
einhängen (z. B. `- /srv/newsletter/import:/import:ro` unter `volumes:`) und `NEWSLETTER_MCP_IMPORT_DIR=/import`
setzen. Für lokale Tests geht auch `"command": "newsletter", "args": ["mcp"]` (stdio) mit allen Variablen
in `env`.

## Betrieb

### Swarm (Regelweg)

Stack [`deploy/swarm/stack.yaml`](deploy/swarm/stack.yaml), Updates nur über
[`deploy/swarm/update.sh`](deploy/swarm/update.sh) (Trockenlauf, Backup, Migrationsjob `newsletter migrate`,
rollierend, Rückweg), Abbild `ghcr.io/magicalwig34653/newsletter-rs` (linux/amd64 und linux/arm64, Tags
`sha-<kurz>` und `latest`). Datenbank über `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER`; Geheimnisse als Swarm-Secrets über `DB_PASSWORD_FILE` und `NEWSLETTER_ENCRYPTION_KEY_FILE`.
Schritte: [Deploy-Anleitung, Abschnitt Swarm](docs/deploy-anleitung.md#swarm); Werte: [docs/BETRIEB.md](docs/BETRIEB.md);
Begründungen: [docs/entscheidungen.md](docs/entscheidungen.md).
Update nur ab v0.12.0; ältere Installationen zuerst auf v0.16.0 (dort läuft die Übernahme alter `.env`-Werte). Zeilen, die das
Programm nicht mehr liest, nennt `settings.sh --check` als Hinweis; „Alte Zeilen aufräumen“ im Menü (oder `--cleanup`)
entfernt sie mit Sicherung.

| Variable | Standard | Bedeutung |
|---|---|---|
| `NEWSLETTER_ENCRYPTION_KEY_OLD`, `NEWSLETTER_ENCRYPTION_KEY_OLD_FILE` | – | Nur beim Schlüsselwechsel: der bisherige Schlüssel ([Deploy-Anleitung](docs/deploy-anleitung.md#schlüssel-wechseln)) |
| `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER`, `DB_PASSWORD_FILE` | –, `3306`, `newsletter`, `newsletter` | Datenbank in Einzelteilen (Swarm); mit `DB_HOST` bleibt `DATABASE_URL` unbeachtet. Ohne TLS |
| `DB_PASSWORD_SECRET`, `ENCRYPTION_KEY_SECRET`, `ENCRYPTION_KEY_OLD_SECRET` | `<STACK>_<Zweck>` | Namen der Swarm-Secrets in `.env`; `settings.sh --secret-file` trägt ein neues für Datenbank-Passwort und Schlüssel ein, `--rotate` hält den bisherigen Schlüssel bis zum Ausrollen in `ENCRYPTION_KEY_OLD_SECRET` |
| `DATABASE_URL_FILE`, `NEWSLETTER_ENCRYPTION_KEY_FILE` | – | `DATABASE_URL` bzw. der Schlüssel für die Geheimnisse in der Datenbank aus einer Datei (Swarm-Secret); nie beides zugleich |
| `NEWSLETTER_SWARM_PORT` | `38090` | Host-Port der App (Routing Mesh, wie Todolino 38080); der TLS-Proxy des Servers leitet auf `127.0.0.1:38090`. Kein fremdes Docker-Netz nötig; Port von außen sperren |
| `NEWSLETTER_RELEASE_CHANNEL` | Erstinstallation `stable`, Bestand ohne Zeile `rolling` | Woher `update.sh` den Stand holt: `stable` = neuestes GitHub-Release, `rolling` = letzter Stand von main |
| `NEWSLETTER_MIGRATE_ON_START` | `an` | `aus`: keine Migration beim Start, `/ready` meldet 503 bis `newsletter migrate` lief (im Stack gesetzt) |

### Stack aus Programm, MariaDB und Mailpit (Compose, ein Host ohne Swarm)

[`deploy/compose/compose.yaml`](deploy/compose/compose.yaml) startet das Programm mit einer MariaDB (Daten
im Volume `db-daten`) und – **nur zum Testen** – Mailpit, das alle Mails abfängt und nichts zustellt.
Alle Werte kommen aus `.env` im Projektordner; die Vorlage [`.env.example`](.env.example) enthält nur Beispiele
und gilt auch für den Swarm.

```sh
cp .env.example .env                      # Werte eintragen; .env steht in .gitignore
docker compose --env-file .env -f deploy/compose/compose.yaml up -d
docker compose --env-file .env -f deploy/compose/compose.yaml ps   # alle Dienste "healthy"?
```

Für den Echtbetrieb den Dienst `mailpit` entfernen und den Postausgang des Einsatzes in der Verwaltung unter
„Mailserver“ eintragen (Verschlüsselung STARTTLS bzw. TLS mit Port 465); zum Testen dort Server `mailpit`, Port
`1025`, Verschlüsselung „Keine“. Das Programm lauscht nur auf `127.0.0.1:${NEWSLETTER_PORT}`; nach
außen geht es über den Reverse-Proxy (TLS).

Variablen des Stacks (zusätzlich zu den Programmvariablen unter [Konfiguration](#konfiguration) und
[Versand](#versand), die der Stack an das Programm weiterreicht; die Variablen für den Assistenten stehen
unter [Bedienung durch den Assistenten](#bedienung-durch-den-assistenten-mcp)):

| Variable | Standard | Bedeutung |
|---|---|---|
| `NEWSLETTER_IMAGE_TAG` | – (Pflicht) | Fester Tag (`sha-<kurz>` oder `1.2.3`) des Abbilds `ghcr.io/magicalwig34653/newsletter-rs` |
| `NEWSLETTER_PLATFORM` | `linux/amd64` | Plattform des Servers: `linux/amd64` oder `linux/arm64` |
| `NEWSLETTER_PORT` | `8080` | Port auf `127.0.0.1` für den Reverse-Proxy |
| `MARIADB_DATABASE` / `MARIADB_USER` | `newsletter` | Datenbank und Nutzer; daraus entsteht `DATABASE_URL` |
| `MARIADB_PASSWORD` | – (Pflicht) | Passwort des Nutzers; nur Buchstaben und Ziffern, da es in der URL steht |
| `MARIADB_ROOT_PASSWORD` | – (Pflicht) | Root-Passwort der Datenbank |
| `MAILPIT_UI_PORT` | `8025` | Oberfläche von Mailpit auf `127.0.0.1` (nur Test) |
| `COMPOSE_PROJECT_NAME` | `newsletter` | Projektname für Docker Compose (bestimmt auch den Netznamen) |

Pflicht sind außerdem `NEWSLETTER_PUBLIC_URL` und `NEWSLETTER_ENCRYPTION_KEY`; fehlt eine Pflichtangabe, bricht
`docker compose` mit ihrem Namen ab.

### Reverse-Proxy und Leser-IP

Ohne weitere Angabe sieht das Programm als Leser-IP die Adresse seines Gegenübers – hinter einem Proxy also
die des Proxys. Damit Drosselung und Einwilligungsnachweis die echte Adresse des Lesers bekommen:

1. Der Proxy setzt `X-Forwarded-For` (Caddy tut das von selbst; nginx:
   `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`).
2. Die Verwaltung nennt unter „Server“ bei „Zusätzliche Proxys“ genau die Adresse, von der die Verbindungen des Proxys
   beim Programm ankommen (private Netze gelten ohnehin als eigener Proxy, dann ist nichts einzutragen). Läuft der Proxy auf dem Server selbst und verbindet sich mit `127.0.0.1:${NEWSLETTER_PORT}`,
   ist das meist das Gateway des Compose-Netzes, z. B. `172.18.0.1`:
   `docker network inspect <projekt>_default --format '{{(index .IPAM.Config 0).Gateway}}'`.
   Läuft der Proxy als Container im selben Netz, dessen Adresse in diesem Netz. Im Swarm (Proxy auf
   `127.0.0.1:${NEWSLETTER_SWARM_PORT}`, Routing Mesh) ist es das Netz `ingress`:
   `docker network inspect ingress --format '{{(index .IPAM.Config 0).Subnet}}'`.
3. Prüfen: einmal über die öffentliche Adresse anmelden und die gespeicherte Adresse ansehen –
   `SELECT signup_ip FROM contacts ORDER BY id DESC LIMIT 1;` muss die eigene öffentliche IP zeigen, nicht
   die des Proxys.

Regeln und Grenzen: siehe [Leser-IP hinter Proxys](#leser-ip-hinter-proxys).

### Sicherung und Wiederherstellung

Alle Daten liegen in der MariaDB (das Programm selbst ist zustandslos). Sicherung als Dump, im laufenden
Betrieb und ohne Sperre der Tabellen:

```sh
C() { docker compose --env-file .env -f deploy/compose/compose.yaml "$@"; }   # Abkürzung für die Befehle unten
C exec -T db sh -c 'exec mariadb-dump --single-transaction -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE"' \
  | gzip > newsletter-$(date +%F).sql.gz
```

Die Sicherung enthält personenbezogene Daten (Adressen, IP-Adressen, Einwilligungen): verschlüsselt und
außerhalb des Servers aufbewahren, alte Stände nach festem Plan löschen. Die eingebaute Sicherung
(`scripts/backup-db.sh`, auch die tägliche) behält in `backups/` die letzten `NEWSLETTER_BACKUP_KEEP` Stände
(Standard 14; steht nicht in der
`.env.example`, ändern mit `deploy/swarm/settings.sh --set NEWSLETTER_BACKUP_KEEP=7`). Wiederherstellen (überschreibt
die Tabellen der Datenbank):

```sh
C stop app
gunzip -c newsletter-2026-12-07.sql.gz \
  | C exec -T db sh -c 'exec mariadb -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE"'
C start app
```

Die Wiederherstellung regelmäßig probehalber in einen Test-Stack einspielen.

### Update und Rückweg

1. Sicherung ziehen (siehe oben) – sie ist der Rückweg.
2. Neuen Tag in `NEWSLETTER_IMAGE_TAG` eintragen (festen Tag verwenden, nicht `latest`), dann
   `C up -d app`. Beim Start spielt das Programm neue Migrationen aus `migrations/` selbst ein; mehrere
   gleichzeitig startende Instanzen warten dabei aufeinander.
3. Prüfen: `C ps` zeigt `app` als `healthy`, `C logs app` zeigt keine Fehler, die Anmeldeseite lädt.

Rückweg: Migrationen gehen nur vorwärts, sie nehmen aber nichts weg, was das vorige Abbild braucht. Also
`deploy/compose/update.sh --rollback` (setzt den alten Tag und `NEWSLETTER_MIGRATE_ON_START=aus`); die Befehle
`campaign`, `benutzer` und `import` laufen dann nicht
([Deploy-Anleitung](docs/deploy-anleitung.md#rückweg-auf-einen-älteren-stand)). Bei mehr als einem Kunden
sperrt das Skript den Rückweg vor die Kundentrennung
([Rückweg bei mehreren Kunden](docs/deploy-anleitung.md#rückweg-bei-mehreren-kunden)).
Die Sicherung aus Schritt 1 zurückspielen muss man nur, wenn Daten beschädigt sind.

### Abbild bauen und abnehmen

```sh
make image                              # Multi-Arch-Build linux/amd64 + linux/arm64, ohne Push (wie in der CI)
make image-lokal                        # beide Plattformen nacheinander bauen, als newsletter-rs:abnahme laden
make smoke PLATFORM=linux/amd64         # Smoke-Test je Plattform; SMOKE_LOG=datei.log speichert das Protokoll
make smoke PLATFORM=linux/arm64
make smoke-swarm                        # Swarm-Stack mit update.sh auf einem Wegwerf-Swarm (Docker in Docker)
make image-aufraeumen                   # nur die eigenen Abbilder und den eigenen Builder entfernen
```

Das Programm wird immer auf der Plattform des Rechners gebaut, für die andere Plattform als Cross-Build
(ohne Emulation, unter der Compiler und Linker abstürzen können). Belege der Abnahme: [`docs/abnahme/`](docs/abnahme/).

Der Smoke-Test startet das Abbild mit eigener MariaDB und Mailpit (Container `newsletter-rs-smoke-*`) und
prüft Start, Migrationen, `/healthz`, `newsletter healthcheck`, die Anmeldung bis zur Bestätigungs-Mail in
Mailpit und die Bestätigung bis zur Willkommens-Mail. Danach entfernt er nur seine eigenen Container.

## Entwicklung und Tests

Voraussetzungen: Rust (stable), Node 24, Docker, PHP ab 8.2 mit curl (PHP-Bibliothek).

```sh
make test    # Oberfläche prüfen und bauen, cargo fmt/clippy, alle Rust-Tests gegen eine eigene MariaDB, PHP-Bibliothek
make e2e     # echte E2E-Tests: Programm als Prozess, MariaDB, Mailpit, dazu Browser-Tests (Playwright)
make bilder  # Screenshots aller Seitenzustände nach docs/bilder/stufe1/
make image   # Container-Abbild für linux/amd64 und linux/arm64 bauen (ohne Push)
```

Die Skripte starten nur eigene Container (Präfix `newsletter-rs-`) und entfernen sie danach wieder.
Mails gehen in Tests ausschließlich an den Testmailserver Mailpit, Adressen nur unter `example.test`.

Oberfläche lokal entwickeln: Programm auf Port 8080 starten, dann `cd frontend && npm run dev`.

## Lizenz

MIT, siehe [LICENSE](LICENSE).
