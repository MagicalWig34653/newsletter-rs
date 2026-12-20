# Senden im Namen einer anderen Domain

Stand 20.12.2026, Karte D0973A91. **Nur Konzept, nichts gebaut.** Beispielwerte unter `example.test`.

## 1. Worum es geht

Über einen vorhandenen Mailserver (z. B. `versand@absender.example.test`) soll ein Newsletter als
`post@verein.example.test` rausgehen. Damit er ankommt, muss die fremde Domain das erlauben. Das Programm sagt, welche
DNS-Einträge dort hinein müssen, und prüft sie (wie bei Mailchimp).

## 2. Was es schon gibt (wird nicht neu gebaut)

| Schon da | Wofür |
|---|---|
| Eigener Absender je Kunde an einem gemeinsamen Mailserver, Absender im eigenen Mailserver | **Hier** trägt man die fremde Adresse ein. Kein zweites Feld, keine neue Seite. |
| DNS-Prüfung auf „Mailserver“ (SPF, DKIM, DMARC, MX), Karte 535C313E | Zeigt je Eintrag, ob er stimmt, und was einzutragen ist. Wird um die eigene Unterschrift erweitert. |
| „Adresse in E-Mails“ in den Einstellungen (eigene Unteradresse per DNS oder über das PHP-SDK) | Betrifft nur die **Links** in den Mails, nicht den Absender. Bleibt wie es ist. |
| Rückläufer lesen (Seite „Zustellung“, Konzept FBE7AD78) | Braucht, dass Rückläufer weiter im eigenen Postfach landen. |

## 3. Vorschlag

1. **Eigene Unterschrift (DKIM) je Absenderdomain und Kunde.** Sobald die Absenderadresse eine andere Domain hat als
   das Konto des Mailservers, erzeugt das Programm ein Schlüsselpaar (RSA 2048). Der private Schlüssel liegt
   verschlüsselt in der Datenbank (wie die Mailserver-Passwörter) und wird nie angezeigt. Jede Mail an Leser wird
   damit unterschrieben.
2. **Ein Pflicht-Eintrag, einer empfohlen.** Mehr braucht die fremde Domain nicht:

   | Eintrag | Name | Wert | Wozu |
   |---|---|---|---|
   | TXT (Pflicht) | `nl1._domainkey.verein.example.test` | `v=DKIM1; k=rsa; p=…` (kommt fertig aus dem Programm) | Unterschrift prüfbar, DMARC besteht |
   | TXT (empfohlen, falls noch keiner da ist) | `_dmarc.verein.example.test` | `v=DMARC1; p=none` | verlangen Google und Yahoo |

3. **SPF und Rückadresse (Return-Path) bleiben beim eigenen Postfach.** Der Umschlag-Absender ist weiter das Konto
   des Mailservers; dessen SPF gilt schon, und Rückläufer kommen wie bisher an. Die fremde Domain braucht **keinen**
   SPF-Eintrag. Eigene Return-Path-Unteradressen (wie bei Mailchimp) wären ein späterer Ausbau mit MX-Eintrag und
   eigenem Postfach je Kunde; sie bringen für DMARC nichts, was die Unterschrift nicht schon leistet.
4. **Anleitung zum Weitergeben.** „Einträge kopieren“ liefert einen fertigen Text für die Person, die die Domain
   verwaltet. Hat der Kunde auch eine eigene Unteradresse für Links, steht deren Eintrag mit darin.
5. **Prüfen.** „Jetzt prüfen“ vergleicht den veröffentlichten Schlüssel mit dem eigenen. Zustände wie bei den anderen
   Einträgen: in Ordnung, Hinweis, fehlt. Beim Versand mit fehlendem Eintrag **warnt** das Programm, es sperrt nicht.
6. **Für Assistenten (MCP):** dieselbe DNS-Prüfung liefert die einzutragenden Werte; ein neues Werkzeug braucht es
   nicht.

*Hier prüfen:* So sähe die Prüfung für eine fremde Domain aus (Entwurf, nicht gebaut). Versteht man, was bei der
Domain einzutragen ist?

![Verbindung testen mit fremder Absender-Domain, Rechner](../bilder/send-as-concept/fremde-domain-desktop.webp)

![Verbindung testen mit fremder Absender-Domain, Handy](../bilder/send-as-concept/fremde-domain-phone.webp)

## 4. Grenzen, die man vorher wissen muss

- **Der Mail-Anbieter muss fremde Absender zulassen.** Viele Postfächer lehnen eine fremde „Von“-Adresse ab. Das zeigt
  erst die Test-Mail; die Meldung sagt dann genau das. Ein Versand-Dienst (Relay) lässt es in der Regel zu.
- Manche Anbieter verändern Mails nach dem Unterschreiben. Dann besteht die Unterschrift nicht; die Test-Mail an ein
  fremdes Postfach zeigt es in den Kopfzeilen.
- CNAME statt TXT (Schlüssel wechselt, ohne dass die Domain etwas ändert) ginge nur, wenn das Programm selbst
  DNS-Einträge anlegen könnte. Vorschlag: TXT; ein neuer Schlüssel bekommt den Namen `nl2`, der alte bleibt gültig.

## 5. Fragen

1. **Rückläufer und SPF:** Bleibt die Rückadresse das eigene Postfach (Empfehlung), oder soll jede fremde Domain
   eigene Return-Path-Einträge bekommen?
2. **Fehlender Eintrag:** Nur warnen (Empfehlung), oder den Versand mit fremder Domain sperren, bis er stimmt?

## 6. Aufwand und Technik

Zusätzlich zur DNS-Prüfung: Tabelle `sender_domains` (Kunde, Domain, Selektor, verschlüsselter Schlüssel), Signieren
mit der DKIM-Funktion der schon verwendeten Mail-Bibliothek `lettre`, Umschlag-Absender getrennt von „Von“, Zeile in
der DNS-Prüfung, Text zum Kopieren. E2E mit Mailpit und Test-Namensdienst: Unterschrift nachrechnen, Umschlag prüfen,
fehlender und falscher Eintrag. Ein Auftrag, ohne Eingriff an bestehenden Versänden: Ohne fremde Domain ändert sich
nichts.
