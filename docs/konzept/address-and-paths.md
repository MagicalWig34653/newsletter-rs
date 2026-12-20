# Adresse je Kunde ändern und englische Pfade (Konzept)

Karten 088F4FEA (Teil 1) und E6D09A52. Stand 20.12., noch nichts gebaut. **Deine 7 Fragen stehen in Abschnitt 9 auf der letzten Seite.**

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
  .pair.wide.tall img { width: 48%; }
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

Hier prüfen: Die Meldung steht am Feld. Auch eine **frühere** Adresse eines anderen Kunden gilt als vergeben. Solange
das Feld einen Fehler zeigt, wird keine Adresse angezeigt.

<div class="pair phones"><img src="../bilder/konzept-adresse/04-taken-light-phone.png"><img src="../bilder/konzept-adresse/04-taken-dark-phone.png"></div>
<div class="pair"><img src="../bilder/konzept-adresse/04-taken-light-desktop.png"><img src="../bilder/konzept-adresse/04-taken-dark-desktop.png"></div>
</div>

<div class="state">

### Gespeichert

Hier prüfen: Die Meldung nennt die neue Adresse, und in der Liste steht dieselbe.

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

### Unerlaubte Zeichen

Hier prüfen: die Meldung „Nur kleine Buchstaben, Ziffern und Bindestriche.“ Sie erscheint beim Speichern; gespeichert wird nichts.

<div class="pair phones"><img src="../bilder/konzept-adresse/14-invalid-light-phone.png"><img src="../bilder/konzept-adresse/14-invalid-dark-phone.png"></div>
<div class="pair"><img src="../bilder/konzept-adresse/14-invalid-light-desktop.png"><img src="../bilder/konzept-adresse/14-invalid-dark-desktop.png"></div>
</div>

<div class="state">

### Leeres Feld

Hier prüfen: die Meldung „Bitte einen Kurznamen eingeben.“ Der bisherige Kurzname bleibt, bis ein gültiger gespeichert ist.

<div class="pair phones"><img src="../bilder/konzept-adresse/15-empty-light-phone.png"><img src="../bilder/konzept-adresse/15-empty-dark-phone.png"></div>
<div class="pair"><img src="../bilder/konzept-adresse/15-empty-light-desktop.png"><img src="../bilder/konzept-adresse/15-empty-dark-desktop.png"></div>
</div>

<div class="state">

### Kunde mit eigener Adresse (eigene Domain)

Hier prüfen: Oben steht die Anmeldeseite, die wirklich gilt, also die auf der eigenen Domain. Darunter, dass der Kurzname nur auf der Adresse des Newsletter-Systems wirkt.

<div class="pair phones"><img src="../bilder/konzept-adresse/10-domain-change-light-phone.png"><img src="../bilder/konzept-adresse/10-domain-change-dark-phone.png"></div>
<div class="pair"><img src="../bilder/konzept-adresse/10-domain-change-light-desktop.png"><img src="../bilder/konzept-adresse/10-domain-change-dark-desktop.png"></div>
</div>

<div class="state">

### Eigene Domain: gespeichert

Hier prüfen: Die Meldung sagt „bleibt …“, und die Zeile in der Liste ist unverändert. Beides passt zusammen.

<div class="pair phones"><img src="../bilder/konzept-adresse/11-domain-saved-light-phone.png"><img src="../bilder/konzept-adresse/11-domain-saved-dark-phone.png"></div>
<div class="pair wide tall"><img src="../bilder/konzept-adresse/11-domain-saved-light-desktop.png"><img src="../bilder/konzept-adresse/11-domain-saved-dark-desktop.png"></div>
</div>

<div class="state">

### Kunde mit Seite auf der eigenen Website

Die Anmeldeseite liegt hier auf dem Newsletter-System und ändert sich mit dem Kurznamen. Nur die Links zum Bestätigen und Abmelden aus E-Mails führen auf die Website-Seite.

Hier prüfen: der graue Satz unter der Adresse.

<div class="pair phones"><img src="../bilder/konzept-adresse/12-website-change-light-phone.png"><img src="../bilder/konzept-adresse/12-website-change-dark-phone.png"></div>
<div class="pair"><img src="../bilder/konzept-adresse/12-website-change-light-desktop.png"><img src="../bilder/konzept-adresse/12-website-change-dark-desktop.png"></div>
</div>

<div class="state">

### Website-Seite: gespeichert

Hier prüfen: Die Meldung nennt die neue Adresse und dass Links in E-Mails weiter auf die Website führen.

<div class="pair phones"><img src="../bilder/konzept-adresse/13-website-saved-light-phone.png"><img src="../bilder/konzept-adresse/13-website-saved-dark-phone.png"></div>
<div class="pair wide tall"><img src="../bilder/konzept-adresse/13-website-saved-light-desktop.png"><img src="../bilder/konzept-adresse/13-website-saved-dark-desktop.png"></div>
</div>

**Nebenbefund:** Für Kunden mit Website-Seite zeigt die Liste heute als „Anmeldeseite“ `…/newsletter.php/anmelden`.
Diese Seite gibt es nicht; wer sie öffnet, liest „Dieser Link ist nicht gültig“. Update 1 zeigt dort die Anmeldeseite
des Newsletter-Systems, wie in den Bildern.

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
- Eindeutig über alle Kunden, auch gegen frühere Kurznamen.
- Auch der **Name** eines anderen Kunden ist gesperrt, weil der Assistent Kunden nach Name oder Kurzname sucht und
  sonst den falschen treffen könnte. Meldung dafür: „Dieser Kurzname ist der Name eines anderen Kunden. Bitte einen
  anderen wählen.“
- Ändern darf, wer Kunden anlegen darf (Gesamt-Verwaltung). Vor dem Speichern wird wie heute beim Umbenennen mit
  Passkey oder Passwort bestätigt. Auch der Assistent kann ändern; er prüft dieselben Regeln und Rechte.
- Eine frühere Adresse bleibt für immer bei ihrem Kunden. Er selbst kann zu ihr zurückwechseln.
- Meldungen am Feld: „Nur kleine Buchstaben, Ziffern und Bindestriche.“, „Bitte einen Kurznamen eingeben.“, „Diese
  Adresse ist schon vergeben. Bitte eine andere wählen.“
- Laden, Ladefehler und „keine Verbindung“ sehen aus wie heute auf der Seite; ohne Recht gibt es die Seite nicht.

## 4. Liste alt → neu

### Seiten für Leserinnen und Leser

| Heute | Neu |
|---|---|
| `/anmelden` | `/subscribe` |
| `/anmelden/{newsletter}` | `/subscribe/{newsletter}` |
| `/bestaetigen` | `/confirm` |
| `/abmelden` | `/unsubscribe` |
| `/vormerkung/bestaetigen` | `/preregistration/confirm` |
| `/vormerkung/abmelden` | `/preregistration/unsubscribe` |
| `/k/{kennung}/…` | `/c/{kurzname}/…` |
| `/fotos/{datei}` | `/photos/{datei}` |
| `/thema.css` | `/theme.css` |
| `/oauth/stil.css` (Aussehen der Anmeldeseite des Assistenten) | `/oauth/style.css` |
| `/oauth/passkey/optionen` | `/oauth/passkey/options` |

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
| `/api/website/anmelden` | `/api/website/subscribe` (schon umgestellt) |
| `/api/website/interesse` | `/api/website/preregister` (schon umgestellt) |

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

**Bleiben unverändert:** `/mcp`, `/.well-known/…`, die Anschlussadressen des Assistenten (`/oauth/register`,
`/oauth/authorize`, `/oauth/token`, `/oauth/revoke`, `/oauth/passkey.js`, `/oauth/code.js`), `/health`, `/healthz`, `/ready`, `/assets/…`,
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

### Zurückrollen

Darum zwei Updates:

- **Update 1 versteht alles:** alte und neue Pfade und auch frühere Kurznamen (die Tabelle dafür kommt schon mit).
  Verschickt werden noch die alten Links, ändern kann man den Kurznamen noch nicht.
- **Update 2 schaltet ein:** neue Links in Mails, Kurzname ändern.

| Zurück von … auf … | Links in Mails |
|---|---|
| Update 2 auf Update 1 (der normale Rückweg, `update.sh --rollback`) | alle funktionieren, auch neue und solche mit früherem Kurznamen |
| Update 1 auf den heutigen Stand | alle funktionieren, weil noch keine neuen verschickt wurden |
| **Nach Update 2 noch weiter zurück auf den heutigen Stand** | **Links, die seit Update 2 verschickt wurden, und Links mit dem alten Kurznamen eines inzwischen geänderten Kunden laufen ins Leere, auch die Ein-Klick-Abmeldung** |

Die dritte Zeile lässt sich nicht verhindern, weil der heutige Stand davon nichts wissen kann. Die Anleitung sagt dann:
Nach Update 2 nicht hinter Update 1 zurück.

## 7. Umfang und Schätzung

| Teil | Inhalt | Agentenzeit |
|---|---|---|
| Update 1 | Neue Pfade neben den alten, frühere Kurznamen verstehen (Datenbank), Verwaltung auf `/admin`, Weiterleitungen, Proxy-Vorlage, Anleitung, Tests | 4–5 h |
| Update 2 | Neue Links in Mails, Kurzname ändern (Oberfläche, Assistent), Tests, Bilder | 2–3 h |
| Abnahme | Nachbesserungen für beide | etwa 1 h |
| **Zusammen** | | **7–9 h** |

Der größte Brocken sind die Tests: gut 1.100 Zeilen mit alten Pfaden in rund 50 Dateien. Beide Updates berühren die
zentralen Server-Dateien, also nicht parallel zu anderen Aufträgen an diesem Projekt.

Technisch kurz: Update 1 fügt per Migration nur eine Tabelle `customer_slugs` hinzu (alle je vergebenen Kurznamen), der gültige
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
| `versaende/{id}/spam-check` | `campaigns/{id}/spam-check` |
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

1. **Wie soll die Adresse weiterer Kunden aussehen?** Sie soll nur dieses eine Mal wechseln. Empfehlung: **a**, weil
   sie englisch ist wie alle anderen Pfade und trotzdem keine Kurznamen sperrt, die jemand haben wollen könnte.

   | Form | Beispiel | Dafür | Dagegen |
   |---|---|---|---|
   | a) `/c/` | `news.example.test/c/verein-sued/subscribe` | englisch („customer“), keine Verwechslung mit Seiten des Systems | alle weiteren Kunden bekommen neue Links; das „c“ sagt Lesern nichts |
   | b) `/k/` | `news.example.test/k/verein-sued/subscribe` | wie heute, bei weiteren Kunden ändert sich nur das letzte Wort | „k“ steht für „Kunde“, also bleibt ein deutscher Rest (widerspricht E6D09A52) |
   | c) ohne | `news.example.test/verein-sued/subscribe` | am kürzesten | Kurznamen dürfen keinem Weg des Systems gleichen, und jede spätere neue Seite kann mit einem vergebenen zusammenstoßen |

   Bei c) wären gesperrt: `subscribe`, `confirm`, `unsubscribe`, `preregistration`, `admin`, `api`, `oauth`, `mcp`,
   `assets`, `photos`, `health`, `healthz`, `ready`, `theme.css`, `.well-known`, `c`, `k` und die alten `anmelden`,
   `bestaetigen`, `abmelden`, `vormerkung`, `fotos`, `verwaltung`, `thema.css`.
2. **Bleibt der erste Kunde ohne Zusatz in der Adresse?** Empfehlung: ja.
3. **Passen die englischen Wörter in Abschnitt 4?** Empfehlung: ja.
4. **Ist einmal neu anmelden und das Handy-Symbol neu hinzufügen in Ordnung?** Empfehlung: ja.
5. **Zwei Updates statt einem?** Dann kann man vom zweiten auf das erste zurück, ohne dass ein Link bricht. **Weiter
   zurück auf den heutigen Stand geht danach nicht mehr ohne Schaden:** Neue Abmeldelinks und Links mit früherem
   Kurznamen liefen ins Leere (Abschnitt 6). Empfehlung: ja.
6. **Sollen frühere Adressen für immer beim Kunden bleiben?** Empfehlung: ja, sonst könnte ein alter Link eines
   Tages bei einem anderen Kunden landen.
7. **Ein Fenster „Bearbeiten“ (A) oder ein eigener Knopf „Adresse ändern“ (B)?** Empfehlung: A.
