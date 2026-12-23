# Senden im Namen einer anderen Domain

Stand 23.12.2026, Karte D0973A91. Die eigene Unterschrift ist gebaut (Seite „Absender“, Karte CE415332,
`senders.md`), die Rückadresse und das Abholen der Rückläufer mit Karte A4F0A6C5. Die Bilder unten sind die alten
Entwürfe. Beispielwerte unter `example.test`.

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
| Rückläufer lesen (Konzept FBE7AD78, `zustellung.md` Abschnitt 3; gebaut mit A4F0A6C5) | Braucht, dass Rückläufer im Postfach des Mailservers landen (Abschnitt 3, Punkt 3). |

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

3. **Rückadresse (Return-Path) beim Postfach des Mailservers, aber nur mit passender Unterschrift.** Liegt die
   Absenderadresse auf einer anderen Domain als das Konto, ist der Umschlag-Absender (`MAIL FROM`) das Konto des
   Mailservers (das Rückläufer-Postfach, wenn eines eingerichtet ist, sonst der SMTP-Benutzer, jeweils nur, wenn er
   eine Adresse ist). „Von“ bleibt die Absender-Domain. Das geschieht nur, wenn das Programm selbst unterschreibt
   **und** im DNS der Absender-Domain genau dieser Schlüssel steht: Sonst bestünde DMARC weder über SPF (andere
   Domain) noch über DKIM. Ist der Eintrag nicht da oder das DNS nicht lesbar, bleibt der Umschlag-Absender die
   Absenderadresse, wie bisher. Dasselbe gilt beim Weg „Schlüssel vom Mail-Anbieter“, weil das Programm die
   Unterschrift dort nicht prüfen kann. Mit passender Unterschrift braucht die fremde Domain **keinen** SPF-Eintrag;
   die Seite „Absender“ sagt das so. Eigene Return-Path-Unteradressen (wie bei Mailchimp) wären ein späterer Ausbau
   mit MX-Eintrag und eigenem Postfach je Kunde; sie bringen für DMARC nichts, was die Unterschrift nicht schon
   leistet.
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

1. **Rückläufer und SPF:** Entschieden (Lino 23.12.2026): Die Rückadresse ist bei fremder Domain das Postfach des
   Mailservers, sobald die Unterschrift der Absender-Domain passt (Abschnitt 3, Punkt 3).
2. **Fehlender Eintrag:** Nur warnen (Empfehlung), oder den Versand mit fremder Domain sperren, bis er stimmt?

## 6. Technik

Schlüssel und Signierer stehen beim Absender (`senders.md`, eigener Signierer nach RFC 6376). Die Rückadresse
entscheidet `mailer.rs` je Mail; ein gefundener Schlüssel gilt 5 Minuten, ein fehlender wird beim nächsten Versuch neu
gefragt. Gelesen wird das Postfach nur (`EXAMINE`, `BODY.PEEK`), Einzelheiten in `zustellung.md` Abschnitt 3. Der
Test `tests/e2e_teile/bounces.rs` belegt Umschlag, „Von“ und Unterschrift mit Mailpit und Test-Namensdienst.
