# Adresse je Kunde ändern und englische Pfade (Konzept)

Karten 088F4FEA (Teil 1) und E6D09A52. Stand 19.12., noch nichts gebaut.

## 1. Worum es geht

Du kannst den hinteren Teil der Anmeldeadresse eines Kunden selbst festlegen und später ändern. Zugleich werden alle
Pfade englisch, damit sich die Adressen **nur einmal** ändern. Alte Links funktionieren weiter.

Die eigene Domain je Kunde (Karte 9BE7E000) ist schon gebaut und bleibt, wie sie ist. Auf einer eigenen Domain oder
der Seite auf der Website steht der Kurzname gar nicht im Link; er wirkt nur auf der Adresse des Newsletter-Systems.

**Empfehlung:** bauen wie unten, in zwei Updates kurz hintereinander.

## 2. So sieht es aus (Variante A, empfohlen)

Alle Bilder mit erfundenen Daten, oben Handy, darunter Rechner, je hell und dunkel. Es ist ein Entwurf in der echten Oberfläche; der Server dahinter ist nachgestellt.

<style>
  .pair { display: flex; gap: 4mm; margin: 0 0 4mm; align-items: flex-start; justify-content: center; break-inside: avoid; }
  .pair img { width: calc(50% - 2mm); min-width: 0; border: .3mm solid #c8d0d6; border-radius: 1.5mm; display: block; }
  .phones img { width: 36%; }
  .wide { flex-direction: column; align-items: center; gap: 3mm; }
  .pair.wide img { width: 62%; }
  .state { break-inside: avoid; }
</style>

<div class="state">

### Liste der Kunden

Hier prüfen: Aus „Umbenennen“ wird **„Bearbeiten“**. Es bleibt ein Knopf für Name und Adresse.

<div class="pair phones"><img src="../bilder/konzept-adresse/01-list-light-phone.png"><img src="../bilder/konzept-adresse/01-list-dark-phone.png"></div>
<div class="pair wide"><img src="../bilder/konzept-adresse/01-list-light-desktop.png"><img src="../bilder/konzept-adresse/01-list-dark-desktop.png"></div>
</div>

<div class="state">

### Neuer Kunde

Hier prüfen: Der Kurzname wird aus dem Namen vorgeschlagen und lässt sich überschreiben. Darunter die ganze Adresse.

<div class="pair phones"><img src="../bilder/konzept-adresse/02-new-light-phone.png"><img src="../bilder/konzept-adresse/02-new-dark-phone.png"></div>
<div class="pair"><img src="../bilder/konzept-adresse/02-new-light-desktop.png"><img src="../bilder/konzept-adresse/02-new-dark-desktop.png"></div>
</div>

<div class="state">

### Adresse ändern

Hier prüfen: Der Satz, dass die bisherige Adresse weiter gilt.

<div class="pair phones"><img src="../bilder/konzept-adresse/03-change-light-phone.png"><img src="../bilder/konzept-adresse/03-change-dark-phone.png"></div>
<div class="pair"><img src="../bilder/konzept-adresse/03-change-light-desktop.png"><img src="../bilder/konzept-adresse/03-change-dark-desktop.png"></div>
</div>

<div class="state">

### Adresse schon vergeben

Auch eine **frühere** Adresse eines anderen Kunden gilt als vergeben.

<div class="pair phones"><img src="../bilder/konzept-adresse/04-taken-light-phone.png"><img src="../bilder/konzept-adresse/04-taken-dark-phone.png"></div>
<div class="pair"><img src="../bilder/konzept-adresse/04-taken-light-desktop.png"><img src="../bilder/konzept-adresse/04-taken-dark-desktop.png"></div>
</div>

<div class="state">

### Gespeichert

<div class="pair phones"><img src="../bilder/konzept-adresse/05-saved-light-phone.png"><img src="../bilder/konzept-adresse/05-saved-dark-phone.png"></div>
<div class="pair wide"><img src="../bilder/konzept-adresse/05-saved-light-desktop.png"><img src="../bilder/konzept-adresse/05-saved-dark-desktop.png"></div>
</div>

<div class="state">

### Später wieder öffnen

Hier prüfen: Die früheren Adressen stehen zum Nachlesen da. Löschen kann man sie nicht (Frage 6).

<div class="pair phones"><img src="../bilder/konzept-adresse/06-former-light-phone.png"><img src="../bilder/konzept-adresse/06-former-dark-phone.png"></div>
<div class="pair"><img src="../bilder/konzept-adresse/06-former-light-desktop.png"><img src="../bilder/konzept-adresse/06-former-dark-desktop.png"></div>
</div>

<div class="state">

### Erster Kunde

Hier prüfen: Er hat heute keinen Zusatz in der Adresse und soll keinen bekommen (Frage 2).

<div class="pair phones"><img src="../bilder/konzept-adresse/07-first-light-phone.png"><img src="../bilder/konzept-adresse/07-first-dark-phone.png"></div>
<div class="pair"><img src="../bilder/konzept-adresse/07-first-light-desktop.png"><img src="../bilder/konzept-adresse/07-first-dark-desktop.png"></div>
</div>

<div class="state">

### Variante B: zwei Knöpfe statt einem

„Umbenennen“ bleibt, daneben „Adresse ändern“ mit eigenem Fenster. Name und Adresse sind dann getrennt, dafür steht in
jeder Zeile ein Knopf mehr, und beim Anlegen braucht es das Feld trotzdem. **Empfehlung: Variante A** (oben), siehe
Frage 7.

<div class="pair phones"><img src="../bilder/konzept-adresse/08-variant-b-list-light-phone.png"><img src="../bilder/konzept-adresse/08-variant-b-list-dark-phone.png"></div>
<div class="pair"><img src="../bilder/konzept-adresse/09-variant-b-dialog-light-desktop.png"><img src="../bilder/konzept-adresse/09-variant-b-dialog-dark-desktop.png"></div>
<div class="pair phones"><img src="../bilder/konzept-adresse/09-variant-b-dialog-light-phone.png"><img src="../bilder/konzept-adresse/09-variant-b-dialog-dark-phone.png"></div>
</div>

## 3. Regeln für den Kurznamen

- Kleine Buchstaben, Ziffern, Bindestriche, höchstens 40 Zeichen.
- Eindeutig über alle Kunden, auch gegen frühere Kurznamen und die Namen anderer Kunden.
- Ändern darf, wer Kunden anlegen darf (Gesamt-Verwaltung). Auch der Assistent kann es.
- Eine frühere Adresse bleibt für immer bei ihrem Kunden. Er selbst kann zu ihr zurückwechseln.
- Bei unerlaubten Zeichen steht am Feld: „Nur kleine Buchstaben, Ziffern und Bindestriche.“ Ohne Kurznamen lässt sich
  nicht speichern. Laden, Ladefehler und „keine Verbindung“ sehen aus wie heute auf der Seite; ohne Recht gibt es
  die Seite nicht.

## 4. Liste alt → neu

### Seiten für Leserinnen und Leser

| Heute | Neu |
|---|---|
| `/anmelden` | `/subscribe` |
| `/bestaetigen` | `/confirm` |
| `/abmelden` | `/unsubscribe` |
| `/vormerkung/bestaetigen` | `/preregistration/confirm` |
| `/vormerkung/abmelden` | `/preregistration/unsubscribe` |
| `/k/{kennung}/…` | `/c/{kurzname}/…` |
| `/fotos/{datei}` | `/photos/{datei}` |
| `/thema.css` | `/theme.css` |

### Schnittstellen der Leser-Seiten und der Website

| Heute | Neu |
|---|---|
| `/api/einstellungen` | `/api/settings` |
| `/api/anmelden` | `/api/subscribe` |
| `/api/bestaetigen` | `/api/confirm` |
| `/api/abmelden` | `/api/unsubscribe` |
| `/api/abmeldelink` | `/api/unsubscribe-link` |
| `/api/interesse/bestaetigen` | `/api/preregistration/confirm` |
| `/api/interesse/abmelden` | `/api/preregistration/unsubscribe` |
| `/api/website/anmelden` | `/api/website/subscribe` |
| `/api/website/interesse` | `/api/website/preregister` |

### Seiten der Verwaltung

| Heute (`/verwaltung…`) | Neu (`/admin…`) |
|---|---|
| `/empfaenger` | `/recipients` |
| `/formulare` | `/forms` |
| `/versaende` (alter Link) | `/campaigns` |
| `/personen` | `/people` |
| `/mailserver` | `/mail-servers` |
| `/kunden` | `/customers` |
| `/einstellungen` | `/settings` |
| `/konto` | `/account` |
| `/einrichten` (Einladung) | `/setup` |
| `/adresse` (Adresswechsel) | `/email-change` |
| `/tags`, `/drafts`, `/campaigns`, `/import`, `/server` | bleiben |

Die internen Schnittstellen der Verwaltung (`/verwaltung/api/…`) werden zu `/admin/api/…`, die Wörter darin ebenso
(Liste in Abschnitt 8).

**Bleiben unverändert:** `/mcp`, `/.well-known/…`, `/oauth/…`, `/health`, `/healthz`, `/ready`, `/assets/…`,
`/api/ways/…` (Formulare auf Websites), `/api/website/link`, `/api/website/photo`, `/api/website/forms`.

## 5. Was mit alten Links passiert

| Alter Aufruf | Verhalten |
|---|---|
| Seite öffnen (auch Einladung, Abmeldelink aus einer Mail) | leitet auf die neue Adresse, der Schlüssel im Link bleibt |
| Ein-Klick-Abmeldung aus dem Mailprogramm | wird direkt ausgeführt, ohne Umleitung |
| Alte Website-Anbindung (ältere Kopie der PHP-Bibliothek) | wird direkt angenommen, ohne Ablaufdatum |
| Fotos und Farbdatei in alten Mails | werden direkt ausgeliefert |
| Frühere Kurznamen | wie oben, führen zum selben Kunden |
| Alte interne Verwaltungs-Schnittstelle | entfällt; ein noch offener Tab wird einmal neu geladen |

Das wird an **einer** Stelle geregelt (eine Tabelle alt → neu vor allen anderen Regeln), nicht je Seite.

## 6. Was du beim Update merkst

- **Einmal neu anmelden**, weil die Anmeldung an den Pfad `/verwaltung` gebunden ist.
- **Symbol auf dem Handy einmal neu hinzufügen.** Das alte öffnet sonst die Verwaltung mit Browserleiste.
- **Reverse-Proxy anpassen:** Die Bremse gegen Massenaufrufe nennt in der Vorlage die alten Wege. Die neue Vorlage
  nennt alte und neue; deine laufende Einstellung musst du übernehmen.

**Zurückrollen:** Der heutige Stand kennt die neuen Pfade nicht. Würde man direkt umstellen und dann zurückrollen,
liefen Abmeldelinks aus neuen Mails ins Leere. Darum zwei Updates: Das erste **versteht** alte und neue Pfade, das
zweite **verschickt** die neuen. Vom zweiten kann man gefahrlos auf das erste zurück; nur frühere Kurznamen leiten
dort nicht um.

## 7. Umfang und Schätzung

| Teil | Inhalt | Agentenzeit |
|---|---|---|
| Update 1 | Neue Pfade neben den alten, Verwaltung auf `/admin`, Weiterleitungen, PHP-Bibliothek, Proxy-Vorlage, Anleitung, Tests | 4–5 h |
| Update 2 | Neue Links in Mails, Kurzname ändern (Datenbank, Oberfläche, Assistent), Tests, Bilder | 2–3 h |
| Abnahme | Nachbesserungen für beide | etwa 1 h |
| **Zusammen** | | **7–9 h** |

Der größte Brocken sind die Tests: gut 1.100 Zeilen mit alten Pfaden in rund 50 Dateien. Beide Updates berühren die
zentralen Server-Dateien, also nicht parallel zu anderen Aufträgen an diesem Projekt.

Technisch kurz: Migration fügt nur eine Tabelle `customer_slugs` hinzu (alle je vergebenen Kurznamen), der gültige
steht weiter beim Kunden. Werkzeug für den Assistenten: `customer_slug_set`. Tests zuerst rot, E2E gegen MariaDB und
Mailpit: alter Link nach Änderung, Abmelden und Bestätigen aus einer alten Mail (Klick und Ein-Klick), alte
PHP-Bibliothek, Einladung mit altem Link, zwei Kunden sauber getrennt.

## 8. Anhang: Schnittstellen der Verwaltung

Alle unter `/verwaltung/api/…` → `/admin/api/…`. Nicht genannte Wörter sind schon englisch.

| Heute | Neu |
|---|---|
| `sitzung` | `session` |
| `anmelden`, `anmelden/passwort`, `anmelden/code` | `login`, `login/password`, `login/code` |
| `abmelden` | `logout` |
| `passkey/optionen` | `passkey/options` |
| `passwort-vorschlag` | `password-suggestion` |
| `link-anfordern` | `request-link` |
| `einrichten`, `…/optionen`, `…/passwort` | `setup`, `…/options`, `…/password` |
| `adresse` | `email-change` |
| `bestaetigung`, `…/optionen` | `verification`, `…/options` |
| `konto/anmeldung`, `konto/name`, `konto/adresse` | `account/login`, `account/name`, `account/email` |
| `konto/passwort`, `…/entfernen` | `account/password`, `…/remove` |
| `konto/zweistufig/beginnen`, `…/aktivieren`, `…/aus` | `account/two-factor/start`, `…/activate`, `…/disable` |
| `konto/geraete/{id}/entfernen` | `account/devices/{id}/remove` |
| `konto/passkeys/…/optionen`, `…/name`, `…/entfernen` | `account/passkeys/…/options`, `…/name`, `…/remove` |
| `konto/sitzungen/…/abmelden`, `…/andere-abmelden` | `account/sessions/…/logout`, `…/logout-others` |
| `uebersicht` | `overview` |
| `empfaenger`, `empfaenger.csv` | `recipients`, `recipients.csv` |
| `empfaenger/{id}/abmelden`, `…/adresse`, `…/tags` | `recipients/{id}/unsubscribe`, `…/email`, `…/tags` |
| `tags/{id}/loeschen` | `tags/{id}/delete` |
| `versaende`, `…/vorschau`, `…/tags` | `campaigns`, `…/preview`, `…/tags` |
| `versaende/{id}/freigeben`, `…/anhalten`, `…/fortsetzen` | `campaigns/{id}/approve`, `…/pause`, `…/resume` |
| `versaende/{id}/test`, `…/mailserver` | `campaigns/{id}/test`, `…/mail-server` |
| `/verwaltung/vorschau/{token}` | `/admin/preview/{token}` |
| `/verwaltung/thema.js`, `/verwaltung/icon/…` | `/admin/theme.js`, `/admin/icon/…` |
| `benutzer`, `…/{id}/sperren`, `…/entsperren`, `…/gruppen` | `users`, `…/{id}/lock`, `…/unlock`, `…/groups` |
| `gruppen`, `…/{id}/rechte` | `groups`, `…/{id}/rights` |
| `newsletter/{id}/kennung` | `newsletter/{id}/slug` |
| `protokoll` | `audit-log` |
| `einstellungen` | `settings` |
| `mandanten` | `customers` |
| `mailserver`, `…/auswahl`, `…/{id}/loeschen`, `…/standard` | `mail-servers`, `…/choices`, `…/{id}/delete`, `…/default` |

Feldnamen in den Datenpaketen und die Namen der Assistenten-Werkzeuge sind nicht Teil dieses Umbaus.

<div style="break-before: page"></div>

## 9. Fragen

1. **Wie soll die Adresse weiterer Kunden aussehen?** Empfehlung: **a**.
   - a) `news.example.test/c/verein-sued/subscribe`
   - b) `news.example.test/k/verein-sued/subscribe` (Buchstabe wie heute)
   - c) `news.example.test/verein-sued/subscribe` (kürzer, dafür sind einige Kurznamen gesperrt)
2. **Bleibt der erste Kunde ohne Zusatz in der Adresse?** Empfehlung: ja.
3. **Passen die englischen Wörter in Abschnitt 4?** Empfehlung: ja.
4. **Ist einmal neu anmelden und das Handy-Symbol neu hinzufügen in Ordnung?** Empfehlung: ja.
5. **Zwei Updates statt einem, damit Zurückrollen keine Abmeldelinks bricht?** Empfehlung: ja.
6. **Sollen frühere Adressen für immer beim Kunden bleiben?** Empfehlung: ja, sonst könnte ein alter Link eines
   Tages bei einem anderen Kunden landen.
7. **Ein Fenster „Bearbeiten“ (A) oder ein eigener Knopf „Adresse ändern“ (B)?** Empfehlung: A.
